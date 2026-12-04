package uz.aruspace.app.engine

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SlotStoreTest {
    private fun tmp(): File = File(System.getProperty("java.io.tmpdir"), "ds_slots_${System.nanoTime()}").apply { mkdirs() }

    @Test
    fun slotBarqarorVaBoshBoshBeriladi() {
        val s = SlotStore(tmp(), 4)
        val a = s.slotFor("a.app")
        val b = s.slotFor("b.app")
        assertNotEquals(a, b)
        assertEquals(a, s.slotFor("a.app"))
        assertEquals(b, s.slotFor("b.app"))
        assertEquals(mapOf("a.app" to a, "b.app" to b), s.assigned())
    }

    @Test
    fun boshatilganSlotQaytaBeriladi() {
        val s = SlotStore(tmp(), 2)
        val a = s.slotFor("a")
        s.slotFor("b")
        s.release("a")
        assertEquals(a, s.slotFor("c"))
    }

    @Test
    fun hammasiBandBolsaHamChegaradaQoladi() {
        val s = SlotStore(tmp(), 3)
        repeat(3) { s.slotFor("p$it") }
        val extra = s.slotFor("extra.app")
        assertTrue(extra in 0 until 3)
        assertEquals(extra, s.slotFor("extra.app"))
    }

    @Test
    fun jarayonNomidanSlot() {
        assertEquals(3, Engine.slotOf("uz.aruspace.app:p3"))
        assertEquals(12, Engine.slotOf("x:p12"))
        assertEquals(null, Engine.slotOf("uz.aruspace.app"))
        assertEquals(null, Engine.slotOf("uz.aruspace.app:remote"))
    }
}
