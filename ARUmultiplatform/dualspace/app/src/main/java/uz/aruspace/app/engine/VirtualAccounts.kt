package uz.aruspace.app.engine

import android.accounts.Account
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

/** Virtual akkauntlar ombori (`space/accounts.json`). Barcha jarayonlar bitta fayldan o'qiydi/yozadi. */
internal object VirtualAccounts {
    private fun file(): File = File(Engine.root(GuestProcess.app), "accounts.json")

    @Synchronized
    private fun load(): JSONArray =
        try {
            val f = file()
            if (f.exists()) JSONArray(f.readText()) else JSONArray()
        } catch (_: Throwable) {
            JSONArray()
        }

    @Synchronized
    private fun save(a: JSONArray) {
        val f = file()
        val tmp = File(f.parentFile, "accounts.json.tmp")
        tmp.writeText(a.toString())
        tmp.renameTo(f)
    }

    private fun indexOf(a: JSONArray, acc: Account): Int {
        for (i in 0 until a.length()) {
            val o = a.getJSONObject(i)
            if (o.optString("name") == acc.name && o.optString("type") == acc.type) return i
        }
        return -1
    }

    fun list(type: String?): List<Account> {
        val a = load()
        val out = ArrayList<Account>()
        for (i in 0 until a.length()) {
            val o = a.getJSONObject(i)
            if (type == null || o.optString("type") == type) out.add(Account(o.getString("name"), o.getString("type")))
        }
        return out
    }

    fun has(acc: Account): Boolean = indexOf(load(), acc) >= 0

    @Synchronized
    fun add(acc: Account, password: String?, userData: Map<String, String>): Boolean {
        val a = load()
        if (indexOf(a, acc) >= 0) return false
        val o = JSONObject().put("name", acc.name).put("type", acc.type)
        if (password != null) o.put("password", password)
        o.put("userdata", JSONObject(userData))
        o.put("tokens", JSONObject())
        a.put(o)
        save(a)
        ELog.i("virtual akkaunt qo'shildi: ${acc.type}")
        return true
    }

    @Synchronized
    fun remove(acc: Account): Boolean {
        val a = load()
        val i = indexOf(a, acc)
        if (i < 0) return false
        val n = JSONArray()
        for (j in 0 until a.length()) if (j != i) n.put(a.get(j))
        save(n)
        return true
    }

    @Synchronized
    private fun edit(acc: Account, block: (JSONObject) -> Unit) {
        val a = load()
        val i = indexOf(a, acc)
        if (i < 0) return
        block(a.getJSONObject(i))
        save(a)
    }

    private fun get(acc: Account): JSONObject? = load().let { a -> indexOf(a, acc).takeIf { it >= 0 }?.let { a.getJSONObject(it) } }

    fun password(acc: Account): String? = get(acc)?.optString("password")?.takeIf { it.isNotEmpty() }

    fun setPassword(acc: Account, p: String?) = edit(acc) { if (p == null) it.remove("password") else it.put("password", p) }

    fun userData(acc: Account, key: String): String? = get(acc)?.optJSONObject("userdata")?.optString(key)?.takeIf { it.isNotEmpty() }

    fun setUserData(acc: Account, key: String, v: String?) = edit(acc) {
        val u = it.optJSONObject("userdata") ?: JSONObject().also { n -> it.put("userdata", n) }
        if (v == null) u.remove(key) else u.put(key, v)
    }

    fun token(acc: Account, type: String): String? = get(acc)?.optJSONObject("tokens")?.optString(type)?.takeIf { it.isNotEmpty() }

    fun setToken(acc: Account, type: String, token: String?) = edit(acc) {
        val t = it.optJSONObject("tokens") ?: JSONObject().also { n -> it.put("tokens", n) }
        if (token == null) t.remove(type) else t.put(type, token)
    }

    @Synchronized
    fun invalidate(type: String, token: String) {
        val a = load()
        var changed = false
        for (i in 0 until a.length()) {
            val o = a.getJSONObject(i)
            if (o.optString("type") != type) continue
            val t = o.optJSONObject("tokens") ?: continue
            for (k in t.keys().asSequence().toList()) if (t.optString(k) == token) { t.remove(k); changed = true }
        }
        if (changed) save(a)
    }
}

/** Virtual paketlardagi akkaunt autentifikatorlari: hisob turi -> autentifikator servisi. */
internal object Authenticators {
    private var cache: Map<String, Router.Target>? = null

    @Synchronized
    fun find(type: String): Router.Target? {
        if (cache == null) cache = scan()
        return cache!![type]
    }

    fun types(): Set<String> = (synchronized(this) { if (cache == null) cache = scan(); cache!! }).keys

    @Synchronized
    fun reset() {
        cache = null
    }

    private fun scan(): Map<String, Router.Target> {
        val out = HashMap<String, Router.Target>()
        for (pkg in GuestPackages.installed()) {
            try {
                val services = GuestPackages.info(pkg)?.pi?.services ?: continue
                val res = ManifestIndex.resources(pkg) ?: continue
                val filtered = ManifestIndex.entries(pkg).filter { it.kind == ManifestIndex.SERVICE && "android.accounts.AccountAuthenticator" in it.actions }
                for (e in filtered) {
                    val si = services.firstOrNull { it.name == e.cls } ?: continue
                    val rid = si.metaData?.getInt("android.accounts.AccountAuthenticator", 0) ?: 0
                    if (rid == 0) continue
                    val p = res.getXml(rid)
                    var ev = p.eventType
                    while (ev != org.xmlpull.v1.XmlPullParser.END_DOCUMENT) {
                        if (ev == org.xmlpull.v1.XmlPullParser.START_TAG && p.name == "account-authenticator") {
                            p.getAttributeValue("http://schemas.android.com/apk/res/android", "accountType")?.let {
                                out[it] = Router.Target(pkg, e.cls)
                                ELog.i("autentifikator: $it -> $pkg/${e.cls}")
                            }
                        }
                        ev = p.next()
                    }
                    p.close()
                }
            } catch (t: Throwable) {
                ELog.w("autentifikator skaneri ($pkg): ${t.message}")
            }
        }
        return out
    }
}
