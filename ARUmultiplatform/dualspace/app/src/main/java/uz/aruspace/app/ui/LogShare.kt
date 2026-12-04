package uz.aruspace.app.ui

import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.content.FileProvider
import java.io.File
import uz.aruspace.app.engine.ELog
import uz.aruspace.app.engine.Engine

/** Jurnalni (`logcat`, faqat shu ilova UID'i) faylga yozib, tizim "ulashish" oynasi orqali yuboradi. */
object LogShare {
    /** Xato bo'lsa — matn, bo'lmasa null. Bloklaydi (logcat o'qiydi) — faqat `Dispatchers.IO` da chaqiring. */
    fun share(ctx: Context): String? =
        try {
            val dir = File(ctx.cacheDir, "logs").apply { mkdirs() }
            val f = File(dir, "aruspace_log.txt")
            val p = Runtime.getRuntime().exec(arrayOf("logcat", "-d", "-v", "threadtime", "-t", "8000"))
            val text = p.inputStream.bufferedReader().readText()
            val header = buildString {
                appendLine("ARU Space jurnali")
                appendLine("qurilma: ${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE} (SDK ${Build.VERSION.SDK_INT})")
                appendLine("ABI: ${Build.SUPPORTED_ABIS.joinToString()}")
                appendLine("dvigatel qo'llanadi: ${Engine.supported}")
                appendLine("----")
            }
            val engineLog = try {
                ELog.logFile(ctx).takeIf { it.exists() }?.readText()?.takeLast(200_000) ?: "(engine.log yo'q)"
            } catch (_: Throwable) {
                "(engine.log o'qilmadi)"
            }
            f.writeText(header + "==== engine.log (DSENG) ====\n" + engineLog + "\n==== logcat ====\n" + text)
            val uri = FileProvider.getUriForFile(ctx, "${ctx.packageName}.files", f)
            val send = Intent(Intent.ACTION_SEND)
                .setType("text/plain")
                .putExtra(Intent.EXTRA_STREAM, uri)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            ctx.startActivity(Intent.createChooser(send, "Jurnalni ulashish").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            null
        } catch (t: Throwable) {
            "Jurnalni tayyorlab bo'lmadi: ${t.message ?: t.javaClass.simpleName}"
        }
}
