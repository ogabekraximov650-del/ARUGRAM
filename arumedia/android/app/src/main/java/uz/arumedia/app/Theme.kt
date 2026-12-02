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

object Palette {
    val Bg = Color(0xFF0A0910)
    val Accent = Color(0xFFFF7030)
    val Accent2 = Color(0xFFFF3C78)
    val Text = Color(0xFFF6F6FA)
    val Muted = Color(0xFFBEBECD)
    val Ink = Color(0xFF14121A)
}

/** "Shisha" qatlam: yarim shaffof oq fon va ingichka yorug' chegara. */
fun Modifier.glass(
    shape: Shape,
    tint: Color = Color.White.copy(alpha = 0.14f),
    border: Color = Color.White.copy(alpha = 0.28f),
): Modifier = this.clip(shape).background(tint).border(1.dp, border, shape)

/** Aurora fon: to'q asos ustida to'rtta yumshoq rangli nur. */
@Composable
fun AuroraBackground(modifier: Modifier = Modifier.fillMaxSize()) {
    Box(
        modifier.drawBehind {
            drawRect(Palette.Bg)
            val w = size.width
            val h = size.height
            fun glow(cx: Float, cy: Float, r: Float, c: Color) = drawCircle(
                brush = Brush.radialGradient(listOf(c.copy(alpha = 0.55f), Color.Transparent), center = Offset(cx, cy), radius = r),
                radius = r,
                center = Offset(cx, cy),
            )
            glow(w * 0.12f, h * 0.08f, w * 0.9f, Color(0xFFFF5A3C))
            glow(w * 0.95f, h * 0.28f, w * 0.85f, Color(0xFF783CFF))
            glow(w * 0.30f, h * 0.60f, w * 0.80f, Color(0xFFFF3282))
            glow(w * 0.88f, h * 0.90f, w * 0.80f, Color(0xFF2878FF))
        },
    )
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
