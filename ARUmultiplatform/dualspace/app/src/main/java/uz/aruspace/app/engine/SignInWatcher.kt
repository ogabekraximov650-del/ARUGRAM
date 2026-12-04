package uz.aruspace.app.engine

import android.content.Intent
import android.os.Handler
import android.os.Looper

/**
 * Virtual ilova Google bilan kirishni boshlaganda (GMS'ning sign-in xizmatiga ulansa) va makonda Google hisobi bo'lmasa —
 * avtomatik "Hisob qo'shish" sahifasini (virtual GMS'ning o'zi) ochadi.
 */
internal object SignInWatcher {
    private const val GMS = "com.google.android.gms"
    private var last = 0L

    private fun isSignIn(a: String?): Boolean =
        a != null && (a.contains("signin.START") || a.contains("identity.service.signin") || a.contains("credentials.service") ||
            a.contains("auth.api.credentials") || a.contains("auth.api.identity"))

    /** Virtual ilova Google kirish activity'sini ochganda (androidx Credential Manager / GoogleSignIn). */
    fun onActivity(cls: String?) {
        if (cls == null) return
        if (!(cls.contains("androidx.credentials.playservices.HiddenActivity") || cls.contains("auth.api.signin.internal.SignInHubActivity") ||
                cls.contains("GoogleSignIn") || cls.contains("firebase.ui.auth"))) return
        trigger("activity $cls")
    }

    private fun trigger(why: String) {
        try {
            if (VirtualAccounts.list("com.google").isNotEmpty()) return
            val now = System.currentTimeMillis()
            if (now - last < 60_000) return
            last = now
            ELog.i("Google kirish boshlandi, hisob yo'q -> hisob qo'shish sahifasi ($why)")
            Handler(Looper.getMainLooper()).post {
                if (!AccountsHook.startAddAccount("com.google")) ELog.w("com.google autentifikatori yo'q (Google xizmatlari qo'shilmagan?)")
            }
        } catch (t: Throwable) {
            ELog.w("SignInWatcher: ${t.message}")
        }
    }

    fun onBind(intent: Intent) {
        try {
            val pkg = intent.component?.packageName ?: intent.`package`
            if (pkg != GMS || !isSignIn(intent.action)) return
            if (Engine.guestPkg == GMS) return // GMS o'zi bog'lanyapti
            if (VirtualAccounts.list("com.google").isNotEmpty()) return
            val now = System.currentTimeMillis()
            if (now - last < 60_000) return
            last = now
            ELog.i("Google kirish boshlandi, hisob yo'q -> hisob qo'shish sahifasi (${intent.action})")
            Handler(Looper.getMainLooper()).post {
                if (!AccountsHook.startAddAccount("com.google")) ELog.w("com.google autentifikatori yo'q (Google xizmatlari qo'shilmagan?)")
            }
        } catch (t: Throwable) {
            ELog.w("SignInWatcher: ${t.message}")
        }
    }
}
