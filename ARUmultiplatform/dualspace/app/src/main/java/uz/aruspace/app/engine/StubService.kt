package uz.aruspace.app.engine

import android.app.Service
import android.content.Intent
import android.os.IBinder

/**
 * Stub servis. Tizim uni ishga tushiradi, lekin `LaunchSwap` (CREATE_SERVICE) uni virtual ilovaning haqiqiy servisiga
 * almashtiradi. Bu sinf ishga tushsa — almashtirish ishlamagan: jurnalga yozib, o'zini to'xtatadi.
 */
open class StubService : Service() {
    override fun onBind(intent: Intent?): IBinder? {
        ELog.e("StubService.onBind (almashtirish ishlamadi): ${javaClass.simpleName}")
        return null
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        ELog.e("StubService.onStartCommand (almashtirish ishlamadi): ${javaClass.simpleName}")
        stopSelf()
        return START_NOT_STICKY
    }
}
