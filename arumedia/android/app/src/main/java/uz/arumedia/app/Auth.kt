package uz.arumedia.app

import android.content.Context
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

/**
 * Google bilan kirish. Kotlin FAQAT Google'dan ID token oladi (Credential Manager faqat shu yerda ishlaydi); sessiya va tarmoq — Rust yadrosida.
 * Web Client ID worker tokenni tekshiradigan `aud` bilan bir xil bo'lishi shart; Android Client (paket + SHA-1) Google Cloud'da bo'ladi.
 */
object Auth {
    const val WEB_CLIENT_ID = "818006812529-2qjrc76nc1u2aads52gkoaar5k47lt63.apps.googleusercontent.com"

    private val _user = MutableStateFlow<User?>(null)
    val user: StateFlow<User?> = _user

    fun init(ctx: Context) {
        _user.value = Core.init(ctx)
    }

    /** Saqlangan sessiyani serverda tekshiradi; muddati tugagan bo'lsa chiqariladi (tarmoq xatosida tegilmaydi). */
    suspend fun refresh() = withContext(Dispatchers.IO) {
        if (_user.value != null) _user.value = Core.refresh()
    }

    /** `null` — kirildi; `""` — foydalanuvchi bekor qildi (xabar ko'rsatilmaydi); boshqa — xato matni. */
    suspend fun signIn(activityCtx: Context): String? {
        val idToken = googleIdToken(activityCtx) ?: return ""
        if (idToken.startsWith("!")) return idToken.drop(1)
        return withContext(Dispatchers.IO) {
            val err = Core.loginGoogle(idToken)
            if (err == null) _user.value = Core.session()
            err
        }
    }

    fun logout() {
        Core.logout()
        Feed.clear()
        _user.value = null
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
