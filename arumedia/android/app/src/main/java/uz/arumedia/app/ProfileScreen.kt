package uz.arumedia.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items as rowItems
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val PLAYLISTS = listOf("Eng sara" to 20, "Sayohat" to 210, "Kulgi" to 330)

/** Profil: chapda avatar, o'ngda ism va statistika; pleylistlar, belgili tablar va 3 ustunli plitkalar. */
@Composable
fun ProfileScreen(bottomInset: Dp, user: User, onUpload: () -> Unit, onLogout: () -> Unit, modifier: Modifier = Modifier) {
    val tiles = remember { Core.feed(Core.SHORT) + Core.feed(Core.SHORT).reversed() }
    var tab by rememberSaveable { mutableIntStateOf(0) }
    var menuOpen by remember { mutableStateOf(false) }

    LazyVerticalGrid(
        columns = GridCells.Fixed(3),
        modifier = modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 22.dp, end = 22.dp, bottom = bottomInset + 24.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            Column(Modifier.statusBarsPadding(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                    Text("@" + user.email.substringBefore('@').ifEmpty { "arumedia" }, color = Palette.Text, fontSize = 22.sp, fontWeight = FontWeight.Bold)
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) { GlassButton(Glyph.Plus, onClick = onUpload); GlassButton(Glyph.Menu, onClick = { menuOpen = !menuOpen }) }
                }
                if (menuOpen) {
                    Box(
                        Modifier.fillMaxWidth().glass(RoundedCornerShape(22.dp), tint = Color(0x8C140F1E)).clickable { menuOpen = false; onLogout() }.padding(18.dp),
                        contentAlignment = Alignment.CenterStart,
                    ) { Text("Chiqish", color = Color(0xFFFF8A8A), fontSize = 18.sp, fontWeight = FontWeight.Bold) }
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(128.dp).background(Brush.linearGradient(listOf(Palette.Accent, Palette.Accent2)), CircleShape).padding(4.dp)) {
                        Avatar(user.name.ifEmpty { user.email }, 25, 120.dp)
                    }
                    Column(Modifier.padding(start = 22.dp)) {
                        Text(user.name.ifEmpty { "ARUmedia" }, color = Palette.Text, fontSize = 26.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                        Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                            Stat("0", "video"); Stat("0", "obunachi"); Stat("0", "obuna")
                        }
                    }
                }
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(user.email, color = Palette.Muted, fontSize = 16.sp)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(
                        Modifier.weight(1f).height(50.dp).clip(RoundedCornerShape(25.dp)).background(Palette.Accent),
                        contentAlignment = Alignment.Center,
                    ) { Text("Tahrirlash", color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.Bold) }
                    GlassButton(Glyph.Send, size = 50.dp)
                }
                Text("Pleylistlar", color = Palette.Text, fontSize = 20.sp, fontWeight = FontWeight.Bold)
                LazyRow(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                    rowItems(PLAYLISTS) { (name, hue) ->
                        Box(Modifier.width(150.dp).height(92.dp).clip(RoundedCornerShape(22.dp))) {
                            Thumb(hue, Modifier.fillMaxSize())
                            Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0.4f to Color.Transparent, 1f to Color(0xAA08060E))))
                            Text(name, color = Palette.Text, fontSize = 14.sp, fontWeight = FontWeight.Bold, modifier = Modifier.align(Alignment.BottomStart).padding(12.dp))
                        }
                    }
                }
                // Faqat belgili tablar
                Row(Modifier.fillMaxWidth()) {
                    listOf(Glyph.Grid, Glyph.Reels, Glyph.Bookmark).forEachIndexed { i, g ->
                        val on = i == tab
                        Column(
                            Modifier.weight(1f).clickable { tab = i },
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            GlyphIcon(g, if (on) Palette.Text else Palette.Muted, 28.dp, Modifier.padding(vertical = 10.dp))
                            Box(Modifier.fillMaxWidth().height(3.dp).background(if (on) Palette.Text else Color.White.copy(alpha = 0.18f)))
                        }
                    }
                }
            }
        }
        items(tiles) { v ->
            Box(Modifier.fillMaxWidth().aspectRatio(0.62f).clip(RoundedCornerShape(18.dp))) {
                Thumb(v.hue, Modifier.fillMaxSize())
                Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0.6f to Color.Transparent, 1f to Color(0xB008060E))))
                Row(Modifier.align(Alignment.BottomStart).padding(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    GlyphIcon(Glyph.Play, Palette.Text, 12.dp)
                    Text(" ${v.viewsText}", color = Palette.Text, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

@Composable
private fun Stat(value: String, label: String) {
    Column {
        Text(value, color = Palette.Text, fontSize = 20.sp, fontWeight = FontWeight.Bold)
        Text(label, color = Palette.Muted, fontSize = 13.sp)
    }
}
