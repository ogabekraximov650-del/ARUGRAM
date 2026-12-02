package uz.arumediatv.com.core

import android.content.ContentValues
import android.content.Context
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.MediaStore
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * UZ: QOTISH TASHXISI. Asosiy oqim 120 ms dan uzoq band bo'lsa (ekran qotganda), ayrim fon oqim har 25 ms da asosiy oqimning stekini yozib oladi —
 *     ya'ni "qotish paytida asosiy oqim NIMA bilan band edi" aniq ko'rinadi. Ilova fonga ketganda hisobot telefonning **Yuklashlar (Download)**
 *     papkasiga `arumediatv_qotish_<sana>.txt` bo'lib saqlanadi (halokat hisobotidagidek) — shuni yuborsangiz sababi aniq topiladi.
 *     Sezilarli yuk yo'q: fon oqim eng past ustuvorlikda, qotmayotganda har 50 ms da bitta xabar yuboradi.
 * EN: stall diagnosis: when the main thread is blocked > 120 ms, a low-priority watcher samples its stack every 25 ms; the aggregated report
 *     (top stacks, longest stalls) is saved to Downloads when the app goes to the background.
 * RU: diagnostika zavisanii: pri zavisanii glavnogo potoka > 120 ms nablyudatel kazhdye 25 ms snimaet ego stek; otchet sokhranyaetsya v Download.
 */
object JankWatch {
    private const val BLOCK_MS = 120L
    private const val SAMPLE_MS = 25L

    private val main = Handler(Looper.getMainLooper())
    private val lock = Any()
    private val stacks = HashMap<String, Int>()
    private val longest = ArrayList<Pair<Long, String>>() // (ms, eng ko'p uchragan stek)
    private var blocks = 0
    private var totalBlockedMs = 0L
    private var started = false
    private var dumped = 0

    @Volatile private var ack = true

    fun start() {
        synchronized(lock) { if (started) return; started = true }
        Thread({ loop() }, "jankwatch").apply {
            isDaemon = true
            priority = Thread.MIN_PRIORITY
            start()
        }
    }

    private fun loop() {
        val mainThread = Looper.getMainLooper().thread
        while (true) {
            try {
                ack = false
                val t0 = SystemClock.uptimeMillis()
                main.post { ack = true }
                var local: HashMap<String, Int>? = null
                while (!ack) {
                    Thread.sleep(SAMPLE_MS)
                    if (SystemClock.uptimeMillis() - t0 > BLOCK_MS) {
                        val sig = signature(mainThread.stackTrace)
                        if (sig.isNotEmpty()) {
                            val m = local ?: HashMap<String, Int>().also { local = it }
                            m[sig] = (m[sig] ?: 0) + 1
                        }
                    }
                }
                val dt = SystemClock.uptimeMillis() - t0
                if (dt > BLOCK_MS) {
                    synchronized(lock) {
                        blocks++
                        totalBlockedMs += dt
                        local?.forEach { (k, v) -> stacks[k] = (stacks[k] ?: 0) + v }
                        val top = local?.maxByOrNull { it.value }?.key ?: "(stek olinmadi)"
                        longest.add(dt to top)
                        longest.sortByDescending { it.first }
                        while (longest.size > 8) longest.removeAt(longest.size - 1)
                        if (stacks.size > 400) stacks.entries.sortedBy { it.value }.take(100).forEach { stacks.remove(it.key) }
                    }
                }
                Thread.sleep(50)
            } catch (_: InterruptedException) {
                return
            } catch (_: Throwable) {
            }
        }
    }

    /** Stekning boshidagi mazmunli qatorlari (tizim/Java ichki qatorlarisiz bosh qismi). */
    private fun signature(st: Array<StackTraceElement>): String =
        st.asSequence().take(14).joinToString("\n    ") { "${it.className.substringAfterLast('.')}.${it.methodName}(${it.fileName ?: "?"}:${it.lineNumber})" }

    /** Ilova fonga ketganda chaqiriladi: yetarli ma'lumot bo'lsa hisobot Download'ga yoziladi (har ishga tushishda eng ko'pi bilan 2 marta). */
    fun dump(ctx: Context) {
        val text = synchronized(lock) {
            if (blocks < 3 || dumped >= 2) return
            dumped++
            buildString {
                appendLine("ARUMEDIATV qotish hisoboti")
                appendLine("Qurilma: ${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE} (SDK ${Build.VERSION.SDK_INT}), kuchsiz=${Perf.low}")
                appendLine("Qotishlar (>${BLOCK_MS} ms): $blocks ta, jami ${totalBlockedMs} ms; eng uzunlari: ${longest.joinToString { "${it.first} ms" }}")
                appendLine()
                appendLine("=== ASOSIY OQIM STEKLARI (eng ko'p uchraganlari; son = ${SAMPLE_MS} ms li namunalar) ===")
                stacks.entries.sortedByDescending { it.value }.take(12).forEach { (k, v) -> appendLine("[$v]"); appendLine("    $k"); appendLine() }
                appendLine("=== ENG UZUN QOTISHLARNING STEKI ===")
                longest.forEach { (ms, k) -> appendLine("$ms ms:"); appendLine("    $k"); appendLine() }
            }
        }
        try {
            val stamp = SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US).format(Date())
            val name = "arumediatv_qotish_$stamp.txt"
            val body = text.toByteArray()
            if (Build.VERSION.SDK_INT >= 29) {
                val cv = ContentValues().apply {
                    put(MediaStore.Downloads.DISPLAY_NAME, name)
                    put(MediaStore.Downloads.MIME_TYPE, "text/plain")
                    put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
                }
                val uri = ctx.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, cv) ?: return
                ctx.contentResolver.openOutputStream(uri)?.use { it.write(body) }
            } else {
                val dir = ctx.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS) ?: return
                File(dir, name).writeBytes(body)
            }
        } catch (_: Throwable) {
        }
    }
}
