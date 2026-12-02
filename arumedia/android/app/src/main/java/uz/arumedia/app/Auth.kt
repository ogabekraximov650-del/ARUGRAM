package uz.arumedia.app

import android.content.Context
import android.content.SharedPreferences
import androidx.credentials.CredentialManager
import androidx.credentials.CustomCredential
import androidx.credentials.GetCredentialRequest
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialException
import com.google.android.libraries.identity.googleid.GetGoogleIdOption
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withContext
import org.json.JSONObject

data class User(val id: String, val name: String, val email: String, val picture: String)

/**
 * Google bilan kirish (Credential Manager) va sessiya. Telegram hozircha ulanmaydi.
 * Faqat Web Client ID kerak (worker tokenni shu `aud` bilan tekshiradi); Android Client ID (paket nomi + SHA-1) Google Cloud'da bo'lishi shart.
 */
object Auth {
    const val WEB_CLIENT_ID = "818006812529-2qjrc76nc1u2aads52gkoaar5k47lt63.apps.googleusercontent.com"

    private val _user = MutableStateFlow<User?>(null)
    val user: StateFlow<User?> = _user

    @Volatile var token: String? = null
        private set
    private var prefs: SharedPreferences? = null

    fun init(ctx: Context) {
        val p = ctx.applicationContext.getSharedPreferences("arumedia_auth", Context.MODE_PRIVATE)
        prefs = p
        token = p.getString("token", null)
        p.getString("user", null)?.let { s -> parseUser(s)?.let { if (token != null) _user.value = it } }
    }

    private fun parseUser(s: String): User? = runCatching {
        val j = JSONObject(s)
        User(j.optString("id"), j.optString("name"), j.optString("email"), j.optString("picture"))
    }.getOrNull()?.takeIf { it.id.isNotEmpty() }

    private fun save(t: String, u: JSONObject) {
        token = t
        prefs?.edit()?.putString("token", t)?.putString("user", u.toString())?.apply()
        _user.value = parseUser(u.toString())
    }

    private fun clear() {
        token = null
        prefs?.edit()?.remove("token")?.remove("user")?.apply()
        _user.value = null
    }

    /** Saqlangan sessiyani serverda tekshiradi; muddati tugagan bo'lsa chiqariladi (tarmoq xatosida tegilmaydi). */
    suspend fun refresh() = withContext(Dispatchers.IO) {
        val t = token ?: return@withContext
        val r = runCatching { Api.call("GET", "/api/me", t) }.getOrNull() ?: return@withContext
        if (r.code == 401) clear()
        else if (r.ok) r.json?.optJSONObject("user")?.let { save(t, it) }
    }

    /** `null` — kirildi; `""` — foydalanuvchi bekor qildi (xabar ko'rsatilmaydi); boshqa — xato matni. */
    suspend fun signIn(activityCtx: Context): String? {
        val idToken = googleIdToken(activityCtx) ?: return ""
        if (idToken.startsWith("!")) return idToken.drop(1)
        return withContext(Dispatchers.IO) {
            val r = runCatching { Api.postJson("/api/auth/google", JSONObject().put("id_token", idToken)) }.getOrNull()
                ?: return@withContext "Server bilan bog'lanib bo'lmadi"
            val t = r.json?.optString("token").orEmpty()
            val u = r.json?.optJSONObject("user")
            if (!r.ok || t.isEmpty() || u == null) r.error else { save(t, u); null }
        }
    }

    fun logout() {
        val t = token
        clear()
        if (t != null) Thread { runCatching { Api.call("POST", "/api/logout", t, ByteArray(0)) } }.start()
    }

    /** ID token; bekor qilinsa `null`; xato bo'lsa `"!xabar"`. */
    private suspend fun googleIdToken(ctx: Context): String? {
        val option = GetGoogleIdOption.Builder().setServerClientId(WEB_CLIENT_ID).setFilterByAuthorizedAccounts(false).build()
        val req = GetCredentialRequest.Builder().addCredentialOption(option).build()
        return try {
            val c = CredentialManager.create(ctx).getCredential(ctx, req).credential
            if (c is CustomCredential && c.type == GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_CREDENTIAL) {
                GoogleIdTokenCredential.createFrom(c.data).idToken
            } else "!Google akkaunt olinmadi"
        } catch (_: GetCredentialCancellationException) {
            null
        } catch (e: GetCredentialException) {
            "!Google bilan kirib bo'lmadi: ${e.message ?: e.type}"
        } catch (e: Exception) {
            "!Google bilan kirib bo'lmadi"
        }
    }
}
