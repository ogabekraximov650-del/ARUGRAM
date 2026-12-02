package uz.arumedia.app

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/** Pastki suzuvchi "shisha tabletka": faqat 3 ta belgi (bosh sahifa, reels, profil), yozuvsiz. */
@Composable
fun FloatingNavBar(selected: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
    val items = listOf(Glyph.Home, Glyph.Reels, Glyph.User)
    val shape = RoundedCornerShape(32.dp)
    Row(
        modifier
            .width(210.dp)
            .height(64.dp)
            .shadow(16.dp, shape, ambientColor = Color.Black, spotColor = Color.Black)
            .glass(shape, tint = Color(0xB3201C2A), border = Color.White.copy(alpha = 0.24f)),
        horizontalArrangement = Arrangement.SpaceEvenly,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        items.forEachIndexed { i, g ->
            val on = i == selected
            val bg by animateColorAsState(if (on) Color.White.copy(alpha = 0.94f) else Color.Transparent, label = "navBg")
            val fg by animateColorAsState(if (on) Palette.Ink else Color(0xFFE1E1EC), label = "navFg")
            Box(
                Modifier
                    .padding(vertical = 0.dp)
                    .size(50.dp)
                    .background(bg, CircleShape)
                    .clickable(remember { MutableInteractionSource() }, indication = null) { onSelect(i) },
                contentAlignment = Alignment.Center,
            ) {
                GlyphIcon(g, fg, size = 22.dp)
            }
        }
    }
}
