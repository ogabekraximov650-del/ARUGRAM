package uz.aruspace.app.engine

import android.content.Context
import android.util.Log
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Dvigatel jurnali: `logcat` da `DSENG` tegi bilan VA `files/engine.log` faylida (logcat buferi kichik, eski qatorlar tez yo'qoladi).
 * Sozlamadagi "Jurnalni ulashish" ikkalasini ham oladi. Bir nechta jarayon bir faylga qo'shib yozadi.
 */
object ELog {
    const val TAG = "DSENG"
    private const val MAX_BYTES = 256 * 1024

    @Volatile
    private var file: File? = null
    private val fmt = SimpleDateFormat("MM-dd HH:mm:ss.SSS", Locale.US)

    fun attach(ctx: Context) {
        try {
            val f = logFile(ctx)
            if (f.exists() && f.length() > MAX_BYTES) f.writeText("")
            file = f
        } catch (_: Throwable) {
        }
    }

    /** Jurnal papkasi: `Android/data/<paket>/files` (fayl menejerida ko'rinadi); bo'lmasa — ichki `files`. */
    fun logFile(ctx: Context): File {
        val dir = try {
            ctx.getExternalFilesDir(null)?.also { it.mkdirs() }?.takeIf { it.isDirectory }
        } catch (_: Throwable) {
            null
        } ?: ctx.filesDir
        return File(dir, "engine.log")
    }

    private fun write(level: String, msg: String) {
        val f = file ?: return
        try {
            synchronized(this) {
                f.appendText("${fmt.format(Date())} ${android.os.Process.myPid()} $level $msg\n")
            }
        } catch (_: Throwable) {
        }
    }

    fun i(msg: String) {
        Log.i(TAG, msg)
        write("I", msg)
    }

    fun w(msg: String) {
        Log.w(TAG, msg)
        write("W", msg)
    }

    fun e(msg: String, t: Throwable? = null) {
        Log.e(TAG, msg, t)
        write("E", msg + (t?.let { "\n" + Log.getStackTraceString(it) } ?: ""))
    }
}
