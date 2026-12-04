package uz.aruspace.app.core

import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * Yadro javobini (`{"ok":true,"data":...}` / `{"ok":false,"error":"..."}`) tahlil qiladi.
 * JNA'siz, shuning uchun JVM birlik testlarida sinaladi.
 */
object DsJson {
    val json = Json { ignoreUnknownKeys = true }

    fun envelope(text: String): DsResult<JsonElement> =
        try {
            val o = json.parseToJsonElement(text).jsonObject
            if (o["ok"]?.jsonPrimitive?.booleanOrNull == true) {
                DsResult.Ok(o["data"] ?: JsonNull)
            } else {
                DsResult.Err(o["error"]?.jsonPrimitive?.contentOrNull ?: "Noma'lum xato")
            }
        } catch (e: Exception) {
            DsResult.Err("Yadro javobi noto'g'ri: ${e.message ?: e.javaClass.simpleName}")
        }

    inline fun <reified T> decode(text: String): DsResult<T> =
        when (val r = envelope(text)) {
            is DsResult.Err -> r
            is DsResult.Ok ->
                try {
                    DsResult.Ok(json.decodeFromJsonElement<T>(r.value))
                } catch (e: Exception) {
                    DsResult.Err("Yadro javobi mos emas: ${e.message ?: e.javaClass.simpleName}")
                }
        }

    fun unit(text: String): DsResult<Unit> =
        when (val r = envelope(text)) {
            is DsResult.Err -> r
            is DsResult.Ok -> DsResult.Ok(Unit)
        }
}
