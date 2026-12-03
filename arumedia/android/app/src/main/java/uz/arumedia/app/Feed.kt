package uz.arumedia.app

import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import java.io.File
import java.util.concurrent.ConcurrentHashMap

/**
 * Lenta serverdan Rust yadrosi orqali olinadi (kirgan foydalanuvchiga). `null` — xato (tarmoq/server), bo'sh ro'yxat — hozircha video yo'q.
 *
 * Doimiy kesh: oxirgi muvaffaqiyatli ro'yxat diskka (`filesDir/feed_cache`) yoziladi va ilova ochilganda DARHOL ko'rsatiladi;
 * yangisi fonda olinadi va kelganda almashadi (server sekin yoki o'chiq bo'lsa ham eski ro'yxat ko'rinib turadi).
 * Chiqishda (`logout`) kesh tozalanadi — boshqa akkaunt eski ro'yxatni ko'rmasligi uchun.
 */
object Feed {
    private val mem = ConcurrentHashMap<String, List<Video>>()
    @Volatile private var dir: File? = null
    private val enc = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    private fun feedKey(kind: Int) = "feed$kind"
    private const val MINE = "mine"

    /** Ilova boshida (kichik fayllar): diskdagi nusxalarni xotiraga oladi, birinchi kadrdayoq ro'yxat tayyor bo'ladi. */
    fun preload(ctx: Context) {
        val d = File(ctx.applicationContext.filesDir, "feed_cache").also { it.mkdirs() }
        dir = d
        d.listFiles()?.forEach { f ->
            val list = runCatching { parseFeed(f.readText()) }.getOrNull() ?: return@forEach
            list.forEach { MediaRegistry.put(it) }
            mem[f.nameWithoutExtension] = list
        }
    }

    /** Saqlangan lenta (`kind`: [Core.LONG] / [Core.SHORT]) yoki `null`. */
    fun cached(kind: Int): List<Video>? = mem[feedKey(kind)]

    fun cachedMine(): List<Video>? = mem[MINE]

    /** Chiqishda: xotira va disk keshini tozalaydi. */
    fun clear() {
        mem.clear()
        dir?.listFiles()?.forEach { runCatching { it.delete() } }
    }

    private fun store(key: String, list: List<Video>) {
        mem[key] = list
        val d = dir ?: return
        runCatching {
            val tmp = File(d, "$key.tmp")
            tmp.writeText("{\"items\":" + enc.encodeToString(ListSerializer(Video.serializer()), list) + "}")
            tmp.renameTo(File(d, "$key.json"))
        }
    }

    suspend fun load(kind: Int): List<Video>? = withContext(Dispatchers.IO) {
        Core.feed(kind)?.onEach { MediaRegistry.put(it) }?.also { store(feedKey(kind), it) }
    }

    /** Foydalanuvchining o'z videolari. */
    suspend fun mine(): List<Video>? = withContext(Dispatchers.IO) {
        Core.mine()?.onEach { MediaRegistry.put(it) }?.also { store(MINE, it) }
    }
}
