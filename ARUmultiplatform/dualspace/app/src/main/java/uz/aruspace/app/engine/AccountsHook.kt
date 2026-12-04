package uz.aruspace.app.engine

import android.accounts.Account
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Binder
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.IInterface
import android.os.Looper
import android.os.Parcel
import android.os.Process
import java.lang.reflect.InvocationHandler
import java.lang.reflect.Method
import java.lang.reflect.Proxy

/**
 * Virtual `AccountManager` xizmati. `ServiceManager.sCache["account"]` ga soxta Binder qo'yiladi: `IAccountManager.Stub.asInterface`
 * uning `queryLocalInterface` orqali bizning proksimizni oladi. Virtual autentifikatori bor hisob turlari (masalan `com.google`)
 * bizning omborimizda saqlanadi, "hisob qo'shish/token olish" esa virtual autentifikator servisiga yo'naltiriladi.
 * Shunda Google orqali kirishda hisob bo'lmasa, virtual GMS o'zining "Hisob qo'shish" sahifasini ochadi.
 */
internal object AccountsHook {
    private const val IFACE = "android.accounts.IAccountManager"

    /** Virtual autentifikatordan "hisob qo'shish" sahifasini so'raydi va uni ochadi. Autentifikator bo'lmasa — false. */
    @Volatile
    private var lastAdd = 0L

    fun startAddAccount(type: String): Boolean {
        if (Authenticators.find(type) == null) return false
        val now = System.currentTimeMillis()
        if (now - lastAdd < 30_000) {
            ELog.i("hisob qo'shish so'rovi takrorlandi — o'tkazib yuborildi")
            return true
        }
        lastAdd = now
        val options = Bundle()
        callAuthenticatorCb(type, options, { b ->
            @Suppress("DEPRECATION")
            val i = b.getParcelable<Intent>("intent")
            if (i != null) {
                i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                ELog.i("hisob qo'shish sahifasi ochilmoqda: ${i.component?.flattenToShortString()}")
                GuestProcess.app.startActivity(i)
            } else {
                ELog.i("addAccount natijasi (intent yo'q): ${b.keySet()}")
            }
        }, { ELog.e("addAccount xatosi: $it") }) { auth, resp ->
            callIface(auth, "addAccount", resp, type, null, null, options)
        }
        return true
    }

    fun install() {
        val sm = Refl.cls("android.os.ServiceManager")
        @Suppress("UNCHECKED_CAST")
        val cache = Refl.getStatic(sm, "sCache") as MutableMap<String, IBinder>
        val realBinder = Refl.method(sm, "getService", String::class.java).invoke(null, "account") as? IBinder ?: error("account xizmati yo'q")
        val realIface = Refl.cls("$IFACE\$Stub").getMethod("asInterface", IBinder::class.java).invoke(null, realBinder) ?: error("asInterface null")
        var fake: IBinder? = null
        val proxy = Hooks.proxy(IFACE, AccountsHandler(realIface) { fake!! })
        fake = object : Binder() {
            override fun queryLocalInterface(descriptor: String): IInterface? = if (descriptor == IFACE) proxy as IInterface else null
            override fun getInterfaceDescriptor(): String = IFACE
        }
        cache["account"] = fake
    }
}

private class AccountsHandler(private val real: Any, private val binder: () -> IBinder) : InvocationHandler {

    private fun virtualType(type: String?): Boolean = type != null && Authenticators.find(type) != null

    override fun invoke(proxy: Any, method: Method, args: Array<Any?>?): Any? {
        val a = args ?: arrayOf()
        try {
            when (method.name) {
                "asBinder" -> return binder()
                "getAccounts", "getAccountsAsUser", "getAccountsByTypeForPackage" -> {
                    val type = a.getOrNull(0) as? String
                    if (virtualType(type)) return VirtualAccounts.list(type).toTypedArray()
                    if (type == null) return merge(Hooks.invokeReal(real, method, rewritten(a)), VirtualAccounts.list(null))
                }
                "getAccountsForPackage" -> return merge(Hooks.invokeReal(real, method, rewritten(a)), VirtualAccounts.list(null))
                "getAccountsByFeatures" -> {
                    val type = a.getOrNull(1) as? String
                    if (virtualType(type)) {
                        respond(a[0], Bundle().apply { putParcelableArray("accounts", VirtualAccounts.list(type).toTypedArray()) })
                        return null
                    }
                }
                "hasFeatures" -> {
                    val acc = a.getOrNull(1) as? Account
                    if (acc != null && virtualType(acc.type)) {
                        respond(a[0], Bundle().apply { putBoolean("booleanResult", true) })
                        return null
                    }
                }
                "addAccountExplicitly", "addAccountExplicitlyWithVisibility" -> {
                    val acc = a.getOrNull(0) as? Account
                    if (acc != null && virtualType(acc.type)) {
                        val extras = a.getOrNull(2) as? Bundle
                        val ud = HashMap<String, String>()
                        extras?.keySet()?.forEach { k -> extras.getString(k)?.let { ud[k] = it } }
                        return VirtualAccounts.add(acc, a.getOrNull(1) as? String, ud)
                    }
                }
                "removeAccount", "removeAccountAsUser" -> {
                    val acc = a.getOrNull(1) as? Account
                    if (acc != null && virtualType(acc.type)) {
                        val ok = VirtualAccounts.remove(acc)
                        respond(a[0], Bundle().apply { putBoolean("booleanResult", ok) })
                        return null
                    }
                }
                "getPassword" -> (a.getOrNull(0) as? Account)?.let { if (virtualType(it.type)) return VirtualAccounts.password(it) }
                "setPassword" -> (a.getOrNull(0) as? Account)?.let { if (virtualType(it.type)) { VirtualAccounts.setPassword(it, a[1] as? String); return null } }
                "clearPassword" -> (a.getOrNull(0) as? Account)?.let { if (virtualType(it.type)) { VirtualAccounts.setPassword(it, null); return null } }
                "getUserData" -> (a.getOrNull(0) as? Account)?.let { if (virtualType(it.type)) return VirtualAccounts.userData(it, a[1] as String) }
                "setUserData" -> (a.getOrNull(0) as? Account)?.let { if (virtualType(it.type)) { VirtualAccounts.setUserData(it, a[1] as String, a[2] as? String); return null } }
                "peekAuthToken" -> (a.getOrNull(0) as? Account)?.let { if (virtualType(it.type)) return VirtualAccounts.token(it, a[1] as String) }
                "setAuthToken" -> (a.getOrNull(0) as? Account)?.let { if (virtualType(it.type)) { VirtualAccounts.setToken(it, a[1] as String, a[2] as? String); return null } }
                "invalidateAuthToken" -> (a.getOrNull(0) as? String)?.let { if (virtualType(it)) { VirtualAccounts.invalidate(it, a[1] as String); return null } }
                "accountAuthenticated" -> (a.getOrNull(0) as? Account)?.let { if (virtualType(it.type)) return true }
                "setAccountVisibility", "setAccountVisibilityAsUser" -> (a.getOrNull(0) as? Account)?.let { if (virtualType(it.type)) return true }
                "getAccountVisibility" -> (a.getOrNull(0) as? Account)?.let { if (virtualType(it.type)) return 1 }
                "getAuthToken" -> {
                    val acc = a.getOrNull(1) as? Account
                    if (acc != null && virtualType(acc.type)) {
                        val type = a[2] as String
                        val options = (a.getOrNull(5) as? Bundle) ?: Bundle()
                        VirtualAccounts.token(acc, type)?.let { cached ->
                            respond(a[0], Bundle().apply {
                                putString("authAccount", acc.name); putString("accountType", acc.type); putString("authtoken", cached)
                            })
                            return null
                        }
                        callAuthenticator(acc.type, a[0], options) { auth, resp -> callIface(auth, "getAuthToken", resp, acc, type, options) }
                        return null
                    }
                }
                "addAccount", "addAccountAsUser" -> {
                    val type = a.getOrNull(1) as? String
                    if (virtualType(type)) {
                        val options = (a.getOrNull(5) as? Bundle) ?: Bundle()
                        val feats = a.getOrNull(3) as? Array<*>
                        callAuthenticator(type!!, a[0], options) { auth, resp ->
                            callIface(auth, "addAccount", resp, type, a[2] as? String, feats?.filterIsInstance<String>()?.toTypedArray(), options)
                        }
                        return null
                    }
                }
                "updateCredentials" -> {
                    val acc = a.getOrNull(1) as? Account
                    if (acc != null && virtualType(acc.type)) {
                        val options = (a.getOrNull(4) as? Bundle) ?: Bundle()
                        callAuthenticator(acc.type, a[0], options) { auth, resp -> callIface(auth, "updateCredentials", resp, acc, a[2] as? String, options) }
                        return null
                    }
                }
                "confirmCredentialsAsUser" -> {
                    val acc = a.getOrNull(1) as? Account
                    if (acc != null && virtualType(acc.type)) {
                        val options = (a.getOrNull(2) as? Bundle) ?: Bundle()
                        callAuthenticator(acc.type, a[0], options) { auth, resp -> callIface(auth, "confirmCredentials", resp, acc, options) }
                        return null
                    }
                }
            }
        } catch (t: Throwable) {
            ELog.e("AccountsHandler.${method.name}", t)
            val resp = a.getOrNull(0)
            if (resp != null && method.returnType == Void.TYPE) {
                fail(resp, t.message ?: t.javaClass.simpleName)
                return null
            }
        }
        return Hooks.invokeReal(real, method, rewritten(a))
    }

    private fun rewritten(a: Array<Any?>): Array<Any?> {
        Hooks.rewrite(a)
        return a
    }

    private fun merge(system: Any?, extra: List<Account>): Any? {
        val base = (system as? Array<*>)?.filterIsInstance<Account>() ?: emptyList()
        return (base + extra).toTypedArray()
    }

    // ── IAccountManagerResponse (chaqiruvchiga javob) ──
    private fun respond(resp: Any?, b: Bundle) {
        if (resp == null) return
        Refl.cls("android.accounts.IAccountManagerResponse").getMethod("onResult", Bundle::class.java).invoke(resp, b)
    }

    private fun fail(resp: Any?, msg: String) {
        if (resp == null) return
        try {
            Refl.cls("android.accounts.IAccountManagerResponse").getMethod("onError", Int::class.javaPrimitiveType, String::class.java).invoke(resp, 1, msg)
        } catch (t: Throwable) {
            ELog.w("javob xatosi: ${t.message}")
        }
    }

    private fun callIface(target: Any, name: String, vararg args: Any?) = uz.aruspace.app.engine.callIface(target, name, *args)

    private fun callAuthenticator(type: String, resp: Any?, options: Bundle, work: (Any, Any) -> Unit) =
        callAuthenticatorCb(type, options, { respond(resp, it) }, { fail(resp, it) }, work)
}

private val mainHandler = Handler(Looper.getMainLooper())

internal fun callIface(target: Any, name: String, vararg args: Any?) {
    val m = target.javaClass.methods.firstOrNull { it.name == name && it.parameterTypes.size == args.size }
        ?: error("autentifikatorda $name yo'q")
    m.invoke(target, *args)
}

/** Virtual autentifikator servisiga ulanib, `work` ni bajaradi; natija `onResult`/`onError` ga keladi. */
internal fun callAuthenticatorCb(type: String, options: Bundle, onResult: (Bundle) -> Unit, onError: (String) -> Unit, work: (Any, Any) -> Unit) {
    val t = Authenticators.find(type) ?: run { onError("autentifikator topilmadi: $type"); return }
    options.putInt("callerUid", Process.myUid())
    options.putInt("callerPid", Process.myPid())
    options.putString("androidPackageName", GuestProcess.hostPkg)
    val intent = Intent("android.accounts.AccountAuthenticator").setComponent(ComponentName(t.pkg, t.cls))
    val ctx = GuestProcess.app
    lateinit var conn: ServiceConnection
    var connected = false
    val response = AuthResponse { code, bundle, err ->
        try {
            when (code) {
                1 -> onResult(bundle ?: Bundle())
                3 -> onError(err ?: "xato")
            }
        } catch (e: Throwable) {
            ELog.w("autentifikator javobi: ${e.message}")
        }
        if (code != 2) mainHandler.post { try { ctx.unbindService(conn) } catch (_: Throwable) {} }
    }
    conn = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName?, service: IBinder?) {
            try {
                val auth = Refl.cls("android.accounts.IAccountAuthenticator\$Stub").getMethod("asInterface", IBinder::class.java).invoke(null, service)!!
                connected = true
                ELog.i("autentifikatorga ulandi: ${t.pkg}/${t.cls}")
                work(auth, response.iface)
            } catch (e: Throwable) {
                ELog.e("autentifikator chaqiruvi", e.cause ?: e)
                onError((e.cause ?: e).message ?: "xato")
            }
        }

        override fun onServiceDisconnected(name: ComponentName?) {
            ELog.w("autentifikator ulanishi uzildi: ${t.cls}")
        }

        override fun onNullBinding(name: ComponentName?) {
            ELog.e("autentifikator onBind NULL qaytardi: ${t.cls}")
            onError("autentifikator javob bermadi (null)")
        }

        override fun onBindingDied(name: ComponentName?) {
            ELog.e("autentifikator jarayoni o'ldi: ${t.cls}")
            onError("autentifikator jarayoni to'xtadi")
        }
    }
    mainHandler.postDelayed({
        if (!connected) ELog.w("autentifikator 40 soniyada ulanmadi: ${t.cls}")
    }, 40_000)
    val ok = ctx.bindService(intent, conn, Context.BIND_AUTO_CREATE)
    ELog.i("autentifikatorga bind: ${t.pkg}/${t.cls} -> $ok")
    if (!ok) onError("autentifikatorga ulanib bo'lmadi")
}

/** `IAccountAuthenticatorResponse` (oneway): autentifikator natijani shu Binder orqali qaytaradi. */
private class AuthResponse(private val cb: (Int, Bundle?, String?) -> Unit) {
    private val descriptor = "android.accounts.IAccountAuthenticatorResponse"

    val binder: IBinder = object : Binder() {
        override fun onTransact(code: Int, data: Parcel, reply: Parcel?, flags: Int): Boolean {
            when (code) {
                1 -> {
                    data.enforceInterface(descriptor)
                    val b = if (data.readInt() != 0) Bundle.CREATOR.createFromParcel(data) else null
                    cb(1, b, null)
                }
                2 -> {
                    data.enforceInterface(descriptor)
                    cb(2, null, null)
                }
                3 -> {
                    data.enforceInterface(descriptor)
                    val c = data.readInt()
                    val m = data.readString()
                    cb(3, null, "$c: $m")
                }
                else -> return super.onTransact(code, data, reply, flags)
            }
            reply?.writeNoException()
            return true
        }

        override fun getInterfaceDescriptor(): String = descriptor
    }

    val iface: Any = Refl.cls(descriptor).let { c ->
        Proxy.newProxyInstance(c.classLoader ?: ClassLoader.getSystemClassLoader(), arrayOf(c)) { _, m, _ ->
            if (m.name == "asBinder") binder else null
        }
    }
}
