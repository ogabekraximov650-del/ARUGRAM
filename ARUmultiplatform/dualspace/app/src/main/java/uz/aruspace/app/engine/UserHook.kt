package uz.aruspace.app.engine

import android.os.Binder
import android.os.Bundle
import android.os.IBinder
import android.os.IInterface
import java.lang.reflect.InvocationHandler
import java.lang.reflect.Method

/**
 * `IUserManager` uchun yengil proksi. Virtual ilova o'z (asosiy ilovadan farqli) paket nomi bilan
 * `getApplicationRestrictions` ni chaqirsa, tizim "Only system may" deb SecurityException tashlaydi va
 * GMS `addAccount` yiqiladi. Bunday so'rovlarga bo'sh Bundle qaytariladi.
 */
internal object UserHook {
    private const val IFACE = "android.os.IUserManager"

    fun install() {
        val sm = Refl.cls("android.os.ServiceManager")
        @Suppress("UNCHECKED_CAST")
        val cache = Refl.getStatic(sm, "sCache") as MutableMap<String, IBinder>
        val realBinder = Refl.method(sm, "getService", String::class.java).invoke(null, "user") as? IBinder ?: error("user xizmati yo'q")
        val realIface = Refl.cls("$IFACE\$Stub").getMethod("asInterface", IBinder::class.java).invoke(null, realBinder) ?: error("asInterface null")
        var fake: IBinder? = null
        val proxy = Hooks.proxy(IFACE, Handler(realIface) { fake!! })
        fake = object : Binder() {
            override fun queryLocalInterface(descriptor: String): IInterface? = if (descriptor == IFACE) proxy as IInterface else null
            override fun getInterfaceDescriptor(): String = IFACE
        }
        cache["user"] = fake
    }

    private class Handler(private val real: Any, private val binder: () -> IBinder) : InvocationHandler {
        override fun invoke(proxy: Any, method: Method, args: Array<Any?>?): Any? {
            when (method.name) {
                "asBinder" -> return binder()
                "getApplicationRestrictions", "getApplicationRestrictionsForUser" -> {
                    return try {
                        Hooks.invokeReal(real, method, args)
                    } catch (e: SecurityException) {
                        Bundle()
                    }
                }
            }
            return Hooks.invokeReal(real, method, args)
        }
    }

    /** Ba'zi jarayonlarda `WebViewFactory.disableWebView()` chaqirilgan bo'ladi; GMS kirish sahifasi WebView talab qiladi. */
    fun enableWebView() {
        val f = Refl.cls("android.webkit.WebViewFactory")
        try {
            Refl.setStatic(f, "sWebViewDisabled", false)
            ELog.i("WebView yoqildi")
        } catch (t: Throwable) {
            ELog.w("WebView yoqilmadi: ${t.message}")
        }
    }
}
