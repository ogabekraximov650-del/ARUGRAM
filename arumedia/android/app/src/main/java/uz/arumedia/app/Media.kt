package uz.arumedia.app

import android.graphics.BitmapFactory
import android.net.Uri
import android.util.LruCache
import androidx.annotation.OptIn
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.BaseDataSource
import androidx.media3.datasource.DataSpec
import com.sun.jna.Memory
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap

/** Lentadan kelgan videoning (nom -> hajm, kalit) ma'lumoti: pleyer shu bo'yicha Rust'dan baytlarni so'raydi. */
object MediaRegistry {
    private val items = ConcurrentHashMap<String, Video>()
    fun put(v: Video) { if (v.media.isNotEmpty() && v.key.length == 32 && v.size > 0) items[v.media] = v }
    fun get(name: String): Video? = items[name]
}

/**
 * ExoPlayer uchun manba: `arumedia:///<nom>`. Bo'laklarni yuklash, diskka saqlash, oldindan yuklash va shifrni ochish — HAMMASI Rust'da;
 * bu sinf faqat so'ralgan joydan tayyor baytlarni o'qib ExoPlayer'ga beradi.
 */
@OptIn(UnstableApi::class)
class RustMediaDataSource : BaseDataSource(true) {
    private var uri: Uri? = null
    private var handle = -1L
    private var pos = 0L
    private var end = 0L
    private var opened = false
    private val mem = Memory(256L * 1024)

    override fun open(dataSpec: DataSpec): Long {
        transferInitializing(dataSpec)
        uri = dataSpec.uri
        val v = MediaRegistry.get(dataSpec.uri.lastPathSegment.orEmpty()) ?: throw IOException("video ma'lumoti yo'q")
        handle = Core.mediaOpen(v.media, v.key, v.size)
        if (handle <= 0) throw IOException("video ochilmadi ($handle)")
        pos = dataSpec.position
        if (pos < 0 || pos >= v.size) throw IOException("joy chegaradan tashqarida")
        end = if (dataSpec.length == C.LENGTH_UNSET.toLong()) v.size else minOf(v.size, pos + dataSpec.length)
        opened = true
        transferStarted(dataSpec)
        return end - pos
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        if (length == 0) return 0
        if (pos >= end) return C.RESULT_END_OF_INPUT
        val want = minOf(length.toLong(), end - pos, mem.size()).toInt()
        val n = Core.mediaRead(handle, pos, mem, want)
        if (n < 0) throw IOException("bo'lak o'qilmadi")
        if (n == 0) return C.RESULT_END_OF_INPUT
        mem.read(0, buffer, offset, n)
        pos += n
        bytesTransferred(n)
        return n
    }

    override fun getUri(): Uri? = uri

    override fun close() {
        if (handle > 0) Core.mediaClose(handle)
        handle = -1
        uri = null
        if (opened) {
            opened = false
            transferEnded()
        }
    }
}

/** Muqova: Rust olib, shifrini ochib, diskda keshlab beradi; bu yerda faqat kichraytirib (<= ~720 px) rasmga aylantiriladi va xotirada saqlanadi. */
object ThumbLoader {
    private val mem = LruCache<String, ImageBitmap>(80)

    fun load(v: Video): ImageBitmap? {
        if (v.cover != 1 || v.media.isEmpty() || v.key.length != 32) return null
        mem.get(v.media)?.let { return it }
        val bytes = Core.thumb(v.media, v.key) ?: return null
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        var sample = 1
        while (bounds.outWidth / (sample * 2) >= 720) sample *= 2
        val bmp = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = sample })?.asImageBitmap() ?: return null
        mem.put(v.media, bmp)
        return bmp
    }
}
