package uz.aruspace.app.data

import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.graphics.drawable.Drawable
import android.net.Uri
import android.os.Build
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.core.graphics.drawable.toBitmap
import java.io.File
import uz.aruspace.app.core.DsCore
import uz.aruspace.app.core.DsResult
import uz.aruspace.app.core.InstalledPackage

/** Virtual makondagi ilova (ARU Space ichiga qo'shilgan). */
data class VirtualApp(val info: InstalledPackage, val label: String, val icon: ImageBitmap?)

/** Telefonda o'rnatilgan, virtual makonga qo'shish mumkin bo'lgan ilova. */
data class HostApp(val packageName: String, val label: String, val apkPath: String, val icon: ImageBitmap?, val splits: List<String> = emptyList())

class SpaceRepository(private val context: Context) {
    private val pm: PackageManager = context.packageManager

    /** Virtual ombor ildizi (ilovaning shaxsiy papkasi ichida). */
    val root: File = uz.aruspace.app.engine.Engine.root(context)

    /** Qurilma ABI'lari, afzallik tartibida (masalan `["armeabi-v7a","armeabi"]`). */
    val deviceAbis: List<String> = Build.SUPPORTED_ABIS.toList()

    private fun iconOf(d: Drawable?): ImageBitmap? =
        try {
            d?.toBitmap(96, 96)?.asImageBitmap()
        } catch (_: Throwable) {
            null
        }

    /** Virtual ilovalar (yadro ro'yxati + belgi/nom — saqlangan APK'dan). */
    fun virtualApps(): DsResult<List<VirtualApp>> =
        when (val r = DsCore.list(root.absolutePath)) {
            is DsResult.Err -> r
            is DsResult.Ok -> DsResult.Ok(r.value.map { toVirtual(it) })
        }

    private fun toVirtual(p: InstalledPackage): VirtualApp {
        val apk = File(root, "packages/${p.packageName}/base.apk").absolutePath
        var label = p.packageName
        var icon: ImageBitmap? = null
        try {
            val pi = pm.getPackageArchiveInfo(apk, 0)
            val ai = pi?.applicationInfo
            if (ai != null) {
                ai.sourceDir = apk
                ai.publicSourceDir = apk
                label = ai.loadLabel(pm).toString().ifBlank { p.packageName }
                icon = iconOf(ai.loadIcon(pm))
            }
        } catch (_: Throwable) {
        }
        return VirtualApp(p, label, icon)
    }

    /** Telefondagi ishga tushiriladigan ilovalar (o'zimizdan va allaqachon qo'shilganlardan tashqari). */
    @Suppress("DEPRECATION")
    fun hostApps(alreadyAdded: Set<String>): List<HostApp> {
        val launcher = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        val pkgs = pm.queryIntentActivities(launcher, 0).map { it.activityInfo.packageName }.toSet()
        return pkgs
            .filter { it != context.packageName && it !in alreadyAdded }
            .mapNotNull { pkg ->
                try {
                    val ai: ApplicationInfo = pm.getApplicationInfo(pkg, 0)
                    HostApp(pkg, ai.loadLabel(pm).toString(), ai.sourceDir, iconOf(ai.loadIcon(pm)), ai.splitSourceDirs?.toList().orEmpty())
                } catch (_: Throwable) {
                    null
                }
            }
            .sortedBy { it.label.lowercase() }
    }

    fun install(apkPath: String, splits: List<String> = emptyList()): DsResult<InstalledPackage> {
        val r = DsCore.install(apkPath, root.absolutePath, deviceAbis)
        if (r is DsResult.Ok && splits.isNotEmpty()) {
            try {
                SplitInstaller.add(root, r.value.packageName, splits, deviceAbis)
            } catch (t: Throwable) {
                uz.aruspace.app.engine.ELog.w("split'larni qo'shib bo'lmadi: ${t.message}")
            }
        }
        return r
    }

    /** Tanlangan APK faylni (SAF) vaqtinchalik nusxaga ko'chirib o'rnatadi. */
    fun installFromUri(uri: Uri): DsResult<InstalledPackage> {
        val tmp = File(context.cacheDir, "picked.apk")
        return try {
            context.contentResolver.openInputStream(uri).use { input ->
                if (input == null) return DsResult.Err("Faylni ochib bo'lmadi")
                tmp.outputStream().use { out -> input.copyTo(out) }
            }
            install(tmp.absolutePath)
        } catch (t: Throwable) {
            DsResult.Err("Faylni o'qib bo'lmadi: ${t.message ?: t.javaClass.simpleName}")
        } finally {
            tmp.delete()
        }
    }

    /** Telefonda tizim sifatida o'rnatilgan paketni (masalan, Google xizmatlari) makonga nusxalaydi. */
    @Suppress("DEPRECATION")
    fun installSystemPackage(pkg: String): DsResult<InstalledPackage> =
        try {
            pm.getApplicationInfo(pkg, 0).let { install(it.sourceDir, it.splitSourceDirs?.toList().orEmpty()) }
        } catch (t: Throwable) {
            DsResult.Err("$pkg telefonda topilmadi: ${t.message ?: t.javaClass.simpleName}")
        }

    fun remove(pkg: String): DsResult<Unit> {
        killRunning(pkg)
        uz.aruspace.app.engine.Engine.nativeDir(context, pkg).deleteRecursively()
        val r = DsCore.remove(root.absolutePath, pkg)
        // Rust o'chira olmasa (fayl band, ruxsat) — to'g'ridan-to'g'ri o'chirib ko'ramiz
        val left = listOf(File(root, "packages/$pkg"), File(root, "data/$pkg"))
        left.forEach { if (it.exists()) it.deleteRecursively() }
        if (left.any { it.exists() }) return r
        return DsResult.Ok(Unit)
    }

    /** Shu ilova ishlayotgan slot jarayonini to'xtatadi (fayllarni qayta yozib turmasligi uchun). */
    private fun killRunning(pkg: String) {
        try {
            File(root, "run").listFiles()?.forEach { f ->
                val parts = f.readText().trim().split(" ")
                val pid = parts.getOrNull(0)?.toIntOrNull() ?: return@forEach
                if (parts.getOrNull(1) == pkg) {
                    android.os.Process.killProcess(pid)
                    f.delete()
                }
            }
            Thread.sleep(300)
        } catch (_: Throwable) {
        }
    }

    fun clearData(pkg: String): DsResult<Unit> = DsCore.clearData(root.absolutePath, pkg)

    fun engineVersion(): String = DsCore.version()

    fun engineError(): String? = if (DsCore.load()) null else DsCore.loadError
}
