package uz.aruspace.app.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Rust yadrosi yaratgan haqiqiy JSON (`golden_*.json`, ularni `cargo test golden` tekshiradi) Kotlin modellariga
 * to'g'ri o'qilishini sinaydi. Rust tomoni o'zgarsa, shu testlar ham yiqiladi.
 */
class DsJsonTest {
    private fun res(name: String): String =
        requireNotNull(javaClass.classLoader?.getResource(name)) { "$name topilmadi" }.readText()

    @Test
    fun ornatilganPaketJsonOqiladi() {
        val r = DsJson.decode<InstalledPackage>(res("golden_install.json"))
        assertTrue("natija: $r", r is DsResult.Ok)
        val p = (r as DsResult.Ok).value
        assertEquals("com.example.app", p.packageName)
        assertEquals(7L, p.versionCode)
        assertEquals("1.0", p.versionName)
        assertEquals(21L, p.minSdk)
        assertEquals(34L, p.targetSdk)
        assertEquals("armeabi-v7a", p.abi)
        assertEquals(listOf("armeabi-v7a", "arm64-v8a", "x86"), p.availableAbis)
        assertEquals(listOf("libnative.so", "libother.so"), p.nativeLibs)
        assertEquals("com.example.app.Main", p.launcherActivity)
        assertEquals("com.example.app.App", p.applicationClass)
        assertEquals(listOf("android.permission.INTERNET"), p.permissions)
        assertEquals(1, p.components)
        assertEquals(40, p.certSha1?.length)
        assertEquals(64, p.certSha256?.length)
    }

    @Test
    fun apkTahlilJsonOqiladi() {
        val r = DsJson.decode<ApkInfo>(res("golden_parse_apk.json"))
        assertTrue("natija: $r", r is DsResult.Ok)
        val i = (r as DsResult.Ok).value
        assertEquals("com.example.app", i.manifest.packageName)
        assertEquals(7L, i.manifest.versionCode)
        assertEquals(3, i.availableAbis.size)
        assertEquals(1, i.certs.size)
        assertEquals("v1", i.certs[0].source)
        val launcher = i.manifest.components.single()
        assertEquals("activity", launcher.kind)
        assertTrue(launcher.launcher)
        assertNull(launcher.authorities)
        assertEquals("com.example.app.App", i.manifest.applicationClass)
    }

    @Test
    fun xatoJavobiXabarBeradi() {
        val r = DsJson.decode<InstalledPackage>(res("golden_error.json"))
        assertEquals(DsResult.Err("sinov xatosi"), r)
        assertEquals(DsResult.Err("sinov xatosi"), DsJson.unit(res("golden_error.json")))
    }

    @Test
    fun boshJavobVaYomonMatnYiqitmaydi() {
        assertTrue(DsJson.decode<InstalledPackage>("") is DsResult.Err)
        assertTrue(DsJson.decode<InstalledPackage>("bu json emas") is DsResult.Err)
        assertTrue(DsJson.decode<InstalledPackage>("[]") is DsResult.Err)
        assertTrue(DsJson.decode<InstalledPackage>("""{"ok":true,"data":{"x":1}}""") is DsResult.Err)
    }

    @Test
    fun nomalumMaydonlarEtiborsizQoldiriladi() {
        val text = """{"ok":true,"data":{"package":"a.b","kelajak_maydoni":123}}"""
        val r = DsJson.decode<InstalledPackage>(text)
        assertEquals("a.b", (r as DsResult.Ok).value.packageName)
    }

    @Test
    fun royxatVaBoshJavob() {
        val r = DsJson.decode<List<InstalledPackage>>("""{"ok":true,"data":[]}""")
        assertEquals(DsResult.Ok(emptyList<InstalledPackage>()), r)
        assertEquals(DsResult.Ok(Unit), DsJson.unit("""{"ok":true,"data":null}"""))
    }
}
