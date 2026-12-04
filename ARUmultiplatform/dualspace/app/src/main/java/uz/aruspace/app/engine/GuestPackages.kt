package uz.aruspace.app.engine

import android.content.pm.ActivityInfo
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.os.Build
import android.os.Process
import java.io.File
import org.json.JSONObject

/**
 * Virtual ombordagi ilovalar haqida `PackageInfo`/`ApplicationInfo`/`ActivityInfo`.
 * Manifestni tizimning o'zi o'qiydi (`getPackageArchiveInfo`), keyin yo'llar (APK, native kutubxonalar, ma'lumot papkasi)
 * virtual ombor yo'llariga almashtiriladi — shunda `LoadedApk` APK'ni oddiy o'rnatilgandek yuklaydi.
 */
object GuestPackages {
    class Info(val pi: PackageInfo, val ai: ApplicationInfo)

    private val cache = HashMap<String, Info>()

    private fun pkgDir(pkg: String) = File(Engine.root(GuestProcess.app), "packages/$pkg")

    fun exists(pkg: String): Boolean = File(pkgDir(pkg), "base.apk").exists()

    fun apkPath(pkg: String): String? = File(pkgDir(pkg), "base.apk").takeIf { it.exists() }?.path

    /** Virtual omborda o'rnatilgan barcha paket nomlari. */
    fun installed(): List<String> =
        File(Engine.root(GuestProcess.app), "packages").listFiles().orEmpty()
            .filter { File(it, "base.apk").exists() }.map { it.name }

    @Synchronized
    fun info(pkg: String): Info? {
        cache[pkg]?.let { return it }
        val v = load(pkg) ?: return null
        cache[pkg] = v
        return v
    }

    fun activityInfo(pkg: String, name: String): ActivityInfo? = info(pkg)?.pi?.activities?.firstOrNull { it.name == name }

    @Suppress("DEPRECATION")
    private fun load(pkg: String): Info? {
        val dir = pkgDir(pkg)
        val apk = File(dir, "base.apk")
        if (!apk.exists()) return null
        val flags = PackageManager.GET_ACTIVITIES or PackageManager.GET_SERVICES or PackageManager.GET_RECEIVERS or
            PackageManager.GET_PROVIDERS or PackageManager.GET_META_DATA or PackageManager.GET_PERMISSIONS or
            PackageManager.GET_CONFIGURATIONS or PackageManager.GET_SHARED_LIBRARY_FILES or PackageManager.MATCH_DISABLED_COMPONENTS
        val withSig = flags or PackageManager.GET_SIGNATURES or
            (if (Build.VERSION.SDK_INT >= 28) PackageManager.GET_SIGNING_CERTIFICATES else 0)
        val pm = GuestProcess.app.packageManager
        val withSigInfo = try {
            pm.getPackageArchiveInfo(apk.path, withSig)
        } catch (t: Throwable) {
            ELog.w("imzo bilan o'qib bo'lmadi ($pkg): ${t.message}")
            null
        }
        val pi = withSigInfo ?: pm.getPackageArchiveInfo(apk.path, flags)
        if (pi == null) {
            ELog.e("getPackageArchiveInfo null: $pkg")
            return null
        }
        val ai = pi.applicationInfo ?: return null
        patch(ai, dir)
        pi.applicationInfo = ai
        fun fix(c: android.content.pm.ComponentInfo?) {
            if (c != null) {
                c.applicationInfo = ai
                c.processName = ai.processName
                c.enabled = true
            }
        }
        pi.activities?.forEach { fix(it) }
        pi.services?.forEach { fix(it) }
        pi.receivers?.forEach { fix(it) }
        pi.providers?.forEach { fix(it) }
        ELog.i("paket yuklandi: $pkg (activity=${pi.activities?.size ?: 0}, abi=${readAbi(dir)})")
        return Info(pi, ai)
    }

    private fun readAbi(dir: File): String? =
        try {
            val j = JSONObject(File(dir, "package.json").readText())
            if (j.isNull("abi")) null else j.getString("abi")
        } catch (_: Throwable) {
            null
        }

    /** `.so` fayllarni ichki xotiraga nusxalaydi (tashqi xotira `noexec`); o'zgarmagan fayllar qayta ko'chirilmaydi. */
    private fun syncLibs(pkg: String, src: File): File {
        val dst = Engine.nativeDir(GuestProcess.app, pkg)
        try {
            dst.mkdirs()
            val files = src.listFiles().orEmpty()
            for (f in files) {
                val t = File(dst, f.name)
                if (t.exists() && t.length() == f.length()) continue
                t.delete()
                f.copyTo(t, overwrite = true)
                t.setReadOnly()
            }
            dst.listFiles().orEmpty().filter { d -> files.none { it.name == d.name } }.forEach { it.delete() }
        } catch (t: Throwable) {
            ELog.w("kutubxonalarni ko'chirib bo'lmadi ($pkg): ${t.message}")
        }
        return dst
    }

    private fun patch(ai: ApplicationInfo, dir: File) {
        val apk = File(dir, "base.apk").path
        val data = File(Engine.root(GuestProcess.app), "data/${ai.packageName}").path
        ai.sourceDir = apk
        ai.publicSourceDir = apk
        val splits = File(dir, "splits").listFiles().orEmpty().filter { it.name.endsWith(".apk") }.sortedBy { it.name }
        if (splits.isEmpty()) {
            ai.splitSourceDirs = null
            ai.splitPublicSourceDirs = null
        } else {
            val paths = splits.map { it.path }.toTypedArray()
            ai.splitSourceDirs = paths
            ai.splitPublicSourceDirs = paths
            Refl.trySet(ai, "splitNames", splits.map { it.name.removeSuffix(".apk").removePrefix("split_") }.toTypedArray())
        }
        ai.nativeLibraryDir = syncLibs(ai.packageName, File(dir, "lib")).path
        ai.dataDir = data
        Refl.trySet(ai, "deviceProtectedDataDir", data)
        Refl.trySet(ai, "credentialProtectedDataDir", data)
        Refl.trySet(ai, "primaryCpuAbi", readAbi(dir))
        Refl.trySet(ai, "secondaryCpuAbi", null)
        ai.uid = Process.myUid()
        ai.processName = Engine.processName()
        ai.enabled = true
        ai.flags = ai.flags or ApplicationInfo.FLAG_INSTALLED or ApplicationInfo.FLAG_HAS_CODE
        File(data).mkdirs()
    }
}
