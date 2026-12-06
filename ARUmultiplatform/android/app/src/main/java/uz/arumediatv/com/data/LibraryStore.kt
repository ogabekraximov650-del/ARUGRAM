package uz.arumediatv.com.data

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import android.content.Context
import okhttp3.OkHttpClient
import java.io.File
import org.json.JSONObject
import uz.arumediatv.com.BuildConfig

/** Tomosha tarixi qatori (`GET /api/history`). */
data class HistoryItem(
    val animeId: Long,
    val seasonId: Long,
    val episodeNo: Int,
    val sectionNo: Int,
    val title: String,
    val photoUrl: String,
    val positionMs: Long,
    val durationMs: Long,
    val views: Int,
    val watchedMs: Long = 0,
    val quality: String = "",
    val epizodId: Long = 0,
    /** Oxirgi ko'rilgan vaqt, millisekund (epoch). */
    val updatedAt: Long,
    /** Qismning ijro manzili va eng baland sifatli fayli (to'xtagan joydagi kadr uchun). */
    val videoUrl: String = "",
    val thumbUrl: String = "",
    /** Serverdagi tayyor (shifrlangan) kadr fayli (`frame_<id>_<vaqt>.jpg`) va u olingan millisekund. Bo'sh — hali yuklanmagan. */
    val thumbFile: String = "",
    val thumbMs: Long = 0,
) {
    val key: String get() = "$animeId:$seasonId:$episodeNo"

    /** 0..1 */
    val progress: Float get() = if (durationMs <= 0) 0f else (positionMs.toFloat() / durationMs).coerceIn(0f, 1f)
}

data class LibraryState(
    val favorites: List<Season> = emptyList(),
    val history: List<HistoryItem> = emptyList(),
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
)

/**
 * Kutubxona: Sevimlilar (`GET /api/favorites`) va Tarix (`GET /api/history`). Faqat o'qish — yozuv (tarix, sevimli qo'shish)
 * pleyer va anime sahifasi bilan keladi va u `POST /api/sync` orqali bo'ladi (Turso yozuv qoidasi).
 * Ketma-ket ochishlarda serverga qayta bormaydi: 60 soniya "yangi" hisoblanadi.
 */
class LibraryStore(
    context: Context,
    private val auth: AuthService,
    private val client: OkHttpClient = Http.client,
    private val base: String = BuildConfig.API_BASE,
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val lock = Mutex()
    private val file = File(File(context.filesDir, "cache").apply { mkdirs() }, "library.json")
    private val restoreLock = Any()
    private var restored = false
    private val _state = MutableStateFlow(LibraryState())
    val state: StateFlow<LibraryState> = _state.asStateFlow()

    @Volatile
    private var loadedAt = 0L

    /**
     * Diskdagi nusxa (doimiy xotira): ilova qayta ochilganda Tarix/Sevimlilar serverni kutmasdan darhol chiqadi,
     * keyin server bilan yangilanadi. Boshqa hisob nusxasi o'qilmaydi.
     */
    fun restoreFromDisk() {
        synchronized(restoreLock) {
            if (restored) return
            val uid = auth.user.value?.id ?: return // hisob hali tiklanmagan — keyingi chaqiruvda
            restored = true
            try {
                if (!file.exists()) return
                val j = JSONObject(file.readText())
                if (j.optLong("uid") != uid) return
                val fav = parseFavorites(j.optJSONObject("fav"))
                val hist = parseHistory(j.optJSONObject("hist"))
                _state.update { s ->
                    if (s.loaded) s else s.copy(
                        favorites = if (s.favorites.isEmpty()) fav else s.favorites,
                        history = if (s.history.isEmpty()) hist else s.history,
                    )
                }
            } catch (_: Exception) {
            }
        }
    }

    private fun saveDisk(fav: JSONObject?, hist: JSONObject?) {
        try {
            val uid = auth.user.value?.id ?: return
            val tmp = File(file.parentFile, "library.json.tmp")
            tmp.writeText(JSONObject().put("uid", uid).put("fav", fav ?: JSONObject()).put("hist", hist ?: JSONObject()).toString())
            if (!tmp.renameTo(file)) { file.delete(); tmp.renameTo(file) }
        } catch (_: Exception) {
        }
    }

    fun load(force: Boolean = false) {
        if (auth.sessionToken == null) return
        scope.launch { restoreFromDisk() }
        if (!force && System.currentTimeMillis() - loadedAt < FRESH_MS) return
        scope.launch {
            if (!lock.tryLock()) return@launch
            try {
                val token = auth.sessionToken ?: return@launch
                restoreFromDisk()
                _state.update { it.copy(loading = true) }
                val (fav, hist) = coroutineScope {
                    val f = async { client.callJson("$base/api/favorites", bearer = token) }
                    val h = async { client.callJson("$base/api/history", bearer = token) }
                    f.await() to h.await()
                }
                val failed = !fav.ok || !hist.ok
                _state.update { s ->
                    s.copy(
                        // Yuborilmagan (paketdagi) o'zgarishlar server ro'yxatiga qo'shib ko'rsatiladi — 5 daqiqalik kutish ekranda sezilmasin.
                        favorites = if (fav.ok) overlayFavorites(parseFavorites(fav.json), s.favorites) else s.favorites,
                        history = if (hist.ok) overlayHistory(parseHistory(hist.json), s.history) else s.history,
                        loading = false,
                        loaded = true,
                        error = if (failed) (fav.error ?: hist.error ?: "Server bilan bog'lanib bo'lmadi") else null,
                    )
                }
                if (!failed) {
                    loadedAt = System.currentTimeMillis()
                    saveDisk(fav.json, hist.json)
                }
            } finally {
                lock.unlock()
            }
        }
    }

    /** Server ro'yxatiga hali yuborilmagan sevimli o'zgarishlarini qo'llaydi (o'chirilgan — yo'qoladi, qo'shilgan — mahalliy holatdan olinadi). */
    private fun overlayFavorites(server: List<Season>, local: List<Season>): List<Season> {
        val pend = uz.arumediatv.com.AppServices.sync.pendingFavorites()
        if (pend.isEmpty()) return server
        val out = server.filterNot { pend["${it.animeId}:${it.seasonId}"] == false }.toMutableList()
        for ((k, on) in pend) {
            if (!on) continue
            if (out.any { it.key == k }) continue
            local.firstOrNull { it.key == k }?.let { out.add(0, it) }
        }
        return out
    }

    /** Server ro'yxatiga hali yuborilmagan tarix o'zgarishlarini qo'llaydi: yashirilganlar olinadi, yangi ko'rilganlar mahalliy (yangiroq) holati bilan ko'rsatiladi. */
    private fun overlayHistory(server: List<HistoryItem>, local: List<HistoryItem>): List<HistoryItem> =
        mergeHistory(server, local, uz.arumediatv.com.AppServices.sync.pendingHistory(), System.currentTimeMillis())

    /** Pleyerda qism ko'rildi: tarix ro'yxati serverga yuborilishini kutmasdan darhol yangilanadi (yuborish keyin, bitta paket bilan). */
    fun applyHistory(item: HistoryItem) {
        _state.update { s ->
            val rest = s.history.filterNot { it.animeId == item.animeId && it.seasonId == item.seasonId && it.epizodId == item.epizodId }
            val prev = s.history.firstOrNull { it.animeId == item.animeId && it.seasonId == item.seasonId && it.epizodId == item.epizodId }
            s.copy(history = listOf(item.copy(views = maxOf(item.views, prev?.views ?: 0), thumbUrl = item.thumbUrl.ifBlank { prev?.thumbUrl ?: "" }, thumbFile = item.thumbFile.ifBlank { prev?.thumbFile ?: "" }, thumbMs = if (item.thumbFile.isBlank()) prev?.thumbMs ?: 0 else item.thumbMs)) + rest)
        }
        saveSoon()
    }

    /** Kadr serverga yuklandi: ro'yxatdagi qatorga fayl nomi yoziladi (qayta yuklanmasin; boshqa qurilma ham ko'rsin). */
    fun applyThumb(animeId: Long, seasonId: Long, epizodId: Long, file: String, ms: Long) {
        _state.update { s ->
            s.copy(history = s.history.map { if (it.animeId == animeId && it.seasonId == seasonId && it.epizodId == epizodId) it.copy(thumbFile = file, thumbMs = ms) else it })
        }
        saveSoon()
    }

    private var saveJob: Job? = null

    /** Tarix pleyerda tez-tez yangilanadi: butun fayl har safar emas, 4 soniya jim turgach (yoki [flushNow] da) yoziladi. */
    private fun saveSoon() {
        saveJob?.cancel()
        saveJob = scope.launch { delay(4_000); saveCurrent() }
    }

    /** Kutilayotgan yozuvni darhol diskka yozadi (ilova fonga ketganda). */
    fun flushNow() {
        if (saveJob?.isActive == true) {
            saveJob?.cancel()
            scope.launch { saveCurrent() }
        }
    }

    /** Pleyerda yurakcha bosildi: ro'yxat server javobini kutmasdan o'zgaradi (60 soniyalik "yangi" belgisi ham tushadi). */
    fun applyFavorite(season: Season, on: Boolean) {
        _state.update { s ->
            val rest = s.favorites.filterNot { it.animeId == season.animeId && it.seasonId == season.seasonId }
            s.copy(favorites = if (on) listOf(season) + rest else rest)
        }
        loadedAt = 0
        scope.launch { saveCurrent() }
    }

    /** Tarixdan o'chirish: ro'yxatdan darhol olinadi, serverga SyncQueue orqali boradi. */
    fun removeHistory(h: HistoryItem) {
        _state.update { s -> s.copy(history = s.history.filterNot { it.animeId == h.animeId && it.seasonId == h.seasonId && it.epizodId == h.epizodId }) }
        uz.arumediatv.com.AppServices.sync.hideHistory(h.animeId, h.seasonId, h.epizodId)
        scope.launch { saveCurrent() }
    }

    /** Joriy holatni (tahrirlardan keyin) diskka yozadi. */
    private fun saveCurrent() {
        val s = _state.value
        saveDisk(favoritesJson(s.favorites), historyJson(s.history))
    }

    /** Hisobdan chiqilganda. */
    fun clear() {
        loadedAt = 0
        synchronized(restoreLock) { restored = false }
        try { file.delete() } catch (_: Exception) {}
        _state.value = LibraryState()
    }

    companion object {
        private const val FRESH_MS = 60_000L

        /**
         * Server tarixi + telefondagi nusxa: telefondagisi serverniki(dan) YANGI bo'lsa (hali paket bilan yuborilmagan: pleyerda ko'rilgan joy, vaqt, kadr) ustidan
         * yozilmaydi; serverda yo'q lekin 15 daqiqadan yangi yozuv saqlanadi; yuborilmagan o'chirishlar qo'llanadi.
         * Ilgari server javobi (eski) pleyerdan chiqishdan oldin kelsa, yuborish navbatida hali yozuv yo'q bo'lgani uchun yangi joy o'chib ketardi.
         */
        fun mergeHistory(server: List<HistoryItem>, local: List<HistoryItem>, pend: List<SyncQueue.PendingHistory>, now: Long): List<HistoryItem> {
            val same: (HistoryItem, HistoryItem) -> Boolean = { a, b -> a.animeId == b.animeId && a.seasonId == b.seasonId && a.epizodId == b.epizodId }
            val out = server.toMutableList()
            val fresh = now - 15 * 60_000L
            for (l in local) {
                val i = out.indexOfFirst { same(it, l) }
                if (i >= 0) {
                    // Kadr serverga ulanishi kechikkan bo'lishi mumkin: mahalliy nom yo'qolmasin (aks holda kadr qayta yuklanardi).
                    if (l.updatedAt <= out[i].updatedAt && out[i].thumbFile.isBlank() && l.thumbFile.isNotBlank()) out[i] = out[i].copy(thumbFile = l.thumbFile, thumbMs = l.thumbMs)
                    if (l.updatedAt > out[i].updatedAt) out[i] = l.copy(views = maxOf(l.views, out[i].views), thumbUrl = l.thumbUrl.ifBlank { out[i].thumbUrl }, thumbFile = l.thumbFile.ifBlank { out[i].thumbFile }, thumbMs = if (l.thumbFile.isBlank()) out[i].thumbMs else l.thumbMs)
                } else if (l.updatedAt > fresh) {
                    out.add(l)
                }
            }
            for (p in pend) {
                if (p.deleted) { out.removeAll { it.animeId == p.animeId && it.seasonId == p.seasonId && it.epizodId == p.epizodId }; continue }
                val mine = local.firstOrNull { it.animeId == p.animeId && it.seasonId == p.seasonId && it.epizodId == p.epizodId } ?: continue
                val i = out.indexOfFirst { same(it, mine) }
                if (i >= 0) out.removeAt(i)
                out.add(0, mine)
            }
            return out.sortedByDescending { it.updatedAt }
        }

        private fun favoritesJson(l: List<Season>): JSONObject {
            val arr = org.json.JSONArray()
            l.forEach { x ->
                arr.put(
                    JSONObject().put("anime_id", x.animeId).put("season_id", x.seasonId).put("nomi", x.name).put("bolim_id", x.sectionNo)
                        .put("epizod_count", x.episodes).put("photo_url", x.photoUrl).put("rating_count", x.ratingCount)
                        .put("rating_sum", Math.round(x.ratingAvg * x.ratingCount)).put("views_total", x.views).put("yosh", x.age)
                        .put("janri", x.genres.joinToString(",")).put("yili", x.year).put("holati", x.status).put("turi", x.kind)
                        .also { o -> x.free?.let { o.put("free", it) } },
                )
            }
            return JSONObject().put("items", arr)
        }

        private fun historyJson(l: List<HistoryItem>): JSONObject {
            val arr = org.json.JSONArray()
            l.forEach { h ->
                arr.put(
                    JSONObject().put("anime_id", h.animeId).put("season_id", h.seasonId).put("epizod_number", h.episodeNo).put("bolim_id", h.sectionNo)
                        .put("season_name", h.title).put("season_photo", h.photoUrl).put("position_ms", h.positionMs).put("duration_ms", h.durationMs)
                        .put("view_count", h.views).put("watched_ms", h.watchedMs).put("last_quality", h.quality).put("epizod_id", h.epizodId)
                        .put("updated_at", h.updatedAt).put("video_url", h.videoUrl).put("thumb_url", h.thumbUrl).put("thumb_file", h.thumbFile).put("thumb_ms", h.thumbMs),
                )
            }
            return JSONObject().put("items", arr)
        }

        fun parseFavorites(j: JSONObject?): List<Season> {
            if (j == null) return emptyList()
            return try {
                Json.parseToJsonElement(j.toString()).jsonObject["items"]?.jsonArray?.mapNotNull { it.toSeason() }.orEmpty()
            } catch (_: Exception) {
                emptyList()
            }
        }

        fun parseHistory(j: JSONObject?): List<HistoryItem> {
            val arr = j?.optJSONArray("items") ?: return emptyList()
            val out = ArrayList<HistoryItem>(arr.length())
            for (i in 0 until arr.length()) {
                val o = arr.optJSONObject(i) ?: continue
                val title = o.optString("season_name").ifBlank { o.optString("anime_name") }
                out += HistoryItem(
                    animeId = o.optLong("anime_id"),
                    seasonId = o.optLong("season_id"),
                    episodeNo = o.optInt("epizod_number"),
                    sectionNo = o.optInt("bolim_id"),
                    title = title,
                    photoUrl = o.optString("season_photo").ifBlank { o.optString("anime_photo") },
                    positionMs = o.optLong("position_ms"),
                    durationMs = o.optLong("duration_ms"),
                    views = o.optInt("view_count"),
                    watchedMs = o.optLong("watched_ms"),
                    quality = o.optString("last_quality"),
                    epizodId = o.optLong("epizod_id"),
                    updatedAt = o.optLong("updated_at"),
                    videoUrl = o.optString("video_url"),
                    thumbUrl = o.optString("thumb_url"),
                    thumbFile = o.optString("thumb_file"),
                    thumbMs = o.optLong("thumb_ms"),
                )
            }
            return out
        }
    }
}
