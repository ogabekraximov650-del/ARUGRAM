package uz.aruspace.app.engine

import android.content.Intent
import android.os.Handler

/**
 * `ActivityThread.mH` ga qo'yiladigan callback: tizim stub activity'ni ochish uchun `EXECUTE_TRANSACTION` (159) yuborganda,
 * ichidagi `LaunchActivityItem` ning `mInfo`/`mIntent` maydonlarini virtual ilovaning haqiqiy activity'siga almashtiradi.
 * Shundan keyin `ActivityThread` virtual ilovaning `LoadedApk`, `Application` va `Activity` sinflarini o'zi yaratadi.
 */
object LaunchSwap {
    private const val EXECUTE_TRANSACTION = 159

    fun install(activityThread: Any) {
        val h = Refl.get(activityThread, "mH") as Handler
        val old = Refl.field(Handler::class.java, "mCallback").get(h) as? Handler.Callback
        val cb = Handler.Callback { msg ->
            if (msg.what == EXECUTE_TRANSACTION) {
                try {
                    swap(msg.obj)
                } catch (t: Throwable) {
                    ELog.e("LaunchSwap xatosi", t)
                }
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
}
