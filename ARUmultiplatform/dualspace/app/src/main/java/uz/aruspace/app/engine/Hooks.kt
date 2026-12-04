package uz.aruspace.app.engine

import android.content.ComponentName
import android.content.Intent
import java.io.File
import java.lang.reflect.InvocationHandler
import java.lang.reflect.InvocationTargetException
import java.lang.reflect.Method
import java.lang.reflect.Proxy

/** Tizim xizmatlari (Binder) ustidan dinamik proksi. Interfeyslar yashirin, shuning uchun hammasi satr nomlari bilan. */
internal object Hooks {
    fun invokeReal(real: Any, m: Method, args: Array<Any?>?): Any? =
        try {
            m.invoke(real, *(args ?: emptyArray()))
        } catch (e: InvocationTargetException) {
            throw e.targetException ?: e
        }

    /** Argumentlardagi virtual paket nomini asosiy ilova nomiga almashtiradi. */
    fun rewrite(args: Array<Any?>?) {
        val guest = Engine.guestPkg ?: return
        if (args == null) return
        val host = GuestProcess.hostPkg
        for (i in args.indices) if (args[i] == guest) args[i] = host
    }

    fun proxy(ifaceName: String, handler: InvocationHandler): Any {
        val iface = Refl.cls(ifaceName)
        return Proxy.newProxyInstance(iface.classLoader ?: ClassLoader.getSystemClassLoader(), arrayOf(iface), handler)
    }

    private fun wrapProvider(p: Any): Any =
        if (Proxy.isProxyClass(p.javaClass)) p else proxy("android.content.IContentProvider", RewriteHandler(p))

    /** `ContentProviderHolder.provider` ni paket nomini almashtiruvchi proksi bilan almashtiradi. */
    fun wrapHolder(holder: Any) {
        val p = Refl.get(holder, "provider") ?: return
        Refl.set(holder, "provider", wrapProvider(p))
    }

    /**
     * Jarayonda ilgaklardan OLDIN olingan provayderlarni ham o'raydi (`ActivityThread.mProviderMap`) va `Settings`ning
     * statik keshlarini tozalaydi (keyingi o'qishda yangidan, o'ralgan provayder orqali olinadi).
     */
    fun wrapCachedProviders(activityThread: Any) {
        try {
            val map = Refl.get(activityThread, "mProviderMap") as? Map<*, *>
            var n = 0
            map?.values?.forEach { rec ->
                if (rec != null) {
                    val p = Refl.get(rec, "mProvider")
                    if (p != null && !Proxy.isProxyClass(p.javaClass)) {
                        Refl.set(rec, "mProvider", wrapProvider(p))
                        n++
                    }
                }
            }
            ELog.i("keshdagi provayderlar o'raldi: $n")
        } catch (t: Throwable) {
            ELog.w("mProviderMap: ${t.message}")
        }
        for (cn in listOf("android.provider.Settings\$Global", "android.provider.Settings\$Secure", "android.provider.Settings\$System")) {
            try {
                val holder = Refl.getStatic(Refl.cls(cn), "sProviderHolder") ?: continue
                Refl.set(holder, "mContentProvider", null)
            } catch (_: Throwable) {
            }
        }
    }

    /** `android.util.Singleton` ichidagi nusxani almashtiradi; eski (haqiqiy) nusxani qaytaradi. */
    fun replaceSingleton(owner: Class<*>, fieldName: String, make: (Any) -> Any): Any {
        val singleton = Refl.getStatic(owner, fieldName) ?: error("$fieldName yo'q")
        val real = Refl.method(singleton.javaClass, "get").invoke(singleton) ?: error("$fieldName.get() null")
        Refl.set(singleton, "mInstance", make(real))
        return real
    }
}

/**
 * IActivityManager: paket nomini almashtiradi; virtual servislarni stub servislarga yo'naltiradi; `getContentProvider`
 * qaytargan `IContentProvider`ni o'raydi; PendingIntent'lardagi virtual intentlarni stubga o'giradi.
 */
internal class AmHandler(private val real: Any) : InvocationHandler {
    override fun invoke(proxy: Any, method: Method, args: Array<Any?>?): Any? {
        try {
            when (method.name) {
                "startService", "stopService", "bindService", "bindIsolatedService" -> {
                    if (method.name.startsWith("bind")) (args?.firstOrNull { it is Intent } as? Intent)?.let { SignInWatcher.onBind(it) }
                    redirectIntent(args) { Router.serviceStub(it) }
                }
                "unbindFinished" -> restoreStubIntent(args)
                "publishService" -> restoreStubIntent(args)
                "publishService_log" -> ELog.i("publishService: binder=${args?.getOrNull(2)?.let { it.javaClass.simpleName } ?: "NULL"}")
                "setServiceForeground" -> args?.forEach { if (it is android.app.Notification) NotificationFix.fix(it) }
                "getIntentSender", "getIntentSenderWithFeature" -> redirectSender(args)
                "checkPermission" -> if (args != null && args.size >= 3 && args[2] == android.os.Process.myUid() && virtualPermission(args[0] as? String)) return 0
            }
        } catch (t: Throwable) {
            ELog.e("AmHandler.${method.name}", t)
        }
        Hooks.rewrite(args)
        val result = Hooks.invokeReal(real, method, args)
        if (method.name == "getContentProvider" && result != null) {
            try {
                Hooks.wrapHolder(result)
            } catch (t: Throwable) {
                ELog.w("provayderni o'rab bo'lmadi: ${t.message}")
            }
        }
        return result
    }

    /** publishService/unbindFinished: tizim kutgan STUB intent'ni qaytaramiz (onBind esa haqiqiy intent bilan chaqirilgan). */
    private fun restoreStubIntent(args: Array<Any?>?) {
        if (args == null) return
        val i = args.indexOfFirst { it is Intent }
        if (i < 0) return
        val stub = LaunchSwap.stubOf(args[i] as Intent) ?: return
        args[i] = stub
        ELog.i("publish/unbind: stub intent qaytarildi (${stub.component?.shortClassName})")
    }

    private fun redirectIntent(args: Array<Any?>?, make: (Intent) -> Intent?) {
        if (args == null) return
        val idx = args.indexOfFirst { it is Intent }
        if (idx < 0) return
        val orig = args[idx] as Intent
        make(orig)?.let {
            ELog.i("servis -> stub: ${orig.component?.flattenToShortString() ?: orig.action} (act=${orig.action}) => ${it.component?.shortClassName}")
            args[idx] = it
        }
    }

    private fun redirectSender(args: Array<Any?>?) {
        if (args == null) return
        val type = args.firstOrNull { it is Int } as? Int ?: return
        val i = args.indexOfFirst { it is Array<*> && it.isArrayOf<Intent>() }
        if (i < 0) return
        @Suppress("UNCHECKED_CAST")
        val arr = args[i] as Array<Intent?>
        for (j in arr.indices) {
            val it = arr[j] ?: continue
            val stub = when (type) {
                2 -> Router.activityStub(it)
                4, 5 -> Router.serviceStub(it)
                else -> null
            }
            if (stub != null) {
                arr[j] = stub
                ELog.i("PendingIntent(type=$type) -> stub: ${it.component?.flattenToShortString() ?: it.action}")
            } else if (it.component != null || it.`package` != null) {
                ELog.i("PendingIntent(type=$type) o'zgarmadi: ${it.component?.flattenToShortString() ?: it.action} pkg=${it.`package`}")
            }
        }
    }

    /**
     * Virtual ilovaning o'z ruxsatlari (`<paket>.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` va h.k.) asosiy ilovada e'lon qilinmagan,
     * shuning uchun tizim ularni rad etadi (androidx `registerReceiver` shunda qulaydi). Ularni berilgan deb hisoblaymiz.
     */
    private fun virtualPermission(p: String?): Boolean {
        if (p == null) return false
        if (p in VIRTUAL_PERMS || p.endsWith(".DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION")) return true
        val g = Engine.guestPkg ?: return false
        return p.startsWith("$g.")
    }

    companion object {
        private val VIRTUAL_PERMS = setOf(
            "android.permission.ACCOUNT_MANAGER",
            "android.permission.GET_ACCOUNTS_PRIVILEGED",
            "android.permission.AUTHENTICATE_ACCOUNTS",
            "android.permission.MANAGE_ACCOUNTS",
        )
    }
}

/** Faqat paket nomini almashtiradi, qolgan hamma narsa — o'zgarishsiz. */
internal class RewriteHandler(private val real: Any) : InvocationHandler {
    override fun invoke(proxy: Any, method: Method, args: Array<Any?>?): Any? {
        Hooks.rewrite(args)
        return Hooks.invokeReal(real, method, args)
    }
}

/** IPackageManager: virtual paketlar haqidagi so'rovlarga ombordan javob beradi, qolganlarini tizimga o'tkazadi. */
internal class PmHandler(private val real: Any) : InvocationHandler {
    override fun invoke(proxy: Any, method: Method, args: Array<Any?>?): Any? {
        val a = args
        try {
            when (method.name) {
                "getPackageInfo" -> (a?.getOrNull(0) as? String)?.let { n -> GuestPackages.info(n)?.let { return it.pi } }
                "getApplicationInfo" -> (a?.getOrNull(0) as? String)?.let { n -> GuestPackages.info(n)?.let { return it.ai } }
                "getActivityInfo" -> component(a)?.let { c -> GuestPackages.info(c.packageName)?.pi?.activities?.firstOrNull { it.name == c.className }?.let { return it } }
                "getServiceInfo" -> component(a)?.let { c -> GuestPackages.info(c.packageName)?.pi?.services?.firstOrNull { it.name == c.className }?.let { return it } }
                "getPackagesForUid" -> if ((a?.getOrNull(0) as? Int) == android.os.Process.myUid()) {
                    // GMS chaqiruvchi paket nomini UID bo'yicha tekshiradi: virtual paketlar ham shu UID'da ishlaydi.
                    return (listOf(GuestProcess.hostPkg) + GuestPackages.installed()).toTypedArray()
                }
                "getNameForUid" -> if ((a?.getOrNull(0) as? Int) == android.os.Process.myUid()) return GuestProcess.hostPkg
                "getPackageUid" -> (a?.getOrNull(0) as? String)?.let { if (GuestPackages.exists(it)) return android.os.Process.myUid() }
                "checkPermission" -> (a?.getOrNull(1) as? String)?.let { if (GuestPackages.exists(it)) return 0 }
                "getReceiverInfo" -> component(a)?.let { c -> GuestPackages.info(c.packageName)?.pi?.receivers?.firstOrNull { it.name == c.className }?.let { return it } }
                "getProviderInfo" -> component(a)?.let { c -> GuestPackages.info(c.packageName)?.pi?.providers?.firstOrNull { it.name == c.className }?.let { return it } }
            }
        } catch (t: Throwable) {
            ELog.w("PmHandler.${method.name}: ${t.message}")
        }
        Hooks.rewrite(a)
        return Hooks.invokeReal(real, method, a)
    }

    private fun component(a: Array<Any?>?): ComponentName? = a?.getOrNull(0) as? ComponentName
}

/** IActivityTaskManager: virtual ilova activity'si ochilsa — stub orqali; tashqi bo'lsa — paket nomini almashtirib. */
internal class AtmHandler(private val real: Any) : InvocationHandler {
    override fun invoke(proxy: Any, method: Method, args: Array<Any?>?): Any? {
        if (args != null && (method.name == "startActivity" || method.name == "startActivityAsUser")) {
            val first = args.firstOrNull { it is Intent } as? Intent
            if (first != null && addAccountRequest(first)) return 0
            if (first != null) SignInWatcher.onActivity(first.component?.className)
            Hooks.rewrite(args)
            val idx = args.indexOfFirst { it is Intent }
            if (idx >= 0) {
                try {
                    redirect(args[idx] as Intent)?.let {
                        ELog.i("startActivity -> stub: ${(args[idx] as Intent).component?.flattenToShortString()}")
                        args[idx] = it
                    }
                } catch (t: Throwable) {
                    ELog.e("startActivity yo'naltirish xatosi", t)
                }
            }
            return Hooks.invokeReal(real, method, args)
        }
        Hooks.rewrite(args)
        return Hooks.invokeReal(real, method, args)
    }

    private fun redirect(intent: Intent): Intent? = Router.activityStub(intent)

    /** Ilova "hisob qo'shish" sahifasini ochmoqchi (Sozlama) — virtual autentifikator orqali ochamiz. */
    private fun addAccountRequest(intent: Intent): Boolean {
        val a = intent.action ?: return false
        if (a != "android.settings.ADD_ACCOUNT_SETTINGS" && a != "android.settings.ADD_ACCOUNT") return false
        val wanted = intent.getStringArrayExtra("account_types")?.toList().orEmpty()
        val type = wanted.firstOrNull { Authenticators.find(it) != null } ?: (if (wanted.isEmpty()) "com.google" else return false)
        ELog.i("hisob qo'shish so'rovi ($a, $type) -> virtual autentifikator")
        return AccountsHook.startAddAccount(type)
    }
}
