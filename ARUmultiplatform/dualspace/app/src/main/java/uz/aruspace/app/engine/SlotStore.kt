package uz.aruspace.app.engine

import java.io.File

/**
 * Har bir virtual ilovaga bitta "slot" (stub jarayon `:p<N>`) biriktiradi. Holat FAYLDA saqlanadi —
 * shuning uchun UI jarayoni ham, ilova jarayonlari ham bir xil natijani ko'radi (SharedPreferences jarayonlararo ishonchsiz).
 */
class SlotStore(private val dir: File, private val slots: Int = Engine.SLOTS) {
    init {
        dir.mkdirs()
    }

    private fun file(pkg: String) = File(dir, pkg)

    /** Paket uchun slot (yo'q bo'lsa birinchi bo'sh slot; hammasi band bo'lsa — paket nomidan hisoblanadi). */
    @Synchronized
    fun slotFor(pkg: String): Int {
        file(pkg).takeIf { it.exists() }?.readText()?.trim()?.toIntOrNull()?.let { if (it in 0 until slots) return it }
        val used = dir.listFiles().orEmpty().mapNotNull { it.readText().trim().toIntOrNull() }.toSet()
        val free = (0 until slots).firstOrNull { it !in used } ?: (Math.floorMod(pkg.hashCode(), slots))
        val tmp = File(dir, "$pkg.tmp")
        tmp.writeText(free.toString())
        tmp.renameTo(file(pkg))
        return free
    }

    @Synchronized
    fun release(pkg: String) {
        file(pkg).delete()
    }

    fun assigned(): Map<String, Int> =
        dir.listFiles().orEmpty()
            .filter { !it.name.endsWith(".tmp") }
            .mapNotNull { f -> f.readText().trim().toIntOrNull()?.let { f.name to it } }
            .toMap()
}
