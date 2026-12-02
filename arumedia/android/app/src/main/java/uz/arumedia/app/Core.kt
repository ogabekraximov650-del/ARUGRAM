package uz.arumedia.app

import android.content.Context
import android.util.Log
import androidx.compose.runtime.Immutable
import com.sun.jna.Library
import com.sun.jna.Memory
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.ptr.IntByReference
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** Video kartasi ma'lumoti. Matnlar (ko'rish soni, davomiylik, vaqt) Rust yadrosida tayyorlanadi. */
@Immutable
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
    /** Yuklangan fayl nomi, hajmi, shifr kaliti (32 hex) va muqova bormi (0/1) — pleyer va muqova shundan foydalanadi. */
    val media: String = "",
    val size: Long = 0,
    val key: String = "",
    val cover: Int = 0,
)

data class User(val id: String, val name: String, val email: String, val picture: String)

@Serializable
private data class UserDto(val id: String = "", val name: String = "", val email: String = "", val picture: String = "")

@Serializable
private data class SessionDto(val user: UserDto? = null, val error: String? = null)

@Serializable
private data class FeedDto(val items: List<Video> = emptyList(), val error: String? = null)

@Serializable
private data class UpDto(val phase: String = "idle", val done: Long = 0, val total: Long = 0, val title: String = "", val error: String = "")

private val json = Json { ignoreUnknownKeys = true }

/** Yadro javobi (`{"items":[...]}`) ni ro'yxatga aylantiradi. Xato (`{"error":..}`) yoki buzuq matn — `null`. */
fun parseFeed(text: String): List<Video>? = runCatching { json.decodeFromString<FeedDto>(text) }.getOrNull()?.takeIf { it.error == null }?.items

/** Yadroning kirish javobi: `null` — kirildi; aks holda xato matni (tushunarsiz javob — "Server javobi tushunarsiz"). */
fun loginError(text: String): String? {
    val dto = runCatching { json.decodeFromString<SessionDto>(text) }.getOrNull() ?: return "Server javobi tushunarsiz"
    return if (dto.user != null) null else dto.error ?: "Kirib bo'lmadi"
}

/** Rust yadrosi (`rust/src/lib.rs`) C funksiyalari; imzolar AYNAN bir xil. */
@Suppress("FunctionName")
interface CoreLib : Library {
    fun arumedia_version(): Pointer?
    fun arumedia_free(p: Pointer?)
    fun arumedia_init(api: String, dataDir: String, cacheDir: String): Pointer?
    fun arumedia_session(): Pointer?
    fun arumedia_login_google(idToken: String): Pointer?
    fun arumedia_refresh(): Pointer?
    fun arumedia_logout()
    fun arumedia_feed(kind: Int, nowMs: Long): Pointer?
    fun arumedia_my(nowMs: Long): Pointer?
    fun arumedia_view(id: String)
    fun arumedia_thumb(name: String, key: String, outLen: IntByReference): Pointer?
    fun arumedia_free_bytes(p: Pointer?, len: Int)
    fun arumedia_media_open(name: String, key: String, size: Long): Long
    fun arumedia_media_read(h: Long, pos: Long, buf: Pointer, len: Int): Int
    fun arumedia_media_close(h: Long)
    fun arumedia_upload_start(fd: Int, source: String, size: Long, title: String, kind: Int, secs: Int, cover: ByteArray?, coverLen: Int): Int
    fun arumedia_upload_state(): Pointer?
    fun arumedia_upload_reset()
}

/**
 * Yadroga yagona kirish. BARCHA og'ir ish (tarmoq, sessiya, yuklash, bo'laklar keshi, shifr ochish, muqova) Rust'da; bu yerda faqat ingichka o'ram.
 * Hamma chaqiruv bloklaydi — faqat fon oqimidan. Yadro yuklanmasa ilova yiqilmaydi.
 */
object Core {
    const val LONG = 0
    const val SHORT = 1
    const val API = "https://arumedia-api.uzcom.workers.dev"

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

    private fun userOf(text: String): User? =
        runCatching { json.decodeFromString<SessionDto>(text).user }.getOrNull()?.takeIf { it.id.isNotEmpty() }?.let { User(it.id, it.name, it.email, it.picture) }

    fun version(): String = lib?.let { take(it.arumedia_version()) } ?: ""

    /** Ilova boshida bir marta: saqlangan sessiyadagi foydalanuvchi (yoki `null`). */
    fun init(ctx: Context): User? {
        val l = lib ?: return null
        val app = ctx.applicationContext
        return userOf(take(l.arumedia_init(API, app.filesDir.absolutePath, app.cacheDir.absolutePath)))
    }

    fun session(): User? = lib?.let { userOf(take(it.arumedia_session())) }

    /** Saqlangan sessiyani serverda tekshiradi (muddati tugagan bo'lsa chiqariladi). */
    fun refresh(): User? = lib?.let { userOf(take(it.arumedia_refresh())) }

    /** Google ID token bilan kirish: `null` — kirildi, aks holda xato matni. */
    fun loginGoogle(idToken: String): String? {
        val l = lib ?: return "Yadro yuklanmadi"
        return loginError(take(l.arumedia_login_google(idToken)))
    }

    fun logout() {
        lib?.arumedia_logout()
    }

    /** Lenta (`kind`: [LONG] / [SHORT]); `null` — xato. */
    fun feed(kind: Int): List<Video>? = lib?.let { parseFeed(take(it.arumedia_feed(kind, System.currentTimeMillis()))) }

    fun mine(): List<Video>? = lib?.let { parseFeed(take(it.arumedia_my(System.currentTimeMillis()))) }

    fun view(id: String) {
        lib?.arumedia_view(id)
    }

    /** Muqova (ochilgan JPEG baytlari) yoki `null`. */
    fun thumb(name: String, key: String): ByteArray? {
        val l = lib ?: return null
        val n = IntByReference()
        val p = l.arumedia_thumb(name, key, n) ?: return null
        return try {
            p.getByteArray(0, n.value)
        } finally {
            l.arumedia_free_bytes(p, n.value)
        }
    }

    fun mediaOpen(name: String, key: String, size: Long): Long = lib?.arumedia_media_open(name, key, size) ?: -9
    fun mediaRead(h: Long, pos: Long, buf: Memory, len: Int): Int = lib?.arumedia_media_read(h, pos, buf, len) ?: -9
    fun mediaClose(h: Long) {
        lib?.arumedia_media_close(h)
    }

    /** Yuklashni Rust'da boshlaydi (alohida oqimda). `0` — boshlandi, `1` — allaqachon ishlayapti, boshqa — xato. */
    fun uploadStart(fd: Int, source: String, size: Long, title: String, kind: Int, secs: Int, cover: ByteArray?): Int =
        lib?.arumedia_upload_start(fd, source, size, title, kind, secs, cover, cover?.size ?: 0) ?: 3

    fun uploadState(): UpState {
        val l = lib ?: return UpState.Idle
        val s = runCatching { json.decodeFromString<UpDto>(take(l.arumedia_upload_state())) }.getOrNull() ?: return UpState.Idle
        return when (s.phase) {
            "running" -> UpState.Running(s.done, s.total)
            "done" -> UpState.Done(s.title)
            "failed" -> UpState.Failed(s.error.ifEmpty { "Yuklashda xato" })
            else -> UpState.Idle
        }
    }

    fun uploadReset() {
        lib?.arumedia_upload_reset()
    }
}
