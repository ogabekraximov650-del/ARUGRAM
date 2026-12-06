package uz.arumediatv.com.data

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.Request
import uz.arumediatv.com.AppServices
import uz.arumediatv.com.BuildConfig
import java.io.File

/**
 * UZ: qismning kadrlari — Telegram slaydshou postida ishlatiladigan 2..10 ta kadr (`GET /api/epizods/<a>/<s>/<e>/frames`).
 *     Javob: `[4 bayt uzunlik][JPEG]` takrori; diskda keshlanadi (kadrlar o'zgarmaydi).
 * EN: the episode's frames (the ones used in the Telegram slideshow post); cached on disk.
 */
object EpisodeFrames {
    private val mem = HashMap<String, List<ByteArray>>()

    private fun split(b: ByteArray): List<ByteArray> {
        val out = ArrayList<ByteArray>()
        var p = 0
        while (p + 4 <= b.size) {
            val n = ((b[p].toInt() and 255) shl 24) or ((b[p + 1].toInt() and 255) shl 16) or ((b[p + 2].toInt() and 255) shl 8) or (b[p + 3].toInt() and 255)
            p += 4
            if (n < 3 || p + n > b.size) break
            out += b.copyOfRange(p, p + n)
            p += n
        }
        return out
    }

    /** Kadr baytlari; bo'sh — yo'q yoki olinmadi. */
    suspend fun load(a: Long, s: Long, e: Long): List<ByteArray> = withContext(Dispatchers.IO) {
        val key = "$a:$s:$e"
        synchronized(mem) { mem[key] }?.let { return@withContext it }
        val f = File(File(AppServices.appContext.filesDir, "cache").apply { mkdirs() }, "frames_${a}_${s}_$e.bin")
        val frames = (if (f.exists()) split(f.readBytes()) else emptyList()).ifEmpty {
            try {
                val r = Request.Builder().url("${BuildConfig.API_BASE}/api/epizods/$a/$s/$e/frames").build()
                Http.client.newCall(r).execute().use { resp ->
                    if (!resp.isSuccessful) emptyList()
                    else resp.body?.bytes()?.let { raw -> split(raw).also { l -> if (l.isNotEmpty()) f.writeBytes(raw) } } ?: emptyList()
                }
            } catch (_: Exception) {
                emptyList()
            }
        }
        if (frames.isNotEmpty()) synchronized(mem) { mem[key] = frames }
        frames
    }

    fun decode(b: ByteArray, maxW: Int): Bitmap? = try {
        val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(b, 0, b.size, o)
        var ss = 1
        while (o.outWidth / (ss * 2) >= maxW) ss *= 2
        BitmapFactory.decodeByteArray(b, 0, b.size, BitmapFactory.Options().apply { inSampleSize = ss })
    } catch (_: Throwable) {
        null
    }
}
