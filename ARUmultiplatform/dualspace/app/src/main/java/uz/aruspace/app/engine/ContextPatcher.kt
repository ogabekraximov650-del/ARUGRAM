package uz.aruspace.app.engine

import android.content.Context
import android.content.ContextWrapper

/**
 * Virtual ilovaning `ContextImpl`ida tizimga ketadigan paket nomlarini (`mBasePackageName`, `mOpPackageName`) ASOSIY ilova
 * nomiga almashtiradi. Tizim (system_server) chaqiruvchi paketni jarayonning haqiqiy UID'i bilan solishtiradi, shuning uchun
 * virtual paket nomi "Package X does not belong to uid" xatosini beradi. `getPackageName()` esa virtual nomni qaytarishda davom etadi.
 */
object ContextPatcher {
    fun patch(ctx: Context?) {
        if (ctx == null) return
        try {
            var c: Context = ctx
            var guard = 0
            while (c is ContextWrapper && guard++ < 16) {
                c = c.baseContext ?: break
            }
            val host = GuestProcess.hostPkg
            Refl.trySet(c, "mBasePackageName", host)
            Refl.trySet(c, "mOpPackageName", host)
            // ContentResolver paket nomini konstruktorda eslab qoladi (`mPackageName`) — uni ham almashtiramiz.
            try {
                c.contentResolver?.let { Refl.trySet(it, "mPackageName", host) }
            } catch (_: Throwable) {
            }
        } catch (t: Throwable) {
            ELog.w("Context patch xatosi: ${t.message}")
        }
    }
}
