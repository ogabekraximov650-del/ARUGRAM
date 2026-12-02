package uz.arumedia.app

import java.net.HttpURLConnection
import java.net.URL
import org.json.JSONObject

/** ARUmedia worker bilan oddiy HTTP (tashqi kutubxonasiz). Hamma chaqiruv bloklaydi — faqat `Dispatchers.IO` da. */
object Api {
    const val BASE = "https://arumedia-api.uzcom.workers.dev"

    class Resp(val code: Int, val text: String) {
        val json: JSONObject? get() = runCatching { JSONObject(text) }.getOrNull()
        val ok: Boolean get() = code in 200..299
        val error: String get() = json?.optString("error").orEmpty().ifEmpty { "HTTP $code" }
    }

    fun call(
        method: String,
        path: String,
        token: String? = null,
        body: ByteArray? = null,
        contentType: String = "application/json",
        readTimeoutMs: Int = 30_000,
    ): Resp {
        val c = URL(BASE + path).openConnection() as HttpURLConnection
        try {
            c.requestMethod = method
            c.connectTimeout = 15_000
            c.readTimeout = readTimeoutMs
            if (token != null) c.setRequestProperty("Authorization", "Bearer $token")
            if (body != null) {
                c.doOutput = true
                c.setRequestProperty("Content-Type", contentType)
                c.setFixedLengthStreamingMode(body.size)
                c.outputStream.use { it.write(body, 0, body.size) }
            }
            val code = c.responseCode
            val text = (if (code in 200..299) c.inputStream else c.errorStream)?.bufferedReader()?.use { it.readText() }.orEmpty()
            return Resp(code, text)
        } finally {
            c.disconnect()
        }
    }

    fun postJson(path: String, json: JSONObject, token: String? = null): Resp =
        call("POST", path, token, json.toString().toByteArray(Charsets.UTF_8))
}
