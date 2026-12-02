package uz.arumedia.app

import android.content.Context
import android.graphics.Bitmap
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.provider.OpenableColumns
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import org.json.JSONObject

sealed interface UpState {
    data object Idle : UpState
    data class Running(val done: Long, val total: Long) : UpState
    data class Done(val title: String) : UpState
    data class Failed(val message: String) : UpState
}

/**
 * Video yuklash (ARUMEDIATV support-chatidagidek): TELEFONNING O'ZI faylni 18 MiB bo'laklarga bo'ladi, har bo'lakni bitta kalit bilan
 * (AES-128-CTR, fayl bo'ylab davom etadigan hisoblagich) shifrlaydi va ketma-ket yuboradi; worker har bo'lakni Telegram "Storage" kanaliga saqlaydi.
 * Uzilsa shu joydan davom etadi (`pending`). Jarayon ekrandan mustaqil: UploadManager ilova doirasida ishlaydi.
 */
object UploadManager {
    private val _state = MutableStateFlow<UpState>(UpState.Idle)
    val state: StateFlow<UpState> = _state
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    fun reset() {
        if (_state.value !is UpState.Running) _state.value = UpState.Idle
    }

    fun start(ctx: Context, uri: Uri, title: String, kind: Int) {
        if (_state.value is UpState.Running) return
        val app = ctx.applicationContext
        _state.value = UpState.Running(0, 1)
        scope.launch {
            val err = runCatching { upload(app, uri, title, kind) }.getOrElse { it.message ?: "Yuklashda xato" }
            _state.value = if (err == null) UpState.Done(title) else UpState.Failed(err)
        }
    }

    private fun sizeOf(ctx: Context, uri: Uri): Long =
        ctx.contentResolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { if (it.moveToFirst()) it.getLong(0) else 0L } ?: 0L

    private fun secondsOf(ctx: Context, uri: Uri): Int = runCatching {
        val r = MediaMetadataRetriever()
        try {
            r.setDataSource(ctx, uri)
            ((r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L) / 1000).toInt().coerceIn(0, 86_400)
        } finally {
            r.release()
        }
    }.getOrDefault(0)

    /** Videoning birinchi kadridan <= 256 KB JPEG muqova (eng uzun tomoni 640 px) va uni shifrlaydi (hisoblagich videoniki bilan to'qnashmaydi). */
    private fun makeCover(ctx: Context, uri: Uri, keySpec: SecretKeySpec): ByteArray? = runCatching {
        val r = MediaMetadataRetriever()
        val frame = try {
            r.setDataSource(ctx, uri)
            r.getFrameAtTime(1_000_000, MediaMetadataRetriever.OPTION_CLOSEST_SYNC) ?: r.getFrameAtTime(0)
        } finally {
            r.release()
        } ?: return@runCatching null
        val k = 640f / maxOf(frame.width, frame.height)
        val bmp = if (k < 1f) Bitmap.createScaledBitmap(frame, (frame.width * k).toInt().coerceAtLeast(1), (frame.height * k).toInt().coerceAtLeast(1), true) else frame
        var q = 82
        var jpg: ByteArray
        do {
            val o = ByteArrayOutputStream()
            bmp.compress(Bitmap.CompressFormat.JPEG, q, o)
            jpg = o.toByteArray()
            q -= 12
        } while (jpg.size > Chunks.COVER_MAX && q > 10)
        if (jpg.size > Chunks.COVER_MAX) return@runCatching null
        val c = Cipher.getInstance("AES/CTR/NoPadding")
        c.init(Cipher.ENCRYPT_MODE, keySpec, IvParameterSpec(Chunks.ctrIv(Chunks.COVER_OFFSET)))
        c.doFinal(jpg)
    }.getOrNull()

    private fun skipFully(s: InputStream, n: Long) {
        var left = n
        while (left > 0) {
            val k = s.skip(left)
            if (k > 0) left -= k else if (s.read() >= 0) left-- else error("fayl kutilganidan qisqa")
        }
    }

    private fun readFully(s: InputStream, buf: ByteArray) {
        var off = 0
        while (off < buf.size) {
            val k = s.read(buf, off, buf.size - off)
            if (k < 0) error("fayl o'qib bo'lmadi (qisqa)")
            off += k
        }
    }

    /** `null` — muvaffaqiyat, aks holda xato matni. */
    private suspend fun upload(ctx: Context, uri: Uri, title: String, kind: Int): String? {
        val token = Auth.token ?: return "Avval tizimga kiring"
        val size = sizeOf(ctx, uri)
        if (size <= 0) return "Fayl hajmi aniqlanmadi"
        if (size > Chunks.MAX_FILE) return "Fayl 2 GB dan katta"
        val prefs = ctx.getSharedPreferences("arumedia_upload", Context.MODE_PRIVATE)
        // Uzilgan yuklash shu fayl bo'lsa — o'sha kalit va nom bilan davom etadi.
        val old = prefs.getString("pending", null)?.split("|")
        val resume = old != null && old.size == 4 && old[0] == uri.toString() && old[1] == size.toString()
        val key = if (resume) old!![2] else Chunks.hex(ByteArray(16).also { SecureRandom().nextBytes(it) })
        val init = JSONObject().put("size", size).put("key", key)
        if (resume) init.put("name", old!![3])
        val ir = Api.postJson("/api/up/init", init, token)
        if (!ir.ok) return ir.error
        val name = ir.json?.optString("name").orEmpty()
        val chunk = ir.json?.optLong("chunk", Chunks.SIZE) ?: Chunks.SIZE
        var done = ir.json?.optLong("done", 0L) ?: 0L
        if (name.isEmpty() || chunk != Chunks.SIZE) return "Server javobi noto'g'ri"
        prefs.edit().putString("pending", "$uri|$size|$key|$name").apply()

        val total = Chunks.count(size)
        val keySpec = SecretKeySpec(ByteArray(16) { i -> key.substring(i * 2, i * 2 + 2).toInt(16).toByte() }, "AES")
        // Muqova (bo'laklardan oldin, faqat yangi yuklashda); xato bo'lsa video muqovasiz yuklanaveradi.
        if (done == 0L) {
            makeCover(ctx, uri, keySpec)?.let { cover ->
                runCatching { Api.call("PUT", "/api/up/cover?name=$name", token, cover, "application/octet-stream", 60_000) }
            }
        }
        ctx.contentResolver.openInputStream(uri)?.use { input ->
            skipFully(input, done * Chunks.SIZE)
            while (done < total) {
                _state.value = UpState.Running(done * Chunks.SIZE, size)
                val len = Chunks.length(size, done).toInt()
                val buf = ByteArray(len)
                readFully(input, buf)
                val cipher = Cipher.getInstance("AES/CTR/NoPadding")
                cipher.init(Cipher.ENCRYPT_MODE, keySpec, IvParameterSpec(Chunks.ctrIv(done * Chunks.SIZE)))
                cipher.update(buf, 0, len, buf)
                var sent = false
                var lastErr = ""
                for (attempt in 0 until 4) {
                    val r = runCatching { Api.call("PUT", "/api/up/chunk?name=$name&i=$done", token, buf, "application/octet-stream", 180_000) }
                        .getOrElse { lastErr = it.message ?: "tarmoq xatosi"; null }
                    if (r != null && r.ok) { sent = true; break }
                    if (r != null) {
                        lastErr = r.error
                        if (r.code == 401 || r.code == 400 || r.code == 422) return lastErr
                        val srvDone = r.json?.optLong("done", -1L) ?: -1L
                        if (r.code == 409 && srvDone > done) { sent = true; break }
                    }
                    delay(1500L * (attempt + 1))
                }
                if (!sent) return lastErr.ifEmpty { "Bo'lak yuborilmadi" }
                done++
            }
        } ?: return "Faylni ochib bo'lmadi"

        val body = JSONObject().put("name", name).put("title", title.trim()).put("kind", kind).put("secs", secondsOf(ctx, uri))
        val cr = Api.postJson("/api/up/complete", body, token)
        if (!cr.ok) return cr.error
        prefs.edit().remove("pending").apply()
        return null
    }
}
