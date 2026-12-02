package uz.arumedia.app

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.dp

/** ARUMEDIATV bilan BIR XIL palitra: qora fon, kulrang kartalar, bitta apelsin urg'u. */
object Palette {
    val Bg = Color(0xFF0A0A0C)
    val Surface = Color(0xFF101012)
    val Card = Color(0xFF151517)
    val CardAlt = Color(0xFF1B1B1E)
    val Accent = Color(0xFFC2410C)
    val Accent2 = Color(0xFFE2620F)
    val Text = Color(0xFFF2F2F3)
    val Muted = Color(0xFF9A9AA0)
    val Ink = Color(0xFF0A0A0C)
    val Border = Color(0x0FFFFFFF)
    val BorderBright = Color(0x1AFFFFFF)
}

/** Karta qatlami (ARUMEDIATV uslubi): to'q kulrang fon va ingichka chegara. Video ustida tint/border aniq beriladi. */
fun Modifier.glass(
    shape: Shape,
    tint: Color = Palette.Card,
    border: Color = Palette.BorderBright,
): Modifier = this.clip(shape).background(tint).border(1.dp, border, shape)

/** Fon: ARUMEDIATV kabi tekis qora (nurlarsiz). */
@Composable
fun AuroraBackground(modifier: Modifier = Modifier.fillMaxSize()) {
    Box(modifier.background(Palette.Bg))
}

/** Muqova o'rniga: rang (hue) asosidagi gradient va yumshoq shakllar. Rasm manbai ulanganda almashadi. */
@Composable
fun Thumb(hue: Int, modifier: Modifier = Modifier) {
    Box(
        modifier.drawBehind {
            val h = (hue % 360).toFloat()
            val c1 = Color.hsv(h, 0.65f, 0.58f)
            val c2 = Color.hsv((h + 50f) % 360f, 0.70f, 0.24f)
            drawRect(Brush.linearGradient(listOf(c1, c2), start = Offset.Zero, end = Offset(size.width, size.height)))
            drawCircle(
                Color.hsv((h + 30f) % 360f, 0.50f, 0.90f).copy(alpha = 0.35f),
                radius = size.minDimension * 0.45f,
                center = Offset(size.width * 0.75f, size.height * 0.30f),
            )
            drawCircle(
                Color.White.copy(alpha = 0.10f),
                radius = size.minDimension * 0.30f,
                center = Offset(size.width * 0.20f, size.height * 0.80f),
            )
        },
    )
}
