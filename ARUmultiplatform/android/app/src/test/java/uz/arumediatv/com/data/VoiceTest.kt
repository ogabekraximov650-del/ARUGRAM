package uz.arumediatv.com.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * Ovoz (tarjima): `Voice.urlFor` / `qualities` — server `voices` massividan kelgan qism.
 *
 * Server hech narsa ko'chirmaydi: har ovozda o'z `epizod_id`, o'z sifatlari va o'z
 * introlari bo'ladi. Shu sabab sifat tanlash qoidasi `Episode` bilan bir xil bo'lishi
 * kerak (`QUALITIES` tartibi: 1080p -> 360p).
 */
class VoiceTest {
    private fun voice(urls: Map<String, String>) = Voice(
        animeId = 5,
        seasonId = 1,
        epizodId = 77,
        trId = 2,
        trName = "Boshqa tarjima",
        trPhoto = "",
        free = true,
        urls = urls,
        sizes = emptyMap(),
        intro = emptyList(),
    )

    @Test
    fun sifatlarYuqoridanPastgaTartiblanadi() {
        val v = voice(mapOf("720p" to "b.mp4", "1080p" to "a.mp4"))
        assertEquals(listOf("1080p", "720p"), v.qualities)
        assertEquals("1080p", v.highestQuality)
    }

    @Test
    fun tanlanganSifatYoQBolsaEngYuqorisiOlinadi() {
        val v = voice(mapOf("480p" to "c.mp4"))
        assertEquals("c.mp4", v.urlFor(null))
        assertEquals("c.mp4", v.urlFor("1080p"))
        assertEquals("c.mp4", v.urlFor("480p"))
    }

    @Test
    fun videoYoqOlsaBoshSatr() {
        val v = voice(emptyMap())
        assertNull(v.highestQuality)
        assertEquals("", v.urlFor(null))
    }
}
