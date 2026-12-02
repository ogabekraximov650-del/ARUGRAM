package uz.arumedia.app

import android.util.Log
import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** Video kartasi ma'lumoti. Matnlar (ko'rish soni, davomiylik, vaqt) Rust yadrosida tayyorlanadi. */
@Serializable
data class Video(
    val id: String,
    val title: String,
    val channel: String,
    @SerialName("views_text") val viewsText: String = "",
    @SerialName("duration_text") val durationText: String = "",
    @SerialName("age_text") val ageText: String = "",
    val hue: Int = 0,
    val kind: Int = 0,
)

@Serializable
private data class FeedDto(val items: List<Video> = emptyList())

private val json = Json { ignoreUnknownKeys = true }

/** Rust javobi (`{"items":[...]}`) ni ro'yxatga aylantiradi; buzuq matn — bo'sh ro'yxat. */
fun parseFeed(text: String): List<Video> =
    runCatching { json.decodeFromString<FeedDto>(text).items }.getOrDefault(emptyList())

/** Rust yadrosi (`rust/src/lib.rs`) C funksiyalari; imzolar AYNAN bir xil. */
@Suppress("FunctionName")
interface CoreLib : Library {
    fun arumedia_version(): Pointer?
    fun arumedia_free(p: Pointer?)
    fun arumedia_feed(kind: Int, query: String): Pointer?
}

/** Yadroga yagona kirish. Yadro yuklanmasa ilova yiqilmaydi — bo'sh lenta va xato matni qaytadi. */
object Core {
    const val LONG = 0
    const val SHORT = 1

    @Volatile private var lib: CoreLib? = null

    @Volatile var loadError: String? = null
        private set

    @Synchronized
    fun load(): Boolean {
        if (lib != null) return true
        return try {
            System.loadLibrary("arumedia_core")
            lib = Native.load("arumedia_core", CoreLib::class.java)
            true
        } catch (t: Throwable) {
            loadError = "${t.javaClass.simpleName}: ${t.message}"
            Log.e("Core", "libarumedia_core.so yuklanmadi: $loadError")
            false
        }
    }

    private fun take(p: Pointer?): String {
        val l = lib ?: return ""
        if (p == null) return ""
        return try {
            p.getString(0, "UTF-8")
        } finally {
            l.arumedia_free(p)
        }
    }

    fun version(): String = lib?.let { take(it.arumedia_version()) } ?: ""

    /** `kind`: [LONG] yoki [SHORT]; `query` bo'sh bo'lmasa — qidiruv. */
    fun feed(kind: Int, query: String = ""): List<Video> {
        val l = lib ?: return emptyList()
        return parseFeed(take(l.arumedia_feed(kind, query)))
    }
}
