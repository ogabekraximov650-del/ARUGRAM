package uz.aruspace.app.engine

import android.app.Notification
import android.graphics.drawable.Icon
import java.lang.reflect.InvocationHandler
import java.lang.reflect.Method

/**
 * Virtual ilova bildirishnomasidagi kichik belgi (resurs) virtual paketga tegishli — tizim uni topolmay rad etadi
 * ("couldn't create icon") va foreground servis/ilova qulaydi. Resurs belgilarni asosiy ilova belgisiga almashtiramiz.
 */
internal object NotificationFix {
    fun fix(n: Any?) {
        val notif = n as? Notification ?: return
        try {
            val host = GuestProcess.hostPkg
            val res = GuestProcess.app.applicationInfo.icon.takeIf { it != 0 } ?: android.R.drawable.sym_def_app_icon
            Refl.trySet(notif, "mSmallIcon", Icon.createWithResource(host, res))
            Refl.trySet(notif, "icon", res)
            val large = Refl.get(notif, "mLargeIcon") as? Icon
            if (large != null) {
                val type = Refl.method(Icon::class.java, "getType").invoke(large) as? Int
                val resPkg = if (type == 2) Refl.method(Icon::class.java, "getResPackage").invoke(large) as? String else null
                if (resPkg != null && resPkg != host) Refl.trySet(notif, "mLargeIcon", null)
            }
        } catch (t: Throwable) {
            ELog.w("bildirishnoma belgisi: ${t.message}")
        }
    }

    fun install() {
        val nm = android.app.NotificationManager::class.java
        Refl.method(nm, "getService").invoke(null)
        val real = Refl.getStatic(nm, "sService") ?: error("sService null")
        Refl.setStatic(nm, "sService", Hooks.proxy("android.app.INotificationManager", NmHandler(real)))
    }

    private class NmHandler(private val real: Any) : InvocationHandler {
        override fun invoke(proxy: Any, method: Method, args: Array<Any?>?): Any? {
            args?.forEach { if (it is Notification) fix(it) }
            Hooks.rewrite(args)
            return try {
                Hooks.invokeReal(real, method, args)
            } catch (t: Throwable) {
                if (method.name.startsWith("enqueueNotification")) {
                    ELog.w("bildirishnoma rad etildi: ${t.message}")
                    null
                } else {
                    throw t
                }
            }
        }
    }
}
