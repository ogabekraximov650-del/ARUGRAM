package uz.arumedia.app

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

enum class Glyph { Home, Reels, User, Search, Bell, Heart, Chat, Send, Bookmark, Dots, Plus, Grid, Menu, Play }

/** Barcha belgilar shu yerda chiziladi (tashqi belgilar kutubxonasi yo'q): 24x24 katakda. */
@Composable
fun GlyphIcon(glyph: Glyph, tint: Color, size: Dp = 28.dp, modifier: Modifier = Modifier, filled: Boolean = false) {
    Canvas(modifier.size(size)) { drawGlyph(glyph, tint, filled) }
}

private fun DrawScope.drawGlyph(g: Glyph, c: Color, filled: Boolean) {
    val s = size.minDimension / 24f
    val st = Stroke(width = 2.2f * s, cap = StrokeCap.Round, join = StrokeJoin.Round)
    fun p(x: Float, y: Float) = Offset(x * s, y * s)
    fun poly(vararg pts: Pair<Float, Float>, close: Boolean = false, fill: Boolean = false) {
        val path = Path()
        pts.forEachIndexed { i, (x, y) -> if (i == 0) path.moveTo(x * s, y * s) else path.lineTo(x * s, y * s) }
        if (close) path.close()
        if (fill) drawPath(path, c) else drawPath(path, c, style = st)
    }
    when (g) {
        Glyph.Home -> {
            poly(3f to 11f, 12f to 3f, 21f to 11f)
            poly(5f to 10f, 5f to 20f, 19f to 20f, 19f to 10f)
            poly(10f to 20f, 10f to 14f, 14f to 14f, 14f to 20f)
        }
        Glyph.Reels -> {
            drawRoundRect(c, p(3f, 3f), Size(18f * s, 18f * s), CornerRadius(6f * s), style = st)
            poly(10f to 8f, 10f to 16f, 16f to 12f, close = true, fill = true)
        }
        Glyph.User -> {
            drawCircle(c, 4.5f * s, p(12f, 8f), style = st)
            drawArc(c, 180f, 180f, false, p(4f, 13f), Size(16f * s, 16f * s), style = st)
        }
        Glyph.Search -> {
            drawCircle(c, 6.5f * s, p(11f, 11f), style = st)
            drawLine(c, p(16f, 16f), p(21f, 21f), 2.2f * s, StrokeCap.Round)
        }
        Glyph.Bell -> {
            drawArc(c, 180f, 180f, false, p(6f, 4f), Size(12f * s, 12f * s), style = st)
            poly(6f to 10f, 6f to 16f)
            poly(18f to 10f, 18f to 16f)
            poly(4f to 17f, 20f to 17f)
            drawCircle(c, 1.6f * s, p(12f, 20.5f))
        }
        Glyph.Heart -> {
            val path = Path().apply {
                moveTo(12f * s, 20f * s)
                cubicTo(4f * s, 14f * s, 3f * s, 8f * s, 7f * s, 6f * s)
                cubicTo(9.5f * s, 4.8f * s, 11.3f * s, 5.8f * s, 12f * s, 7.5f * s)
                cubicTo(12.7f * s, 5.8f * s, 14.5f * s, 4.8f * s, 17f * s, 6f * s)
                cubicTo(21f * s, 8f * s, 20f * s, 14f * s, 12f * s, 20f * s)
                close()
            }
            if (filled) drawPath(path, c) else drawPath(path, c, style = st)
        }
        Glyph.Chat -> {
            drawRoundRect(c, p(3f, 4f), Size(18f * s, 13f * s), CornerRadius(6f * s), style = st)
            poly(8f to 17f, 7f to 21f, 12f to 17f)
        }
        Glyph.Send -> {
            poly(3f to 11f, 21f to 3f, 14f to 21f, 11f to 13f, close = true)
            poly(11f to 13f, 21f to 3f)
        }
        Glyph.Bookmark -> poly(6f to 3f, 18f to 3f, 18f to 21f, 12f to 16f, 6f to 21f, close = true)
        Glyph.Dots -> {
            drawCircle(c, 1.8f * s, p(12f, 5f))
            drawCircle(c, 1.8f * s, p(12f, 12f))
            drawCircle(c, 1.8f * s, p(12f, 19f))
        }
        Glyph.Plus -> {
            poly(5f to 12f, 19f to 12f)
            poly(12f to 5f, 12f to 19f)
        }
        Glyph.Grid -> {
            for (x in listOf(3f, 13f)) for (y in listOf(3f, 13f)) {
                drawRoundRect(c, p(x, y), Size(8f * s, 8f * s), CornerRadius(2.5f * s), style = st)
            }
        }
        Glyph.Menu -> {
            poly(4f to 7f, 20f to 7f)
            poly(4f to 12f, 20f to 12f)
            poly(4f to 17f, 20f to 17f)
        }
        Glyph.Play -> poly(7f to 4f, 7f to 20f, 20f to 12f, close = true, fill = true)
    }
}
