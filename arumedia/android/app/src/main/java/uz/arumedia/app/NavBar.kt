package uz.arumedia.app

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp

private val PanelBg = Color(0xFF101012)
private val PanelBorder = Color(0x1AFFFFFF)

/** Pastki suzuvchi panel: 5 tugma. Tanlangani yorqin va biroz katta, qolganlari xira. */
@Composable
fun NavBar(selected: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(28.dp)
    val style = UiPrefs.style.intValue
    Row(
        modifier
            .fillMaxWidth()
            .shadow(16.dp, shape, ambientColor = Color.Black, spotColor = Color.Black)
            .background(PanelBg, shape)
            .border(1.dp, PanelBorder, shape)
            .padding(horizontal = 8.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.SpaceAround,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Kind.entries.forEachIndexed { i, kind ->
            val on = i == selected
            val a = animateFloatAsState(if (on) 1f else 0.55f, label = "a").value
            val s = animateFloatAsState(if (on) 1.08f else 1f, label = "s").value
            Tile(
                kind, style, UiPrefs.colorFor(i), 54.dp,
                Modifier
                    .graphicsLayer { alpha = a; scaleX = s; scaleY = s }
                    .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) { onSelect(i) },
            )
        }
    }
}
