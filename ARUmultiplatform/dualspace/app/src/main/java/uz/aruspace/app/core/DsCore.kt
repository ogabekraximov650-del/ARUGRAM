package uz.aruspace.app.core

import android.util.Log
import com.sun.jna.Native
import com.sun.jna.Pointer
import kotlinx.serialization.encodeToString

/**
 * Rust yadrosiga yagona kirish nuqtasi. Chaqiruvlar diskni o'qiydi/yozadi — faqat `Dispatchers.IO` da chaqiring.
 * Yadro yuklanmasa (arxitektura mos emas va h.k.) ilova yiqilmaydi: xato natija qaytadi.
 */
object DsCore {
    private const val TAG = "DsCore"

    @Volatile private var lib: DsLib? = null

    @Volatile var loadError: String? = null
        private set

    @Synchronized
    fun load(): Boolean {
        if (lib != null) return true
        return try {
            System.loadLibrary("ds_core")
            lib = Native.load("ds_core", DsLib::class.java)
            loadError = null
            true
        } catch (t: Throwable) {
            loadError = "${t.javaClass.simpleName}: ${t.message}"
            Log.e(TAG, "libds_core.so yuklanmadi: $loadError")
            false
        }
    }

    private fun take(l: DsLib, p: Pointer?): String {
        if (p == null) return ""
        return try {
            p.getString(0, "UTF-8")
        } finally {
            l.ds_free_string(p)
        }
    }

    private inline fun <T> call(block: (DsLib) -> Pointer?, parse: (String) -> DsResult<T>): DsResult<T> {
        if (!load()) return DsResult.Err("Yadro yuklanmadi: ${loadError ?: "noma'lum sabab"}")
        val l = lib ?: return DsResult.Err("Yadro yuklanmadi")
        return try {
            parse(take(l, block(l)))
        } catch (t: Throwable) {
            Log.e(TAG, "yadro chaqiruvi yiqildi", t)
            DsResult.Err("Yadro chaqiruvi yiqildi: ${t.message ?: t.javaClass.simpleName}")
        }
    }

    fun version(): String =
        when (val r = call({ it.ds_version() }, { DsJson.decode<String>(it) })) {
            is DsResult.Ok -> r.value
            is DsResult.Err -> "—"
        }

    fun parseApk(path: String): DsResult<ApkInfo> =
        call({ it.ds_parse_apk(path) }, { DsJson.decode<ApkInfo>(it) })

    fun install(apk: String, root: String, abis: List<String>): DsResult<InstalledPackage> =
        call({ it.ds_install(apk, root, DsJson.json.encodeToString(abis)) }, { DsJson.decode<InstalledPackage>(it) })

    fun list(root: String): DsResult<List<InstalledPackage>> =
        call({ it.ds_list(root) }, { DsJson.decode<List<InstalledPackage>>(it) })

    fun remove(root: String, pkg: String): DsResult<Unit> =
        call({ it.ds_remove(root, pkg) }, { DsJson.unit(it) })

    fun clearData(root: String, pkg: String): DsResult<Unit> =
        call({ it.ds_clear_data(root, pkg) }, { DsJson.unit(it) })
}
