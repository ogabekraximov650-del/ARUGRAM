package uz.arumediatv.com.data

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

/**
 * UZ: qidiruvdan ochilgan animelar (eng oxirgisi tepada, 40 tagacha) telefon xotirasida eslab qolinadi (arumediatv-rs `remember_search` kabi).
 * EN: seasons opened from search are remembered on the device (newest first, up to 40).
 */
class SearchRecent(context: Context) {
    private val prefs = context.getSharedPreferences("aru_search", Context.MODE_PRIVATE)

    fun load(): List<Pair<Long, Long>> = try {
        val a = JSONArray(prefs.getString("recent", "[]"))
        (0 until a.length()).mapNotNull { a.optJSONObject(it) }.map { it.optLong("a") to it.optLong("s") }
    } catch (_: Exception) {
        emptyList()
    }

    fun remember(animeId: Long, seasonId: Long): List<Pair<Long, Long>> {
        val l = (listOf(animeId to seasonId) + load().filter { it != animeId to seasonId }).take(40)
        val a = JSONArray()
        l.forEach { a.put(JSONObject().put("a", it.first).put("s", it.second)) }
        prefs.edit().putString("recent", a.toString()).apply()
        return l
    }
}
