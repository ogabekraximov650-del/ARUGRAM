package uz.arumedia.app

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Lenta serverdan Rust yadrosi orqali olinadi (kirgan foydalanuvchiga). `null` — xato (tarmoq/server), bo'sh ro'yxat — hozircha video yo'q. */
object Feed {
    suspend fun load(kind: Int): List<Video>? = withContext(Dispatchers.IO) { Core.feed(kind)?.onEach { MediaRegistry.put(it) } }

    /** Foydalanuvchining o'z videolari. */
    suspend fun mine(): List<Video>? = withContext(Dispatchers.IO) { Core.mine()?.onEach { MediaRegistry.put(it) } }
}
