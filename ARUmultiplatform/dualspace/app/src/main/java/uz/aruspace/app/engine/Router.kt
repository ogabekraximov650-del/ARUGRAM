package uz.aruspace.app.engine

import android.content.ComponentName
import android.content.Intent
import java.io.File

/** Virtual komponentlarga yo'nalgan Intent'larni stub activity/servislarga o'giradi. */
internal object Router {
    class Target(val pkg: String, val cls: String)

    private fun slotOf(pkg: String) = SlotStore(File(Engine.root(GuestProcess.app), "slots")).slotFor(pkg)

    fun resolve(intent: Intent, kind: Int): Target? {
        val cn = intent.component
        if (cn != null) return if (GuestPackages.exists(cn.packageName)) Target(cn.packageName, cn.className) else null
        val pkg = intent.`package`
        if (pkg != null) {
            if (!GuestPackages.exists(pkg)) return null
            val cls = ManifestIndex.find(pkg, kind, intent) ?: return null
            return Target(pkg, cls)
        }
        val action = intent.action ?: return null
        if (action.startsWith("android.")) return null
        for (p in GuestPackages.installed()) {
            ManifestIndex.find(p, kind, intent)?.let { return Target(p, it) }
        }
        return null
    }

    private fun real(intent: Intent, t: Target): Intent = Intent(intent).setComponent(ComponentName(t.pkg, t.cls))

    fun activityStub(intent: Intent): Intent? {
        val t = resolve(intent, ManifestIndex.ACTIVITY) ?: return null
        val host = GuestProcess.hostPkg
        val slot = slotOf(t.pkg)
        val stub = Intent()
            .setComponent(ComponentName(host, Engine.stubClassName(host, slot)))
            .putExtra(Engine.EXTRA_INTENT, real(intent, t))
            .putExtra(Engine.EXTRA_PKG, t.pkg)
            .putExtra(Engine.EXTRA_ACTIVITY, t.cls)
        stub.flags = intent.flags
        if (slot != GuestProcess.slot) stub.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        return stub
    }

    fun serviceStub(intent: Intent): Intent? {
        val t = resolve(intent, ManifestIndex.SERVICE) ?: return null
        val host = GuestProcess.hostPkg
        val slot = slotOf(t.pkg)
        val k = ServiceStubs.allocate(t.pkg, t.cls, slot)
        val stub = Intent()
            .setComponent(ComponentName(host, ServiceStubs.stubClass(slot, k)))
            .putExtra(Engine.EXTRA_INTENT, real(intent, t))
            .putExtra(Engine.EXTRA_PKG, t.pkg)
            .putExtra(Engine.EXTRA_ACTIVITY, t.cls)
        // Tizim bog'lanishlarni filterEquals bo'yicha ajratadi: action'ni saqlab qolamiz (GMS action bilan API tanlaydi).
        stub.action = intent.action
        intent.categories?.forEach { stub.addCategory(it) }
        return stub
    }
}
