package uz.arumedia.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FeedParseTest {
    @Test
    fun rustJavobiOqiladi() {
        val text = """{"items":[{"id":"v1","title":"Sarlavha","channel":"Kanal","views_text":"1,2 mln",
            "duration_text":"12:34","age_text":"2 soat oldin","hue":20,"kind":0,"yangi_maydon":1}]}"""
        val list = parseFeed(text) ?: error("o'qilmadi")
        assertEquals(1, list.size)
        assertEquals("1,2 mln", list[0].viewsText)
        assertEquals("12:34", list[0].durationText)
        assertEquals(20, list[0].hue)
    }

    @Test
    fun buzuqMatnBoshRoyxat() {
        assertNull(parseFeed(""))
        assertNull(parseFeed("{xato"))
        assertNull(parseFeed("""{"error":"x","code":401}"""))
        assertTrue(parseFeed("""{"items":[]}""")?.isEmpty() == true)
    }
}
