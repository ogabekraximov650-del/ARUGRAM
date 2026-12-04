package uz.aruspace.app.engine

import android.util.Log

/** Dvigatel jurnali: `logcat` da `DSENG` tegi bilan (Sozlamadagi "Jurnalni ulashish" shu qatorlarni ham oladi). */
object ELog {
    const val TAG = "DSENG"

    fun i(msg: String) {
        Log.i(TAG, msg)
    }

    fun w(msg: String) {
        Log.w(TAG, msg)
    }

    fun e(msg: String, t: Throwable? = null) {
        Log.e(TAG, msg, t)
    }
}
