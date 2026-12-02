package uz.arumedia.app

import android.content.Context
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
import java.io.File
import java.io.IOException
import java.io.RandomAccessFile
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.ConcurrentHashMap
import javax.crypto.Cipher
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec

/** Lentadan kelgan videoning (nom -> hajm, kalit) ma'lumoti: pleyer shu bo'yicha bo'laklarni topadi va shifrini ochadi. */
object MediaRegistry {
    private val items = ConcurrentHashMap<String, Video>()
    fun put(v: Video) { if (v.media.isNotEmpty() && v.key.length == 32 && v.size > 0) items[v.media] = v }
    fun get(name: String): Video? = items[name]
}

fun aesCtr(keyHex: String, offsetBytes: Long): Cipher {
    val key = SecretKeySpec(ByteArray(16) { i -> keyHex.substring(i * 2, i * 2 + 2).toInt(16).toByte() }, "AES")
    val c = Cipher.getInstance("AES/CTR/NoPadding")
    // Hisoblagich blok chegarasidan boshlanadi; blok ichidagi siljish shifr oqimidan o'tkazib yuboriladi.
    c.init(Cipher.DECRYPT_MODE, key, IvParameterSpec(Chunks.ctrIv(offsetBytes - offsetBytes % 16)))
    val skip = (offsetBytes % 16).toInt()
    if (skip > 0) c.update(ByteArray(skip))
    return c
}

/** Shifrlangan bo'laklarning telefondagi keshi (`cacheDir/chunks`): har bo'lak serverdan BIR marta olinadi; jami 2 GiB dan oshsa eskilari o'chadi. */
object ChunkStore {
    private const val LIMIT = 2L * 1024 * 1024 * 1024
    private lateinit var dir: File
    private val locks = ConcurrentHashMap<String, Any>()

    fun init(ctx: Context) {
        dir = File(ctx.applicationContext.cacheDir, "chunks").apply { mkdirs() }
    }

    private fun file(name: String, i: Long) = File(dir, "${name}_$i.bin")

    /** Bo'lak diskda bo'lmasa yuklaydi (bloklaydi). */
    fun ensure(name: String, i: Long): File {
        val v = MediaRegistry.get(name) ?: throw IOException("video ma'lumoti yo'q")
        val want = Chunks.length(v.size, i)
        val f = file(name, i)
        if (f.isFile && f.length() == want) return f
        synchronized(locks.getOrPut("${name}_$i") { Any() }) {
            if (f.isFile && f.length() == want) return f
            val tmp = File(dir, "${name}_$i.part")
            val token = Auth.token ?: throw IOException("kirish kerak")
            val c = URL("${Api.BASE}/api/chunk?name=$name&i=$i").openConnection() as HttpURLConnection
            try {
                c.connectTimeout = 15_000
                c.readTimeout = 120_000
                c.setRequestProperty("Authorization", "Bearer $token")
                if (c.responseCode != 200) throw IOException("server javobi ${c.responseCode}")
                c.inputStream.use { input -> tmp.outputStream().use { out -> input.copyTo(out, 64 * 1024) } }
            } finally {
                c.disconnect()
            }
            if (tmp.length() != want || !tmp.renameTo(f)) {
                tmp.delete()
                throw IOException("bo'lak hajmi mos emas")
            }
            trim()
            return f
        }
    }

    /** Keyingi bo'lakni fonda oldindan yuklaydi (xato bo'lsa jim). */
    fun prefetch(name: String, i: Long) {
        val v = MediaRegistry.get(name) ?: return
        if (i >= Chunks.count(v.size) || file(name, i).isFile) return
        Thread { runCatching { ensure(name, i) } }.start()
    }

    private fun trim() {
        val files = dir.listFiles { f -> f.name.endsWith(".bin") } ?: return
        var total = files.sumOf { it.length() }
        for (f in files.sortedBy { it.lastModified() }) {
            if (total <= LIMIT) break
            total -= f.length()
            f.delete()
        }
    }
}

/**
 * ExoPlayer uchun manba: `arumedia:///<nom>` -> shifrlangan 18 MiB bo'laklar diskdan (kerak bo'lsa serverdan) o'qiladi va AES-128-CTR bilan
 * ochiladi. Istalgan joydan ko'chish (seek) mumkin: hisoblagich o'sha joyga qo'yiladi.
 */
@OptIn(UnstableApi::class)
class ChunkCtrDataSource : BaseDataSource(true) {
    private var uri: Uri? = null
    private var name = ""
    private var key = ""
    private var pos = 0L
    private var end = 0L
    private var size = 0L
    private var cipher: Cipher? = null
    private var raf: RandomAccessFile? = null
    private var rafChunk = -1L
    private var opened = false

    override fun open(dataSpec: DataSpec): Long {
        transferInitializing(dataSpec)
        uri = dataSpec.uri
        name = dataSpec.uri.lastPathSegment.orEmpty()
        val v = MediaRegistry.get(name) ?: throw IOException("video ma'lumoti yo'q")
        key = v.key
        size = v.size
        pos = dataSpec.position
        if (pos < 0 || pos >= size) throw IOException("joy chegaradan tashqarida")
        end = if (dataSpec.length == C.LENGTH_UNSET.toLong()) size else minOf(size, pos + dataSpec.length)
        cipher = aesCtr(key, pos)
        opened = true
        transferStarted(dataSpec)
        return end - pos
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        if (length == 0) return 0
        if (pos >= end) return C.RESULT_END_OF_INPUT
        val ci = pos / Chunks.SIZE
        if (ci != rafChunk) {
            raf?.close()
            raf = RandomAccessFile(ChunkStore.ensure(name, ci), "r")
            rafChunk = ci
        }
        val inChunk = pos - ci * Chunks.SIZE
        val chunkLen = Chunks.length(size, ci)
        if (inChunk * 10 > chunkLen * 4) ChunkStore.prefetch(name, ci + 1)
        val can = minOf(length.toLong(), end - pos, chunkLen - inChunk).toInt()
        val r = raf ?: throw IOException("bo'lak ochilmadi")
        r.seek(inChunk)
        val n = r.read(buffer, offset, can)
        if (n < 0) throw IOException("bo'lak kutilganidan qisqa")
        val plain = cipher?.update(buffer, offset, n) ?: throw IOException("shifr tayyor emas")
        System.arraycopy(plain, 0, buffer, offset, n)
        pos += n
        bytesTransferred(n)
        return n
    }

    override fun getUri(): Uri? = uri

    override fun close() {
        raf?.close()
        raf = null
        rafChunk = -1
        cipher = null
        uri = null
        if (opened) {
            opened = false
            transferEnded()
        }
    }
}

/** Muqova: serverdan shifrlangan JPEG olinadi, ochiladi, xotirada va diskda (shifrlangan holda) saqlanadi. */
object ThumbLoader {
    private val mem = LruCache<String, ImageBitmap>(80)
    private lateinit var dir: File

    fun init(ctx: Context) {
        dir = File(ctx.applicationContext.cacheDir, "thumbs").apply { mkdirs() }
    }

    fun load(v: Video): ImageBitmap? {
        if (v.cover != 1 || v.media.isEmpty() || v.key.length != 32) return null
        mem.get(v.media)?.let { return it }
        return runCatching {
            val f = File(dir, "${v.media}.bin")
            if (!f.isFile) {
                val token = Auth.token ?: return null
                val c = URL("${Api.BASE}/api/thumb?name=${v.media}").openConnection() as HttpURLConnection
                try {
                    c.connectTimeout = 15_000
                    c.readTimeout = 30_000
                    c.setRequestProperty("Authorization", "Bearer $token")
                    if (c.responseCode != 200) return null
                    val bytes = c.inputStream.use { it.readBytes() }
                    if (bytes.isEmpty() || bytes.size > Chunks.COVER_MAX) return null
                    f.writeBytes(bytes)
                } finally {
                    c.disconnect()
                }
            }
            val enc = f.readBytes()
            val plain = aesCtr(v.key, Chunks.COVER_OFFSET).update(enc)
            val bmp = BitmapFactory.decodeByteArray(plain, 0, plain.size)?.asImageBitmap()
            if (bmp != null) mem.put(v.media, bmp) else f.delete()
            bmp
        }.getOrNull()
    }
}
