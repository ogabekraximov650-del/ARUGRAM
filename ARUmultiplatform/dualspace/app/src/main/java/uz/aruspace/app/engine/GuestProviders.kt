package uz.aruspace.app.engine

import android.app.Application
import android.content.Context

/** Virtual ilovaning `ContentProvider`larini xuddi `handleBindApplication` kabi shu jarayonda o'rnatadi. */
internal object GuestProviders {
    private val done = HashSet<String>()

    @Synchronized
    fun install(app: Application, pkg: String) {
        if (!done.add(pkg)) return
        try {
            val providers = GuestPackages.info(pkg)?.pi?.providers?.filter { it.enabled } ?: return
            if (providers.isEmpty()) return
            val at = Refl.method(Refl.cls("android.app.ActivityThread"), "currentActivityThread").invoke(null) ?: return
            Refl.method(at.javaClass, "installContentProviders", Context::class.java, List::class.java)
                .invoke(at, app, ArrayList(providers.sortedByDescending { it.initOrder }))
            ELog.i("provayderlar o'rnatildi ($pkg): ${providers.size} ta")
        } catch (t: Throwable) {
            ELog.e("provayderlarni o'rnatib bo'lmadi ($pkg)", t)
        }
    }
}
