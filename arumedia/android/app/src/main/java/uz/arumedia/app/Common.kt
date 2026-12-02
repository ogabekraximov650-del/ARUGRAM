package uz.arumedia.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Kanal avatari: hue asosidagi doira va bosh harf. */
@Composable
fun Avatar(name: String, hue: Int, size: Dp, modifier: Modifier = Modifier) {
    Box(
        modifier.size(size).background(Color.hsv((hue % 360).toFloat(), 0.7f, 0.85f), CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        Text(name.take(1).uppercase(), color = Color.White, fontWeight = FontWeight.Bold, fontSize = (size.value * 0.42f).sp)
    }
}

/** Kichik shisha yorliq (davomiylik, teg). */
@Composable
fun Pill(text: String, modifier: Modifier = Modifier, fontSize: Int = 13, solid: Boolean = false) {
    val shape = RoundedCornerShape(50)
    Box(
        modifier
            .let { if (solid) it.background(Color.White, shape) else it.glass(shape, tint = Color.Black.copy(alpha = 0.35f), border = Color.White.copy(alpha = 0.30f)) }
            .padding(horizontal = 9.dp, vertical = 3.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = if (solid) Color(0xFF111111) else Color.White, fontSize = fontSize.sp, maxLines = 1, softWrap = false, fontWeight = if (solid) FontWeight.Bold else FontWeight.Medium)
    }
}

/** Yumaloq shisha tugma (qidiruv, bildirishnoma...). */
@Composable
fun GlassButton(glyph: Glyph, modifier: Modifier = Modifier, size: Dp = 56.dp, onClick: () -> Unit = {}) {
    Box(
        modifier.size(size).glass(CircleShape, tint = Color.White.copy(alpha = 0.16f)).clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        GlyphIcon(glyph, Palette.Text, size = 26.dp)
    }
}

@Composable
fun TitleRow(left: @Composable () -> Unit, right: @Composable () -> Unit, modifier: Modifier = Modifier) {
    Row(
        modifier.fillMaxWidth().padding(horizontal = 22.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = androidx.compose.foundation.layout.Arrangement.SpaceBetween,
    ) {
        left()
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(10.dp)) { right() }
    }
}
