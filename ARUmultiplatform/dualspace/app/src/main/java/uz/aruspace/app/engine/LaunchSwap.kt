package uz.aruspace.app.engine

import android.content.Intent
import android.os.Handler

/**
 * `ActivityThread.mH` ga qo'yiladigan callback: tizim stub activity'ni ochish uchun `EXECUTE_TRANSACTION` (159) yuborganda,
 * ichidagi `LaunchActivityItem` ning `mInfo`/`mIntent` maydonlarini virtual ilovaning haqiqiy activity'siga almashtiradi.
 * Shundan keyin `ActivityThread` virtual ilovaning `LoadedApk`, `Application` va `Activity` sinflarini o'zi yaratadi.
 */
object LaunchSwap {
    private val stubs: MutableMap<Intent, Intent> = java.util.Collections.synchronizedMap(java.util.WeakHashMap())

    /** `swapIntent` almashtirgan haqiqiy Intent'ga mos stub Intent (tizimdagi yozuv kaliti), yo'q bo'lsa null. */
    internal fun stubOf(real: Intent): Intent? = stubs[real]

    private const val EXECUTE_TRANSACTION = 159
    private const val CREATE_SERVICE = 114
    private const val SERVICE_ARGS = 115
    private const val BIND_SERVICE = 121
    private const val UNBIND_SERVICE = 122

    fun install(activityThread: Any) {
        val h = Refl.get(activityThread, "mH") as Handler
        val old = Refl.field(Handler::class.java, "mCallback").get(h) as? Handler.Callback
        val cb = Handler.Callback { msg ->
            try {
                when (msg.what) {
                    EXECUTE_TRANSACTION -> swap(msg.obj)
                    CREATE_SERVICE -> swapCreateService(msg.obj)
                    SERVICE_ARGS -> swapIntent(msg.obj, "args")
                    BIND_SERVICE, UNBIND_SERVICE -> swapIntent(msg.obj, "intent")
                }
            } catch (t: Throwable) {
                ELog.e("LaunchSwap xatosi (what=${msg.what})", t)
            }
            old?.handleMessage(msg) ?: false
        }
        Refl.setIn(h, Handler::class.java, "mCallback", cb)
        ELog.i("LaunchSwap o'rnatildi")
    }

    private fun swap(transaction: Any?) {
        if (transaction == null) return
        val callbacks = Refl.get(transaction, "mActivityCallbacks") as? List<*> ?: return
        for (item in callbacks) {
            if (item == null || item.javaClass.name != "android.app.servertransaction.LaunchActivityItem") continue
            val stub = Refl.get(item, "mIntent") as? Intent ?: continue
            stub.setExtrasClassLoader(Engine::class.java.classLoader)
            val pkg = stub.getStringExtra(Engine.EXTRA_PKG) ?: continue
            val activity = stub.getStringExtra(Engine.EXTRA_ACTIVITY) ?: continue
            @Suppress("DEPRECATION")
            val real = stub.getParcelableExtra<Intent>(Engine.EXTRA_INTENT)
            val info = GuestPackages.activityInfo(pkg, activity)
            if (info == null || real == null) {
                ELog.e("almashtirib bo'lmadi: $pkg/$activity (info=${info != null}, intent=${real != null})")
                continue
            }
            val current = Engine.guestPkg
            if (current != null && current != pkg) {
                ELog.e("bu jarayon $current uchun band, $pkg ni yuklab bo'lmaydi")
                continue
            }
            Engine.guestPkg = pkg
            Engine.markRunning(GuestProcess.app, GuestProcess.slot, pkg)
            Refl.set(item, "mInfo", info)
            Refl.set(item, "mIntent", real)
            ELog.i("almashtirildi: ${stub.component?.shortClassName} -> $pkg/$activity")
        }
    }

    /** `CreateServiceData.info` (stub servis) -> virtual servisning `ServiceInfo`si. */
    private fun swapCreateService(data: Any?) {
        if (data == null) return
        val info = Refl.get(data, "info") as? android.content.pm.ServiceInfo ?: return
        val (pkg, cls) = ServiceStubs.resolve(info.name) ?: return
        val current = Engine.guestPkg
        if (current != null && current != pkg) {
            ELog.e("bu jarayon $current uchun band, servis $pkg/$cls yuklanmadi")
            return
        }
        val si = GuestPackages.info(pkg)?.pi?.services?.firstOrNull { it.name == cls }
        if (si == null) {
            ELog.e("servis topilmadi: $pkg/$cls")
            return
        }
        Engine.guestPkg = pkg
        Engine.markRunning(GuestProcess.app, GuestProcess.slot, pkg)
        Refl.set(data, "info", si)
        ELog.i("servis almashtirildi: ${info.name.substringAfterLast('.')} -> $pkg/$cls")
    }

    /** Servis chaqiruvlaridagi stub Intent'ni virtual (haqiqiy) Intent'ga qaytaradi. */
    private fun swapIntent(data: Any?, field: String) {
        if (data == null) return
        val stub = Refl.get(data, field) as? Intent ?: return
        stub.setExtrasClassLoader(Engine::class.java.classLoader)
        @Suppress("DEPRECATION")
        val real = stub.getParcelableExtra<Intent>(Engine.EXTRA_INTENT) ?: return
        Refl.set(data, field, real)
        // Tizim bog'lanishni STUB intent bo'yicha saqlaydi: publishService/unbindFinished da ham stub intent qaytarilishi shart,
        // aks holda ServiceConnection.onServiceConnected hech qachon chaqirilmaydi.
        if (field == "intent") stubs[real] = stub
        if (real.action == "android.accounts.AccountAuthenticator") ELog.i("autentifikator xabari ($field): ${real.component?.shortClassName}")
    }
}
