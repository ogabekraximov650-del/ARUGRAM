package uz.arumedia.app

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val CardBg = Color(0xFF131315)
private val Muted = Color(0xFF8D8D95)
private val Swatches = listOf(0xFFE2620F, 0xFFFF5A8A, 0xFFA85BE8, 0xFF3AA0F0, 0xFF30C9A0, 0xFFE0B341, 0xFFFFFFFF, 0xFF222226).map { Color(it) }
private val Rainbow = listOf(0xFFFF0000, 0xFFFFFF00, 0xFF00FF00, 0xFF00FFFF, 0xFF0000FF, 0xFFFF00FF, 0xFFFF0000).map { Color(it) }

@Composable
fun SettingsScreen(bottomInset: androidx.compose.ui.unit.Dp, modifier: Modifier = Modifier) {
    var open by remember { mutableIntStateOf(-1) }
    val style = UiPrefs.style.intValue
    Column(
        modifier.fillMaxSize().statusBarsPadding().verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, top = 14.dp, bottom = bottomInset),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Text("Ko'rinish", color = Color.White, fontSize = 22.sp, fontWeight = FontWeight.Medium, modifier = Modifier.fillMaxWidth(), textAlign = TextAlign.Center)

        Card("Belgilar uslubi") {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceAround) {
                listOf("3D (bo'rtib)", "Oddiy chizilgan", "Kontur").forEachIndexed { i, name ->
                    Column(
                        Modifier.clickable { UiPrefs.setStyle(i) },
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Tile(Kind.Home, i, UiPrefs.global.value, 54.dp)
                        Text(name, color = if (i == style) Color.White else Muted, fontSize = 12.sp, fontWeight = if (i == style) FontWeight.Bold else FontWeight.Normal)
                    }
                }
            }
        }

        Card("Umumiy rang") {
            ColorPicker(UiPrefs.global.value) { UiPrefs.setGlobal(it) }
        }

        Card("Har tugma uchun alohida") {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Kind.entries.forEachIndexed { i, kind ->
                    val c = UiPrefs.colorFor(i)
                    Row(
                        Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).clickable { open = if (open == i) -1 else i }.padding(vertical = 6.dp, horizontal = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        Tile(kind, style, c, 40.dp)
                        Text(kind.title, color = Color.White, fontSize = 15.sp, modifier = Modifier.weight(1f))
                        Box(Modifier.size(18.dp).clip(CircleShape).background(c ?: Color(0xFF4A4A50)).border(1.dp, Color(0x33FFFFFF), CircleShape))
                    }
                    if (open == i) Box(Modifier.padding(start = 4.dp, end = 4.dp, bottom = 10.dp)) { ColorPicker(UiPrefs.per[i]) { UiPrefs.setPer(i, it) } }
                }
            }
        }
    }
}

@Composable
private fun Card(title: String, content: @Composable () -> Unit) {
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(22.dp)).background(CardBg).padding(16.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(title.uppercase(), color = Muted, fontSize = 12.sp, letterSpacing = 1.sp)
        content()
    }
}

/** Tayyor ranglar + istalgan rang uchun slayder. `null` = standart (qora). */
@Composable
private fun ColorPicker(current: Color?, onPick: (Color?) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Swatches.forEach { c ->
                val on = current == c
                Box(
                    Modifier.size(32.dp).clip(CircleShape).background(c)
                        .border(if (on) 3.dp else 1.dp, if (on) Color.White else Color(0x33FFFFFF), CircleShape)
                        .clickable { onPick(c) },
                )
            }
        }
        HueSlider(current) { onPick(it) }
        Text(
            "Standart (qora)",
            color = if (current == null) Color.White else Muted,
            fontSize = 13.sp,
            modifier = Modifier.clip(RoundedCornerShape(10.dp)).clickable { onPick(null) }.padding(vertical = 4.dp, horizontal = 2.dp),
        )
    }
}

@Composable
private fun HueSlider(current: Color?, onPick: (Color) -> Unit) {
    var widthPx by remember { mutableFloatStateOf(1f) }
    var frac by remember { mutableFloatStateOf(0f) }
    val hsv = FloatArray(3)
    if (current != null) {
        android.graphics.Color.colorToHSV(android.graphics.Color.argb(255, (current.red * 255).toInt(), (current.green * 255).toInt(), (current.blue * 255).toInt()), hsv)
        frac = hsv[0] / 360f
    }
    fun pick(x: Float) {
        frac = (x / widthPx).coerceIn(0f, 1f)
        onPick(Color(android.graphics.Color.HSVToColor(floatArrayOf(frac * 359.9f, 0.85f, 0.95f))))
    }
    Box(
        Modifier.fillMaxWidth().height(28.dp)
            .onSizeChanged { widthPx = it.width.toFloat().coerceAtLeast(1f) }
            .pointerInput(Unit) { detectTapGestures { pick(it.x) } }
            .pointerInput(Unit) { detectDragGestures { change, _ -> pick(change.position.x) } },
        contentAlignment = Alignment.CenterStart,
    ) {
        Box(Modifier.fillMaxWidth().height(14.dp).clip(RoundedCornerShape(7.dp)).background(Brush.horizontalGradient(Rainbow)))
        if (current != null) {
            val dp = androidx.compose.ui.platform.LocalDensity.current.run { (frac * widthPx).toDp() }
            Box(Modifier.padding(start = (dp - 11.dp).coerceAtLeast(0.dp)).size(22.dp).clip(CircleShape).background(current).border(3.dp, Color.White, CircleShape))
        }
    }
}
