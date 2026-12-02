package uz.arumedia.app

import android.content.Context
import android.graphics.Bitmap
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.provider.OpenableColumns
import java.io.ByteArrayOutputStream
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

sealed interface UpState {
    data object Idle : UpState
    data class Running(val done: Long, val total: Long) : UpState
    data class Done(val title: String) : UpState
    data class Failed(val message: String) : UpState
}

/**
 * Video yuklash: bo'laklash, shifrlash, yuborish va uzilganda davom etish HAMMASI Rust'da (alohida oqimda, ekrandan mustaqil).
 * Kotlin faqat Android'ga xos ikki ishni qiladi — fayl deskriptorini beradi va videodan muqova kadrini oladi — va holatni so'rab turadi.
 */
object UploadManager {
    private val _state = MutableStateFlow<UpState>(UpState.Idle)
    val state: StateFlow<UpState> = _state
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    fun reset() {
        if (_state.value !is UpState.Running) {
            Core.uploadReset()
            _state.value = UpState.Idle
        }
    }

    fun start(ctx: Context, uri: Uri, title: String, kind: Int) {
        if (_state.value is UpState.Running) return
        val app = ctx.applicationContext
        _state.value = UpState.Running(0, 1)
        scope.launch {
            val err = runCatching { begin(app, uri, title, kind) }.getOrElse { it.message ?: "Yuklashda xato" }
            if (err != null) {
                _state.value = UpState.Failed(err)
                return@launch
            }
            while (true) {
                when (val s = Core.uploadState()) {
                    is UpState.Running -> _state.value = s
                    UpState.Idle -> { _state.value = UpState.Idle; return@launch }
                    else -> { _state.value = s; return@launch }
                }
                delay(300)
            }
        }
    }

    private fun sizeOf(ctx: Context, uri: Uri): Long =
        ctx.contentResolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { if (it.moveToFirst()) it.getLong(0) else 0L } ?: 0L

    /** Videoning birinchi kadridan <= 256 KB JPEG (eng uzun tomoni 640 px) va davomiyligi (soniya). Shifrlashni Rust qiladi. */
    private fun coverAndSecs(ctx: Context, uri: Uri): Pair<ByteArray?, Int> {
        val r = MediaMetadataRetriever()
        return try {
            r.setDataSource(ctx, uri)
            val secs = ((r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L) / 1000).toInt().coerceIn(0, 86_400)
            val frame = r.getFrameAtTime(1_000_000, MediaMetadataRetriever.OPTION_CLOSEST_SYNC) ?: r.getFrameAtTime(0)
            if (frame == null) return Pair(null, secs)
            val k = 640f / maxOf(frame.width, frame.height)
            val bmp = if (k < 1f) Bitmap.createScaledBitmap(frame, (frame.width * k).toInt().coerceAtLeast(1), (frame.height * k).toInt().coerceAtLeast(1), true) else frame
            var q = 82
            var jpg: ByteArray
            do {
                val o = ByteArrayOutputStream()
                bmp.compress(Bitmap.CompressFormat.JPEG, q, o)
                jpg = o.toByteArray()
                q -= 12
            } while (jpg.size > 256 * 1024 && q > 10)
            Pair(jpg.takeIf { it.size <= 256 * 1024 }, secs)
        } catch (_: Exception) {
            Pair(null, 0)
        } finally {
            r.release()
        }
    }

    /** `null` — Rust'da yuklash boshlandi (yoki allaqachon ishlayapti), aks holda xato matni. */
    private fun begin(ctx: Context, uri: Uri, title: String, kind: Int): String? {
        val size = sizeOf(ctx, uri)
        if (size <= 0) return "Fayl hajmi aniqlanmadi"
        val fd = ctx.contentResolver.openFileDescriptor(uri, "r")?.detachFd() ?: return "Faylni ochib bo'lmadi"
        val (cover, secs) = coverAndSecs(ctx, uri)
        return when (Core.uploadStart(fd, uri.toString(), size, title.trim(), kind, secs, cover)) {
            0, 1 -> null
            2 -> "Fayl noto'g'ri yoki 2 GB dan katta"
            else -> "Yuklash boshlanmadi"
        }
    }
}
