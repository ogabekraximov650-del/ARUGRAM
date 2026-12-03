package uz.arumedia.app

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

enum class Kind(val title: String) {
    Home("Bosh sahifa"), Search("Qidiruv"), Reels("Reels"), Settings("Sozlamalar"), Profile("Profil")
}

private const val D_HOME = "M10 20v-6h4v6h5v-8h3L12 3 2 12h3v8z"

private val Graphite = Color(0xFF2A2A2E)
private val GraphiteTop = Color(0xFF4A4A50)
private val GraphiteBottom = Color(0xFF17171A)

private fun hsvOf(c: Color): FloatArray {
    val h = FloatArray(3)
    android.graphics.Color.colorToHSV(android.graphics.Color.argb(255, (c.red * 255).toInt(), (c.green * 255).toInt(), (c.blue * 255).toInt()), h)
    return h
}

private fun fromHsv(h: Float, s: Float, v: Float): Color =
    Color(android.graphics.Color.HSVToColor(floatArrayOf(h, s.coerceIn(0f, 1f), v.coerceIn(0f, 1f))))

/** Tanlangan rangdan 3D tugmaning yuqori (yorug') va pastki (qorong'i) ranglarini hisoblaydi. */
private data class Pal(val top: Color, val bottom: Color, val flat: Color, val fg: Color)

private fun palette(base: Color?): Pal {
    if (base == null) return Pal(GraphiteTop, GraphiteBottom, Graphite, Color.White)
    val hsv = hsvOf(base)
    val top = fromHsv(hsv[0], hsv[1] * 0.75f, hsv[2] + 0.14f)
    val bottom = fromHsv(hsv[0], hsv[1] + 0.05f, hsv[2] * 0.72f)
    val fg = if (base.luminance() > 0.45f) Color(0xFF111111) else Color.White
    return Pal(top, bottom, base, fg)
}

/** Bitta tugma: uslub (3D / tekis / kontur) va rang bo'yicha chiziladi. `selected` faqat profil rasmi halqasiga ta'sir qilmaydi. */
@Composable
fun Tile(kind: Kind, style: Int, base: Color?, size: Dp, modifier: Modifier = Modifier) {
    val pal = remember(base) { palette(base) }
    val shape = RoundedCornerShape(size * 0.3f)
    val lineColor = (base ?: Color.White).let { if (it.luminance() < 0.12f) Color(0xFFBDBDC4) else it }
    val glyphColor = if (style == 2) lineColor else pal.fg
    val cut = when (style) { 0 -> pal.bottom; 1 -> pal.flat; else -> Color.Black }

    val bg: Modifier = when (style) {
        0 -> Modifier
            .shadow(size * 0.17f, shape, ambientColor = Color.Black, spotColor = Color.Black)
            .clip(shape)
            .background(Brush.verticalGradient(listOf(pal.top, pal.bottom)))
            .border(1.dp, Brush.verticalGradient(listOf(Color.White.copy(alpha = 0.5f), Color.White.copy(alpha = 0.06f), Color.Black.copy(alpha = 0.35f))), shape)
        1 -> Modifier.clip(shape).background(pal.flat)
        else -> Modifier.clip(shape).border(2.5.dp, lineColor, shape)
    }
    Box(modifier.size(size).then(bg), contentAlignment = Alignment.Center) {
        if (style == 0) {
            Box(
                Modifier
                    .align(Alignment.TopCenter)
                    .padding(horizontal = size * 0.05f, vertical = size * 0.035f)
                    .fillMaxWidth()
                    .height(size * 0.45f)
                    .clip(RoundedCornerShape(size * 0.25f, size * 0.25f, size * 0.2f, size * 0.2f))
                    .background(Brush.verticalGradient(listOf(Color.White.copy(alpha = 0.34f), Color.White.copy(alpha = 0.03f)))),
            )
        }
        if (kind == Kind.Profile) Avatar(size * 0.68f, glyphColor, style == 0)
        else GlyphView(kind, size * 0.62f, glyphColor, cut, style == 0)
    }
}

@Composable
private fun GlyphView(kind: Kind, size: Dp, color: Color, cut: Color, shadow: Boolean) {
    val home = remember { PathParser().parsePathString(D_HOME).toPath() }
    Canvas(Modifier.size(size)) {
        val k = this.size.width / 24f
        if (shadow) glyph(kind, home, k, Color.Black.copy(alpha = 0.40f), 1.2f * k, cut)
        glyph(kind, home, k, color, 0f, cut)
    }
}

/** Belgini qo'lda chizadi (yoylar bilan murakkab yo'l o'rniga: har qurilmada bir xil chiqadi). `dy` — soya uchun pastga siljish. */
private fun DrawScope.glyph(kind: Kind, home: Path, k: Float, color: Color, dy: Float, cut: Color) {
    when (kind) {
        Kind.Home -> withTransform({ translate(0f, dy); scale(k, k, Offset.Zero) }) { drawPath(home, color) }
        Kind.Search -> {
            drawCircle(color, radius = 6f * k, center = Offset(10f * k, 10f * k + dy), style = Stroke(width = 2.7f * k))
            drawLine(color, Offset(14.8f * k, 14.8f * k + dy), Offset(20.6f * k, 20.6f * k + dy), strokeWidth = 3.2f * k, cap = StrokeCap.Round)
        }
        Kind.Reels -> {
            val tl = Offset(4.2f * k, 0.8f * k + dy)
            drawRoundRect(color, tl, Size(15.6f * k, 22.4f * k), CornerRadius(4.2f * k))
            if (dy == 0f) {
                val p = Path().apply { moveTo(9.2f * k, 7.4f * k); lineTo(9.2f * k, 16.6f * k); lineTo(16.6f * k, 12f * k); close() }
                drawPath(p, cut)
            }
        }
        Kind.Settings -> {
            val c = Offset(12f * k, 12f * k + dy)
            drawCircle(color, radius = 5.3f * k, center = c, style = Stroke(width = 4.2f * k))
            for (i in 0 until 8) rotate(i * 45f, c) {
                drawRoundRect(color, Offset(c.x - 1.9f * k, c.y - 10.2f * k), Size(3.8f * k, 4.2f * k), CornerRadius(0.7f * k))
            }
        }
        Kind.Profile -> {}
    }
}

/** Profil rasmi (hozircha namuna siluet; Google rasmi ulanganda almashadi), atrofida halqa. */
@Composable
private fun Avatar(size: Dp, ring: Color, shadow: Boolean) {
    Box(
        Modifier
            .size(size)
            .let { if (shadow) it.shadow(3.dp, CircleShape) else it }
            .clip(CircleShape)
            .background(Brush.verticalGradient(listOf(Color(0xFF2A2A2E), Color(0xFF0A0A0C))))
            .border(2.5.dp, ring, CircleShape),
    ) {
        Canvas(Modifier.size(size)) {
            val w = this.size.width
            drawCircle(Color(0xFFE8E8EA), radius = w * 0.17f, center = Offset(w / 2, w * 0.38f))
            drawOval(Color(0xFFE8E8EA), topLeft = Offset(w * 0.16f, w * 0.62f), size = Size(w * 0.68f, w * 0.6f))
        }
    }
}
