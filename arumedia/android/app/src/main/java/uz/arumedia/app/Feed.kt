package uz.arumedia.app

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Lenta serverdan olinadi (kirgan foydalanuvchiga). `null` — xato (tarmoq/server), bo'sh ro'yxat — hozircha video yo'q. */
object Feed {
    /** Foydalanuvchining o'z videolari. */
    suspend fun mine(): List<Video>? = withContext(Dispatchers.IO) {
        val r = runCatching { Api.call("GET", "/api/my", Auth.token) }.getOrNull()
        if (r == null || !r.ok) null else Core.decorate(r.text, System.currentTimeMillis()).onEach { MediaRegistry.put(it) }
    }

    suspend fun load(kind: Int): List<Video>? = withContext(Dispatchers.IO) {
        val r = runCatching { Api.call("GET", "/api/feed?kind=$kind&limit=30", Auth.token) }.getOrNull()
        if (r == null || !r.ok) null else Core.decorate(r.text, System.currentTimeMillis()).onEach { MediaRegistry.put(it) }
    }
}
