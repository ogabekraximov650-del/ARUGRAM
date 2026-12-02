package uz.arumedia.app

import javax.crypto.Cipher
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class ChunksTest {
    @Test
    fun bolaklarSoni() {
        assertEquals(1L, Chunks.count(1))
        assertEquals(1L, Chunks.count(Chunks.SIZE))
        assertEquals(2L, Chunks.count(Chunks.SIZE + 1))
        assertEquals(5L, Chunks.length(Chunks.SIZE + 5, 1))
        assertEquals(0L, Chunks.SIZE % 16)
    }

    @Test
    fun hisoblagichBoshi() {
        assertArrayEquals(ByteArray(16), Chunks.ctrIv(0))
        assertEquals(1.toByte(), Chunks.ctrIv(16)[15])
        // 18 MiB / 16 = 0x120000
        val iv = Chunks.ctrIv(Chunks.SIZE)
        assertEquals(0x12.toByte(), iv[13])
        assertEquals(0.toByte(), iv[14])
        assertEquals(0.toByte(), iv[15])
    }

    @Test
    fun muqovaHisoblagichiVideoniktidanUzoq() {
        // Eng katta fayl ham COVER_OFFSET gacha yetmaydi: bir kalit bilan hisoblagich ikki marta ishlatilmaydi.
        assertEquals(true, Chunks.COVER_OFFSET > Chunks.MAX_FILE * 2)
        assertEquals(0L, Chunks.COVER_OFFSET % 16)
    }

    /** Bo'laklab (har biri o'z IV si bilan) shifrlash BUTUN faylni bir martada shifrlashga teng bo'lishi shart. */
    @Test
    fun bolaklabShifrButunFayligaTeng() {
        val key = SecretKeySpec(ByteArray(16) { (it * 7 + 3).toByte() }, "AES")
        val data = ByteArray(1000) { (it * 31).toByte() }
        val whole = Cipher.getInstance("AES/CTR/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key, IvParameterSpec(ByteArray(16))) }.doFinal(data)
        val chunk = 144L // 16 ga karrali kichik bo'lak
        val out = ByteArray(data.size)
        var i = 0L
        while (i < Chunks.count(data.size.toLong(), chunk)) {
            val off = (i * chunk).toInt()
            val len = Chunks.length(data.size.toLong(), i, chunk).toInt()
            val part = data.copyOfRange(off, off + len)
            val c = Cipher.getInstance("AES/CTR/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key, IvParameterSpec(Chunks.ctrIv(i * chunk))) }
            c.update(part, 0, len, part)
            part.copyInto(out, off)
            i++
        }
        assertArrayEquals(whole, out)
    }
}
