package uz.arumediatv.com.data

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.MediaMetadataRetriever
import android.os.Build
import android.util.LruCache
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import uz.arumediatv.com.core.SecureStore
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.URLEncoder
import java.util.concurrent.ConcurrentHashMap

/**
 * Tomosha tarixi uchun TO'XTAGAN JOYDAGI KADR (Flutter `WatchHistory.thumbnail` ga mos).
 *
 * Kadr Rust yadrosining `/thumb?u=<manba>&ms=<vaqt>` yo'lidan olinadi: u faylning faqat kerakli baytlarini
 * (moov + bitta kalit kadr) olib, bitta kadrlik MP4 yasaydi; `MediaMetadataRetriever` undan JPEG chiqaradi.
 * Natija diskda shifrlangan (`SecureStore`) saqlanadi; kalit `<video>_<to'xtagan ms>` — joy o'zgarsa yangi kadr
 * yasaladi, eskisi o'chadi. Navbat bitta-bitta ishlaydi; pleyer ochiq paytda (`playerBusy`) kutadi.
 */
class ThumbStore(context: Context, private val tg: TelegramService, private val cache: VideoCache) {
    private val appCtx: Context = context.applicationContext
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val dir = File(context.filesDir, "aru_thumb").apply { mkdirs() }
    private val queue = Mutex()
    private val inflight = ConcurrentHashMap<String, CompletableDeferred<Bitmap?>>()
    private val failedAt = ConcurrentHashMap<String, Long>()
    private val mem = object : LruCache<String, Bitmap>((Runtime.getRuntime().maxMemory() / 6L).toInt().coerceAtLeast(12 shl 20)) {
        override fun sizeOf(key: String, value: Bitmap): Int = value.byteCount
    }

    private fun videoKey(item: HistoryItem): String =
        item.videoUrl.substringBefore('?').substringAfterLast('/').replace(Regex("[^A-Za-z0-9_.-]"), "_")

    /** Qism shaxsi: server `video_url` ni o'zgartirsa ham kadr yo'qolmasin. Chat videolari (anime yo'q) — fayl nomi bo'yicha. */
    private fun identity(item: HistoryItem): String =
        if (item.animeId == 0L && item.seasonId == 0L && item.episodeNo == 0) videoKey(item) else "${item.animeId}_${item.seasonId}_${item.episodeNo}"

    fun keyOf(item: HistoryItem): String = "${identity(item)}_${item.positionMs}"

    /** Shu qismning diskdagi ENG YANGI kadri fayli (joyi farq qilsa ham — posterdan yaxshi). */
    private fun latestFile(identity: String): File? {
        val prefix = "thumb_${identity}_"
        return dir.listFiles()?.filter { it.name.startsWith(prefix) }?.maxByOrNull { it.lastModified() }
    }

    fun peek(item: HistoryItem): Bitmap? = mem.get(keyOf(item)) ?: mem.get("latest:" + identity(item))

    /** Diskdan tayyor kadr (aniq joy, bo'lmasa shu qismning eng yangisi) — tarmoq va navbatsiz, darhol. */
    suspend fun cached(item: HistoryItem): Bitmap? = withContext(Dispatchers.IO) {
        fromDisk(keyOf(item))?.let { return@withContext it.also { b -> mem.put(keyOf(item), b) } }
        val f = latestFile(identity(item)) ?: return@withContext null
        val b = try { decodeSmall(SecureStore.open(f.readBytes())) } catch (_: Exception) { null }
        b?.also { mem.put("latest:" + identity(item), it) }
    }

    /** Kadr (xotira -> disk -> yasash). `null` — yasab bo'lmadi: chaqiruvchi posterni ko'rsatadi. */
    suspend fun load(item: HistoryItem): Bitmap? {
        if (item.videoUrl.isEmpty() || item.positionMs <= 0) return null
        val key = keyOf(item)
        mem.get(key)?.let { return it }
        // Diskda tayyor kadr bor — navbatni kutmasdan darhol (aylantirganda kadr yo'qolib qolmasin).
        withContext(Dispatchers.IO) { fromDisk(key) }?.let { mem.put(key, it); scheduleUpload(item); return it }
        // Joy biroz o'zgargan bo'lsa (kalit joyni o'z ichiga oladi) ham diskdagi kadr yaroqli: tarmoqdan qayta olinmaydi, xotiradan chiqadi.
        withContext(Dispatchers.IO) { nearOnDisk(item) }?.let { mem.put(key, it); scheduleUpload(item); return it }
        val last = failedAt[key]
        if (last != null && System.currentTimeMillis() - last < RETRY_MS) return null
        val mine = CompletableDeferred<Bitmap?>()
        inflight.putIfAbsent(key, mine)?.let { return it.await() }
        kickBackfill()
        scope.launch {
            val bmp = try {
                // Serverda shu qismning tayyor kadri bor (boshqa qurilmadan yoki oldingi o'rnatishdan) — avval o'sha; yo'q bo'lsa videodan yasaladi.
                fetchRemote(item, key) ?: queue.withLock { build(item, key) }
            } catch (_: Throwable) {
                null
            }
            if (bmp != null) {
                mem.put(key, bmp)
                failedAt.remove(key)
            } else {
                failedAt[key] = System.currentTimeMillis()
            }
            inflight.remove(key)
            mine.complete(bmp)
        }
        return mine.await()
    }

    private fun file(key: String) = File(dir, "thumb_$key.bin")

    /**
     * UZ: shu qismning diskdagi kadri, to'xtagan joyi hozirgisidan [NEAR_MS] dan kam farq qilsa. Ilgari faqat ANIQ bir xil joy topilardi: joy har ko'rishda
     * o'zgargani uchun kadr deyarli har safar internetdan qayta olinardi.
     * EN: the on-disk frame of this episode if its stored position is within [NEAR_MS] of the current one (previously only an exact match counted, so
     * the frame was re-fetched over the network almost every time).
     */
    private fun nearOnDisk(item: HistoryItem): Bitmap? {
        val id = identity(item)
        val prefix = "thumb_${id}_"
        val best = dir.listFiles()?.mapNotNull { f ->
            if (!f.name.startsWith(prefix) || !f.name.endsWith(".bin")) return@mapNotNull null
            val pos = f.name.removePrefix(prefix).removeSuffix(".bin").toLongOrNull() ?: return@mapNotNull null
            val d = Math.abs(pos - item.positionMs)
            if (d <= NEAR_MS) f to d else null
        }?.minByOrNull { it.second }?.first ?: return null
        return try { decodeSmall(SecureStore.open(best.readBytes())) } catch (_: Exception) { null }
    }

    private fun decodeSmall(b: ByteArray): Bitmap? {
        val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(b, 0, b.size, o)
        var sample = 1
        while (o.outWidth / (sample * 2) >= 720) sample *= 2
        return BitmapFactory.decodeByteArray(b, 0, b.size, BitmapFactory.Options().apply { inSampleSize = sample })
    }

    private fun fromDisk(key: String): Bitmap? {
        val f = file(key)
        if (!f.exists()) return null
        // Kadr HECH QACHON o'chirilmaydi (o'qib bo'lmasa ham): yangisi yasalganda shu fayl ustidan yoziladi.
        return try {
            decodeSmall(SecureStore.open(f.readBytes()))
        } catch (_: Exception) {
            null
        }
    }

    private suspend fun build(item: HistoryItem, key: String): Bitmap? {
        fromDisk(key)?.let { return it }
        val f = file(key)
        // Pleyer ochiq — tarmoq faqat videoniki.
        while (uz.arumediatv.com.AppServices.playerBusy.get() > 0) delay(400)
        val src = item.thumbUrl.ifEmpty { item.videoUrl }
        // YANGI TIZIM (vd): kadr Telegram hisobisiz, Cloudflare keshidan (fayl telefonda to'liq bo'lmasa).
        val vname = Names.fileNameOf(src)
        val vdInfo = if (vname.isNotEmpty() && !cache.isComplete(src)) withContext(Dispatchers.IO) {
            uz.arumediatv.com.vd.VdApi.lookup(appCtx, vname, uz.arumediatv.com.AppServices.auth.sessionToken)
        } else null
        val bytes = if (vdInfo != null) {
            withContext(Dispatchers.IO) {
                withTimeoutOrNull(90_000) {
                    val ds = uz.arumediatv.com.vd.VdFrameSource(vdInfo)
                    try { frameJpeg(1280, 90, item.positionMs) { r -> r.setDataSource(ds) } } finally { runCatching { ds.close() } }
                }
            }
        } else {
            val source = if (cache.isComplete(src)) src else tg.playUrl(src)
            if (source != null) grab(source, item.positionMs) else null
        }
        if (bytes == null) return null
        store(item, key, bytes)
        // Yangi kadr shifrlanib kanalga yuklanadi (worker shifrlaydi) va qism qatoriga ulanadi.
        scheduleUpload(item, bytes, item.positionMs, Names.fileNameOf(src))
        return decodeSmall(bytes)
    }

    /** Kadrni diskka (shifrlab) yozadi va shu qismning eski kadrlarini o'chiradi. */
    private fun store(item: HistoryItem, key: String, bytes: ByteArray) {
        val f = file(key)
        try {
            f.writeBytes(SecureStore.seal(bytes))
        } catch (_: Exception) {
        }
        // Shu videoning eski kadrlari endi kerak emas.
        val prefix = "thumb_${identity(item)}_"
        dir.listFiles()?.forEach { if (it.name.startsWith(prefix) && it.name != f.name) it.delete() }
        mem.remove("latest:" + identity(item))
    }

    /**
     * UZ: serverdagi tayyor kadr (`thumbFile`) — to'xtagan joyga [NEAR_MS] dan yaqin bo'lsa yuklab olinadi (shifrni ilova ochadi), diskka yoziladi.
     * Uzoq bo'lsa (joy ancha o'zgargan) yoki fayl yo'q bo'lsa `null` — videodan yangisi yasaladi va eskisini almashtiradi.
     * EN: the server's ready frame, used when it is within [NEAR_MS] of the current position; otherwise null (a new one is built and replaces it).
     */
    private suspend fun fetchRemote(item: HistoryItem, key: String): Bitmap? {
        if (item.thumbFile.isEmpty() || Math.abs(item.thumbMs - item.positionMs) > NEAR_MS) return null
        val bytes = withContext(Dispatchers.IO) { withTimeoutOrNull(30_000) { uz.arumediatv.com.vd.VdImages.fetch(item.thumbFile) } } ?: return null
        val bmp = withContext(Dispatchers.IO) { decodeSmall(bytes) } ?: return null
        withContext(Dispatchers.IO) { store(item, key, bytes) }
        return bmp
    }

    private val upMutex = Mutex()
    private val upBusy = ConcurrentHashMap.newKeySet<String>()
    private val upFailAt = ConcurrentHashMap<String, Long>()

    /**
     * UZ: kadrni serverga yuklaydi, agar serverda shu qismning YAQIN kadri hali yo'q bo'lsa (`thumbFile` bo'sh yoki joy ancha uzoq). Bir marta, ketma-ket,
     * pleyer ochiq bo'lmaganda. [bytes] berilmasa diskdagi kadr olinadi. Chat videolari (anime yo'q) yuklanmaydi.
     * EN: uploads the frame (encrypted by the worker) when the server has no nearby frame for this episode; sequential, not while the player is open.
     */
    private fun scheduleUpload(item: HistoryItem, bytes: ByteArray? = null, ms: Long = item.positionMs, srcName: String = "") {
        if (item.animeId <= 0L || item.epizodId <= 0L || item.positionMs <= 0) return
        if (item.thumbFile.isNotEmpty() && Math.abs(item.thumbMs - item.positionMs) <= NEAR_MS) return
        val id = identity(item)
        if (upFailAt[id]?.let { System.currentTimeMillis() - it < UP_RETRY_MS } == true) return
        // Navbatda (yuborilmagan) kadr bor — qayta yuklanmaydi.
        if (uz.arumediatv.com.AppServices.sync.pendingThumbs().contains("${item.animeId}:${item.seasonId}:${item.epizodId}")) return
        if (!upBusy.add(id)) return
        scope.launch {
            var ok = false
            try {
                upMutex.withLock {
                    while (uz.arumediatv.com.AppServices.playerBusy.get() > 0) delay(1000)
                    val token = uz.arumediatv.com.AppServices.auth.sessionToken ?: return@withLock
                    val uid = uz.arumediatv.com.AppServices.auth.user.value?.id ?: return@withLock
                    val jpg = bytes ?: diskJpeg(item) ?: return@withLock
                    val name = "frame_${uid}_${item.epizodId}_${System.currentTimeMillis()}.jpg"
                    val tmp = File(appCtx.cacheDir, name)
                    try {
                        tmp.writeBytes(jpg)
                        val up = uz.arumediatv.com.vd.VdUpload.upload(tmp.absolutePath, name, token) { _, _ -> }
                        if (up.error != null) return@withLock
                    } finally {
                        runCatching { tmp.delete() }
                    }
                    val src = srcName.ifEmpty { Names.fileNameOf(item.thumbUrl.ifEmpty { item.videoUrl }) }
                    uz.arumediatv.com.AppServices.sync.putThumb(item.animeId, item.seasonId, item.epizodId, name, ms, src)
                    uz.arumediatv.com.AppServices.library.applyThumb(item.animeId, item.seasonId, item.epizodId, name, ms)
                    ok = true
                    delay(1500) // ketma-ket yuklashlar orasida tanaffus: ro'yxat kadrlari uchun tarmoq bo'sh qolsin
                }
            } catch (_: Throwable) {
            }
            // Muvaffaqiyatsiz bo'lsa 5 daqiqadan keyin qayta uriniladi.
            upBusy.remove(id)
            if (!ok) upFailAt[id] = System.currentTimeMillis() else upFailAt.remove(id)
        }
    }

    private val backfilling = java.util.concurrent.atomic.AtomicBoolean(false)

    /**
     * UZ: ORQA FON — kadr yasalayotgan paytda diskdagi tayyor kadrlar (tarixdagi hamma qism) ketma-ket serverga yuklanadi va bazaga yoziladi
     * (`scheduleUpload`: bitta-bitta, orasida tanaffus). Serverda yaqin kadri bor qismlar o'tkazib yuboriladi.
     * EN: background — while a frame is being built, ready on-disk frames of the whole history are uploaded one by one and recorded in the DB.
     */
    private fun kickBackfill() {
        if (!backfilling.compareAndSet(false, true)) return
        scope.launch {
            try {
                for (h in uz.arumediatv.com.AppServices.library.state.value.history) {
                    if (h.animeId <= 0L || h.epizodId <= 0L || h.positionMs <= 0) continue
                    if (h.thumbFile.isNotEmpty() && Math.abs(h.thumbMs - h.positionMs) <= NEAR_MS) continue
                    if (diskJpeg(h) != null) scheduleUpload(h)
                }
            } catch (_: Throwable) {
            } finally {
                backfilling.set(false)
            }
        }
    }

    /** Diskdagi (aniq yoki yaqin) kadrning ochiq JPEG baytlari. */
    private fun diskJpeg(item: HistoryItem): ByteArray? {
        val exact = file(keyOf(item))
        val f = if (exact.exists()) exact else {
            val prefix = "thumb_${identity(item)}_"
            dir.listFiles()?.mapNotNull { x ->
                if (!x.name.startsWith(prefix) || !x.name.endsWith(".bin")) return@mapNotNull null
                val pos = x.name.removePrefix(prefix).removeSuffix(".bin").toLongOrNull() ?: return@mapNotNull null
                val d = Math.abs(pos - item.positionMs)
                if (d <= NEAR_MS) x to d else null
            }?.minByOrNull { it.second }?.first
        } ?: return null
        return try { SecureStore.open(f.readBytes()) } catch (_: Exception) { null }
    }

    private suspend fun grab(source: String, ms: Long): ByteArray? = withContext(Dispatchers.IO) {
        val port = cache.ensureStarted()
        if (port <= 0) return@withContext null
        val url = "http://127.0.0.1:$port/thumb?u=${URLEncoder.encode(source, "UTF-8")}&ms=$ms"
        withTimeoutOrNull(60_000) { frameJpeg(1280, 90) { r -> r.setDataSource(url, HashMap<String, String>()) } }
    }

    private fun frameJpeg(maxWidth: Int, quality: Int, atMs: Long = -1, setSource: (MediaMetadataRetriever) -> Unit): ByteArray? {
        val r = MediaMetadataRetriever()
        try {
            setSource(r)
            val durationMs = r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L
            fun at(us: Long, opt: Int): Bitmap? = try { r.getFrameAtTime(us, opt) } catch (_: Throwable) { null }
            // Bo'lakda bitta kadr bor: avval oxirgi, keyin boshi, keyin tizim tanlagan, keyin 0-raqamli.
            // Butun video (vd): to'xtagan joydagi kadr; bir kadrlik MP4 (eski yo'l): oxirgi kadr.
            var bmp: Bitmap? = if (atMs >= 0) at(atMs * 1000, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
                else if (durationMs > 1) at((durationMs - 1) * 1000, MediaMetadataRetriever.OPTION_CLOSEST) else null
            if (bmp == null) bmp = at(0, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
            if (bmp == null) bmp = at(0, MediaMetadataRetriever.OPTION_CLOSEST)
            if (bmp == null) bmp = try { r.getFrameAtTime() } catch (_: Throwable) { null }
            if (bmp == null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) bmp = try { r.getFrameAtIndex(0) } catch (_: Throwable) { null }
            var frame = bmp ?: return null
            if (frame.width > maxWidth) {
                val h = (frame.height.toLong() * maxWidth / frame.width).toInt().coerceAtLeast(1)
                val scaled = Bitmap.createScaledBitmap(frame, maxWidth, h, true)
                if (scaled !== frame) {
                    frame.recycle()
                    frame = scaled
                }
            }
            val out = ByteArrayOutputStream()
            frame.compress(Bitmap.CompressFormat.JPEG, quality, out)
            frame.recycle()
            return out.toByteArray()
        } catch (_: Throwable) {
            return null
        } finally {
            try { r.release() } catch (_: Throwable) {}
        }
    }

    /** Tarixdan o'chirilgan yoki hisobdan chiqilganda. */
    fun clear() {
        dir.listFiles()?.forEach { it.delete() }
        mem.evictAll()
    }

    fun diskBytes(): Long = dir.listFiles()?.sumOf { it.length() } ?: 0L

    private companion object {
        const val RETRY_MS = 20_000L
        const val UP_RETRY_MS = 5 * 60_000L
        /** Diskdagi kadr shu masofagacha (2 daqiqa) yaqin joyda bo'lsa qayta yasalmaydi. */
        const val NEAR_MS = 120_000L
    }
}
