package uz.aruspace.app.engine

import android.content.Intent
import android.content.res.AssetManager
import android.content.res.Configuration
import android.content.res.Resources
import android.util.DisplayMetrics
import java.util.concurrent.ConcurrentHashMap
import org.xmlpull.v1.XmlPullParser

/**
 * Virtual ilova manifestidagi intent-filter'lar (`PackageInfo` ularni bermaydi). Yashirin intentlarni (action bo'yicha)
 * virtual komponentga yo'naltirish va akkaunt autentifikatorlarini topish uchun kerak.
 */
internal object ManifestIndex {
    const val ACTIVITY = 0
    const val SERVICE = 1
    const val RECEIVER = 2
    private const val NS = "http://schemas.android.com/apk/res/android"

    class Entry(val kind: Int, val cls: String, val actions: Set<String>, val categories: Set<String>)

    private val cache = ConcurrentHashMap<String, List<Entry>>()
    private val resCache = ConcurrentHashMap<String, Resources>()

    /** Virtual APK uchun `Resources` (faqat XML o'qish uchun). */
    fun resources(pkg: String): Resources? {
        resCache[pkg]?.let { return it }
        val apk = GuestPackages.apkPath(pkg) ?: return null
        return try {
            val am = AssetManager::class.java.getDeclaredConstructor().apply { isAccessible = true }.newInstance()
            val cookie = Refl.method(AssetManager::class.java, "addAssetPath", String::class.java).invoke(am, apk) as Int
            if (cookie == 0) return null
            @Suppress("DEPRECATION")
            val r = Resources(am, DisplayMetrics(), Configuration())
            resCache[pkg] = r
            r
        } catch (t: Throwable) {
            ELog.w("Resources ($pkg): ${t.message}")
            null
        }
    }

    fun entries(pkg: String): List<Entry> {
        cache[pkg]?.let { return it }
        val v = try {
            parse(pkg)
        } catch (t: Throwable) {
            ELog.w("manifest o'qilmadi ($pkg): ${t.message}")
            emptyList()
        }
        cache[pkg] = v
        return v
    }

    private fun parse(pkg: String): List<Entry> {
        val r = resources(pkg) ?: return emptyList()
        val p = r.assets.openXmlResourceParser("AndroidManifest.xml")
        val out = ArrayList<Entry>()
        var pkgName = pkg
        var kind = -1
        var cls = ""
        var inFilter = false
        var actions = HashSet<String>()
        var cats = HashSet<String>()
        fun full(n: String) = if (n.startsWith(".")) pkgName + n else if (!n.contains('.')) "$pkgName.$n" else n
        var ev = p.eventType
        while (ev != XmlPullParser.END_DOCUMENT) {
            if (ev == XmlPullParser.START_TAG) {
                when (p.name) {
                    "manifest" -> pkgName = p.getAttributeValue(null, "package") ?: pkg
                    "activity", "activity-alias" -> { kind = ACTIVITY; cls = full(p.getAttributeValue(NS, "name") ?: "") }
                    "service" -> { kind = SERVICE; cls = full(p.getAttributeValue(NS, "name") ?: "") }
                    "receiver" -> { kind = RECEIVER; cls = full(p.getAttributeValue(NS, "name") ?: "") }
                    "intent-filter" -> if (kind >= 0) { inFilter = true; actions = HashSet(); cats = HashSet() }
                    "action" -> if (inFilter) p.getAttributeValue(NS, "name")?.let { actions.add(it) }
                    "category" -> if (inFilter) p.getAttributeValue(NS, "name")?.let { cats.add(it) }
                }
            } else if (ev == XmlPullParser.END_TAG) {
                when (p.name) {
                    "intent-filter" -> if (inFilter) {
                        out.add(Entry(kind, cls, actions, cats))
                        inFilter = false
                    }
                    "activity", "activity-alias", "service", "receiver" -> kind = -1
                }
            }
            ev = p.next()
        }
        p.close()
        ELog.i("manifest indeksi: $pkg -> ${out.size} ta filter")
        return out
    }

    /** Intent'ga mos komponent sinfi (action + kategoriyalar bo'yicha) yoki null. */
    fun find(pkg: String, kind: Int, intent: Intent): String? {
        val action = intent.action ?: return null
        val cats = intent.categories ?: emptySet<String>()
        return entries(pkg).firstOrNull { it.kind == kind && action in it.actions && it.categories.containsAll(cats) }?.cls
    }
}
