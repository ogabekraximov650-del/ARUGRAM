package uz.arumedia.app

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Lenta serverdan olinadi (namunaviy ma'lumot YO'Q). `null` — xato (tarmoq/server), bo'sh ro'yxat — hozircha video yo'q. */
object Feed {
    suspend fun load(kind: Int): List<Video>? = withContext(Dispatchers.IO) {
        val r = runCatching { Api.call("GET", "/api/feed?kind=$kind&limit=30") }.getOrNull()
        if (r == null || !r.ok) null else Core.decorate(r.text, System.currentTimeMillis())
    }
}
