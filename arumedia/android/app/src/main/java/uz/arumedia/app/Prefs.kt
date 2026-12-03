package uz.arumedia.app

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb

/** Belgi ko'rinishi sozlamalari: uslub, umumiy rang va har tugma uchun alohida rang. Faqat telefon xotirasida saqlanadi. */
object UiPrefs {
    /** 0 = 3D (bo'rtib), 1 = oddiy chizilgan (tekis), 2 = kontur. */
    val style = mutableIntStateOf(0)
    /** null = standart (qora). */
    val global = mutableStateOf<Color?>(null)
    val per = mutableStateMapOf<Int, Color>()
    private var sp: SharedPreferences? = null

    fun init(c: Context) {
        val p = c.getSharedPreferences("ui", Context.MODE_PRIVATE)
        sp = p
        style.intValue = p.getInt("style", 0)
        global.value = if (p.contains("g")) Color(p.getInt("g", 0)) else null
        for (i in 0 until Kind.entries.size) if (p.contains("c$i")) per[i] = Color(p.getInt("c$i", 0))
    }

    fun colorFor(i: Int): Color? = per[i] ?: global.value

    fun setStyle(v: Int) {
        style.intValue = v
        sp?.edit()?.putInt("style", v)?.apply()
    }

    /** Umumiy rang tanlansa, alohida ranglar tozalanadi: hamma tugma bir xil bo'ladi. */
    fun setGlobal(c: Color?) {
        global.value = c
        per.clear()
        sp?.edit()?.apply {
            if (c == null) remove("g") else putInt("g", c.toArgb())
            for (i in 0 until Kind.entries.size) remove("c$i")
        }?.apply()
    }

    fun setPer(i: Int, c: Color?) {
        if (c == null) per.remove(i) else per[i] = c
        sp?.edit()?.apply { if (c == null) remove("c$i") else putInt("c$i", c.toArgb()) }?.apply()
    }
}
