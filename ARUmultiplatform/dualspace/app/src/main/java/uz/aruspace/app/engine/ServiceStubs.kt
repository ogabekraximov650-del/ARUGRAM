package uz.aruspace.app.engine

import java.io.File

/**
 * Virtual servis <-> stub servis xaritasi. Har bir slotda `PER_SLOT` ta stub servis bor (`S<slot>x<k>`); virtual servis
 * birinchi so'ralganda bo'sh `k` ga biriktiriladi. Holat FAYLDA — barcha jarayonlar bir xil xaritani ko'radi.
 */
object ServiceStubs {
    const val PER_SLOT = 24
    private val NAME = Regex("""\.S(\d+)x(\d+)$""")

    fun stubClass(slot: Int, k: Int) = "uz.aruspace.app.engine.svc.S${slot}x$k"

    private fun dir(slot: Int): File = File(Engine.root(GuestProcess.app), "svc/$slot").apply { mkdirs() }

    @Synchronized
    fun allocate(pkg: String, cls: String, slot: Int): Int {
        val want = "$pkg/$cls"
        val d = dir(slot)
        var free = -1
        for (k in 0 until PER_SLOT) {
            val f = File(d, "$k")
            if (!f.exists()) {
                if (free < 0) free = k
                continue
            }
            if (f.readText() == want) return k
        }
        if (free >= 0) {
            File(d, "$free").writeText(want)
            return free
        }
        ELog.e("slot p$slot da stub servislar tugadi ($want)")
        return Math.floorMod(want.hashCode(), PER_SLOT)
    }

    /** Stub servis sinf nomidan (`...S3x5`) virtual (paket, sinf) ni topadi. */
    fun resolve(stubName: String): Pair<String, String>? {
        val m = NAME.find(stubName) ?: return null
        val slot = m.groupValues[1].toIntOrNull() ?: return null
        val k = m.groupValues[2].toIntOrNull() ?: return null
        val f = File(File(Engine.root(GuestProcess.app), "svc/$slot"), "$k")
        if (!f.exists()) return null
        val v = f.readText()
        val i = v.indexOf('/')
        if (i <= 0) return null
        return v.substring(0, i) to v.substring(i + 1)
    }
}
