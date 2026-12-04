package uz.aruspace.app.engine

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Process
import java.io.File

/**
 * Virtual ishga tushirish dvigateli (2-bosqich). UI jarayoni (`launch`) ilovani boshlaydi; har bir ilova alohida
 * stub jarayonda (`uz.aruspace.app:p<N>`) ishlaydi. Stub activity tizim tomonidan ochiladi, keyin ilova jarayoni uni
 * virtual ilovaning haqiqiy activity'siga ALMASHTIRADI (`LaunchSwap`).
 */
object Engine {
    const val SLOTS = 10
    const val EXTRA_INTENT = "ds.intent"
    const val EXTRA_PKG = "ds.pkg"
    const val EXTRA_ACTIVITY = "ds.activity"
    const val EXTRA_ADD_ACCOUNT = "ds.addaccount"
    const val GMS = "com.google.android.gms"

    /** Stub jarayonda: hozir yuklangan virtual ilova (bitta jarayon — bitta ilova). */
    @Volatile
    var guestPkg: String? = null

    /** Dvigatel ishlashi uchun minimal Android versiyasi (ATM/ClientTransaction: Android 10). */
    val supported: Boolean get() = Build.VERSION.SDK_INT >= 29

    @Volatile
    private var rootCache: File? = null

    /**
     * Virtual ombor ildizi: `Android/data/<paket>/files/space` (fayl menejerida ko'rinadi). Tashqi xotira bo'lmasa — ichki `files/space`.
     * Eski ichki ombor bo'lsa, bir marta ko'chiriladi. Native kutubxonalar (.so) istisno: tashqi xotira `noexec`, ular ichkida turadi.
     */
    @Synchronized
    fun root(ctx: Context): File {
        rootCache?.let { return it }
        val internal = File(ctx.filesDir, "space")
        val ext = try {
            ctx.getExternalFilesDir(null)?.let { File(it, "space") }?.also { it.mkdirs() }?.takeIf { it.isDirectory && it.canWrite() }
        } catch (_: Throwable) {
            null
        }
        val r = ext ?: internal.also { it.mkdirs() }
        if (ext != null && internal.exists() && internal.list().orEmpty().isNotEmpty() && ext.list().orEmpty().isEmpty()) {
            try {
                internal.copyRecursively(ext, overwrite = true)
                internal.deleteRecursively()
                ELog.i("ombor ichki xotiradan Android/data ga ko'chirildi")
            } catch (t: Throwable) {
                ELog.w("ko'chirib bo'lmadi: ${t.message}")
            }
        }
        rootCache = r
        return r
    }

    /** Native kutubxonalar uchun ichki papka (tashqi xotirada kod ishga tushmaydi). */
    fun nativeDir(ctx: Context, pkg: String): File = File(ctx.filesDir, "nativelibs/$pkg")

    fun processName(): String =
        try {
            File("/proc/self/cmdline").readText().trim { it == '\u0000' || it == ' ' }
        } catch (_: Throwable) {
            ""
        }

    /** `uz.aruspace.app:p3` -> 3; boshqa jarayon (UI) -> null. */
    fun slotOf(processName: String): Int? = Regex(":p(\\d+)$").find(processName)?.groupValues?.get(1)?.toIntOrNull()

    fun stubClassName(hostPkg: String, slot: Int): String = "uz.aruspace.app.engine.StubP$slot".also { check(hostPkg.isNotEmpty()) }

    fun isAlive(pid: Int, name: String): Boolean =
        try {
            File("/proc/$pid/cmdline").readText().trim { it == '\u0000' || it == ' ' } == name
        } catch (_: Throwable) {
            false
        }

    private fun runFile(ctx: Context, slot: Int) = File(root(ctx), "run/p$slot")

    /** Stub jarayon virtual ilovani yuklaganda yozadi: "pid paket". */
    fun markRunning(ctx: Context, slot: Int, pkg: String) {
        try {
            runFile(ctx, slot).apply { parentFile?.mkdirs() }.writeText("${Process.myPid()} $pkg")
        } catch (t: Throwable) {
            ELog.w("run belgisi yozilmadi: ${t.message}")
        }
    }

    /** Slot boshqa ilova bilan band bo'lsa, o'sha jarayonni to'xtatadi. */
    private fun freeSlotFor(ctx: Context, slot: Int, pkg: String) {
        try {
            val f = runFile(ctx, slot)
            if (!f.exists()) return
            val parts = f.readText().trim().split(" ")
            val pid = parts.getOrNull(0)?.toIntOrNull() ?: return
            val owner = parts.getOrNull(1) ?: return
            if (owner != pkg && isAlive(pid, "${ctx.packageName}:p$slot")) {
                ELog.i("slot p$slot band ($owner), to'xtatilmoqda")
                Process.killProcess(pid)
            }
        } catch (t: Throwable) {
            ELog.w("slotni bo'shatib bo'lmadi: ${t.message}")
        }
    }

    /** Makondagi (virtual) Google hisoblari: `space/accounts.json` dan. */
    fun googleAccounts(ctx: Context): List<String> =
        try {
            val f = File(root(ctx), "accounts.json")
            if (!f.exists()) emptyList() else {
                val a = org.json.JSONArray(f.readText())
                (0 until a.length()).map { a.getJSONObject(it) }.filter { it.optString("type") == "com.google" }.map { it.optString("name") }
            }
        } catch (_: Throwable) {
            emptyList()
        }

    /** Sozlamadan: virtual Google xizmatlarining "Hisob qo'shish" sahifasini ochadi (GMS slotidagi stub orqali). */
    fun launchAddAccount(ctx: Context): String? {
        if (!supported) return "Dvigatel Android 10 va undan yuqorisini talab qiladi."
        if (!File(root(ctx), "packages/$GMS/base.apk").exists()) return "Avval \"Google xizmatlarini qo'shish\" tugmasini bosing."
        val slot = SlotStore(File(root(ctx), "slots")).slotFor(GMS)
        val stub = Intent()
            .setComponent(ComponentName(ctx.packageName, stubClassName(ctx.packageName, slot)))
            .putExtra(EXTRA_ADD_ACCOUNT, true)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        return try {
            ELog.i("hisob qo'shish -> slot p$slot")
            ctx.startActivity(stub)
            null
        } catch (t: Throwable) {
            ELog.e("hisob qo'shish xatosi", t)
            "Ochib bo'lmadi: ${t.message ?: t.javaClass.simpleName}"
        }
    }

    /** Virtual ilovaning asosiy (launcher) activity'sini stub orqali ochadi. Xato bo'lsa — matn, bo'lmasa null. */
    fun launch(ctx: Context, pkg: String, launcherActivity: String?): String? {
        if (!supported) return "Dvigatel Android 10 va undan yuqorisini talab qiladi (sizda ${Build.VERSION.SDK_INT})."
        val activity = launcherActivity ?: return "Bu ilovada ishga tushirish activity'si topilmadi."
        val slot = SlotStore(File(root(ctx), "slots")).slotFor(pkg)
        freeSlotFor(ctx, slot, pkg)
        val real = Intent(Intent.ACTION_MAIN)
            .addCategory(Intent.CATEGORY_LAUNCHER)
            .setComponent(ComponentName(pkg, activity))
        val stub = Intent()
            .setComponent(ComponentName(ctx.packageName, stubClassName(ctx.packageName, slot)))
            .putExtra(EXTRA_INTENT, real)
            .putExtra(EXTRA_PKG, pkg)
            .putExtra(EXTRA_ACTIVITY, activity)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED)
        return try {
            ELog.i("launch $pkg/$activity -> slot p$slot")
            ctx.startActivity(stub)
            null
        } catch (t: Throwable) {
            ELog.e("launch xatosi", t)
            "Ishga tushirib bo'lmadi: ${t.message ?: t.javaClass.simpleName}"
        }
    }

    /** `Application.attachBaseContext` da chaqiriladi: faqat stub jarayonlarda (`:p<N>`) ilgaklar o'rnatiladi. */
    fun onAttach(app: Context) {
        ELog.attach(app)
        val name = processName()
        val slot = slotOf(name) ?: return
        GuestProcess.install(app, slot)
    }
}
