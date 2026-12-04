package uz.aruspace.app.engine

import android.app.Application
import android.app.Instrumentation
import android.content.Context
import android.os.Build

/** Stub jarayon (`:p<N>`) ichida dvigatel ilgaklarini o'rnatadi. Har qadam alohida jurnallanadi: bittasi yiqilsa qolganlari davom etadi. */
object GuestProcess {
    lateinit var app: Context
        private set
    var hostPkg: String = ""
        private set
    var slot: Int = -1
        private set

    private inline fun step(name: String, block: () -> Unit) {
        try {
            block()
            ELog.i("[ok] $name")
        } catch (t: Throwable) {
            ELog.e("[XATO] $name", t)
        }
    }

    fun install(ctx: Context, slot: Int) {
        this.app = ctx
        this.hostPkg = ctx.packageName
        this.slot = slot
        ELog.i("stub jarayon p$slot (pid ${android.os.Process.myPid()}), sdk=${Build.VERSION.SDK_INT}, abi=${Build.SUPPORTED_ABIS.joinToString()}")
        if (!Engine.supported) {
            ELog.w("Android 10+ kerak — ilgaklar o'rnatilmadi")
            return
        }
        // Ombor ildizini ilgaklardan OLDIN hisoblab qo'yamiz: getExternalFilesDir ichida PackageManager chaqiriladi,
        // ilgak o'rnatilgach esa (PmHandler -> GuestPackages -> Engine.root) cheksiz rekursiya (StackOverflow) bo'ladi.
        step("ombor") { Engine.root(ctx) }
        step("hidden-api") { check(HiddenApi.exemptAll()) { "bypass ishlamadi" } }
        val atClass = Refl.cls("android.app.ActivityThread")
        val at = Refl.method(atClass, "currentActivityThread").invoke(null) ?: run {
            ELog.e("ActivityThread topilmadi")
            return
        }

        step("instrumentation") {
            val ni = SpaceInstrumentation()
            Refl.set(ni, "mThread", at)
            Refl.set(at, "mInstrumentation", ni)
        }
        step("launch-swap") { LaunchSwap.install(at) }
        step("package-manager") {
            Refl.method(atClass, "getPackageManager").invoke(null) // sPackageManager ni ishga tushiradi
            val real = Refl.getStatic(atClass, "sPackageManager") ?: error("sPackageManager null")
            Refl.setStatic(atClass, "sPackageManager", Hooks.proxy("android.content.pm.IPackageManager", PmHandler(real)))
        }
        step("activity-task-manager") {
            Hooks.replaceSingleton(Refl.cls("android.app.ActivityTaskManager"), "IActivityTaskManagerSingleton") {
                Hooks.proxy("android.app.IActivityTaskManager", AtmHandler(it))
            }
        }
        step("activity-manager") {
            Hooks.replaceSingleton(Refl.cls("android.app.ActivityManager"), "IActivityManagerSingleton") {
                Hooks.proxy("android.app.IActivityManager", AmHandler(it))
            }
        }
        step("cached-providers") { Hooks.wrapCachedProviders(at) }
        step("notification-manager") { NotificationFix.install() }
        step("account-manager") { AccountsHook.install() }
        step("user-manager") { UserHook.install() }
        step("webview") { UserHook.enableWebView() }
    }
}
