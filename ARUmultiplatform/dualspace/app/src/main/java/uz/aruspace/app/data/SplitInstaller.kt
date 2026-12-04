package uz.aruspace.app.data

import java.io.File
import java.util.zip.ZipFile
import org.json.JSONArray
import org.json.JSONObject
import uz.aruspace.app.engine.ELog

/**
 * Split APK (App Bundle) qo'llab-quvvatlash: `split_config.*.apk` fayllarini paket papkasiga (`splits/`) nusxalaydi va
 * ABI-split ichidagi native kutubxonalarni (`lib/<abi>/` ichidagi `.so` fayllarini) `lib/` ga ajratadi. Asosiy `base.apk` o'rnatilgandan keyin chaqiriladi.
 */
object SplitInstaller {
    private val SAFE_SO = Regex("^[A-Za-z0-9._+-]+\\.so$")

    /** Split nomi: `split_config.xhdpi.apk` -> `config.xhdpi`. */
    fun splitName(file: String): String = file.removeSuffix(".apk").removePrefix("split_")

    /** Qo'shilgan split'lar soni. */
    fun add(root: File, pkg: String, splits: List<String>, deviceAbis: List<String>): Int {
        val files = splits.map { File(it) }.filter { it.isFile && it.name.endsWith(".apk") }
        if (files.isEmpty()) return 0
        val dir = File(root, "packages/$pkg")
        val sdir = File(dir, "splits")
        sdir.deleteRecursively()
        sdir.mkdirs()
        for (f in files) {
            val dst = File(sdir, f.name)
            f.copyTo(dst, overwrite = true)
            dst.setReadOnly()
        }
        extractLibs(dir, files, deviceAbis)
        ELog.i("split'lar qo'shildi ($pkg): ${files.joinToString { it.name }}")
        return files.size
    }

    private fun extractLibs(dir: File, splits: List<File>, deviceAbis: List<String>) {
        try {
            // ABI -> (split, yozuv nomlari)
            val byAbi = LinkedHashMap<String, MutableList<Pair<File, String>>>()
            for (s in splits) {
                ZipFile(s).use { z ->
                    for (e in z.entries()) {
                        val m = Regex("^lib/([^/]+)/([^/]+)$").find(e.name) ?: continue
                        if (!SAFE_SO.matches(m.groupValues[2])) continue
                        byAbi.getOrPut(m.groupValues[1]) { ArrayList() }.add(s to e.name)
                    }
                }
            }
            if (byAbi.isEmpty()) return
            val pj = File(dir, "package.json")
            val json = JSONObject(pj.readText())
            val baseAbi = if (json.isNull("abi")) null else json.getString("abi")
            val abi = baseAbi?.takeIf { it in byAbi } ?: deviceAbis.firstOrNull { it in byAbi } ?: return
            val lib = File(dir, "lib")
            lib.mkdirs()
            val names = JSONArray()
            for ((s, entry) in byAbi.getValue(abi)) {
                val out = File(lib, entry.substringAfterLast('/'))
                out.delete()
                ZipFile(s).use { z -> z.getInputStream(z.getEntry(entry)).use { i -> out.outputStream().use { o -> i.copyTo(o) } } }
                out.setReadOnly()
                names.put(out.name)
            }
            if (baseAbi == null) {
                json.put("abi", abi)
                val old = json.optJSONArray("native_libs")
                if (old != null) for (i in 0 until old.length()) names.put(old.getString(i))
                json.put("native_libs", names)
                pj.writeText(json.toString())
            }
            ELog.i("split kutubxonalari ($abi): ${names.length()} ta")
        } catch (t: Throwable) {
            ELog.w("split kutubxonalarini ajratib bo'lmadi: ${t.message}")
        }
    }
}
