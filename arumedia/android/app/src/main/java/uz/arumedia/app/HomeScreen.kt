package uz.arumedia.app

import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.clickable
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

private val CHIPS = listOf("Barchasi", "Anime", "Musiqa", "O'yin", "Kulgi")

@Composable
fun HomeScreen(bottomInset: androidx.compose.ui.unit.Dp, onPlay: (Video) -> Unit, modifier: Modifier = Modifier) {
    // Yangi video yuklangach lenta qayta olinadi.
    val upDone = UploadManager.state.collectAsStateWithLifecycle().value is UpState.Done
    val longsState by produceState<List<Video>?>(Feed.cached(Core.LONG), upDone) { Feed.load(Core.LONG)?.let { value = it } }
    val shortsState by produceState<List<Video>?>(Feed.cached(Core.SHORT), upDone) { Feed.load(Core.SHORT)?.let { value = it } }
    val longs = longsState.orEmpty()
    val shorts = shortsState.orEmpty()
    val rest = remember(longs) { longs.drop(1) }
    var chip by rememberSaveable { mutableIntStateOf(0) }

    LazyColumn(
        modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomInset + 24.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        item {
            Column(Modifier.statusBarsPadding(), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                TitleRow(
                    left = {
                        Row {
                            Text("ARU", color = Palette.Accent, fontSize = 32.sp, fontWeight = FontWeight.ExtraBold)
                            Text("media", color = Palette.Text, fontSize = 32.sp, fontWeight = FontWeight.ExtraBold)
                        }
                    },
                    right = { GlassButton(Glyph.Search); GlassButton(Glyph.Bell) },
                    modifier = Modifier.padding(top = 8.dp),
                )
                LazyRow(contentPadding = PaddingValues(horizontal = 22.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(CHIPS.size) { i ->
                        val on = i == chip
                        val shape = RoundedCornerShape(50)
                        Box(
                            Modifier
                                .height(40.dp)
                                .clip(shape)
                                .let { if (on) it.background(Palette.Accent, shape) else it.glass(shape) }
                                .clickable { chip = i }
                                .padding(horizontal = 18.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(CHIPS[i], color = if (on) Color.White else Palette.Text, fontSize = 16.sp, fontWeight = if (on) FontWeight.Bold else FontWeight.Medium)
                        }
                    }
                }
            }
        }
        if (longs.isEmpty() && shorts.isEmpty()) {
            item {
                Text(
                    if (longsState == null || shortsState == null) "Yuklanmoqda..." else "Hozircha video yo'q.\nProfildagi + tugmasi bilan birinchi videoni yuklang.",
                    color = Palette.Muted, fontSize = 16.sp, modifier = Modifier.fillMaxWidth().padding(horizontal = 32.dp, vertical = 48.dp),
                    textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                )
            }
        }
        longs.firstOrNull()?.let { item { VideoCard(it, onClick = { v -> onPlay(v) }) } }
        if (shorts.isNotEmpty()) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Row(Modifier.fillMaxWidth().padding(horizontal = 24.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                        Text("Qisqa videolar", color = Palette.Text, fontSize = 21.sp, fontWeight = FontWeight.Bold)
                        Text("Hammasi  ›", color = Palette.Muted, fontSize = 15.sp)
                    }
                    LazyRow(contentPadding = PaddingValues(horizontal = 18.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        items(shorts, key = { it.id }) { ShortCard(it, onClick = { v -> onPlay(v) }) }
                    }
                }
            }
        }
        items(rest, key = { it.id }, contentType = { "video" }) { VideoCard(it, onClick = { v -> onPlay(v) }) }
    }
}

/** To'liq kenglikdagi 16:9 karta: ma'lumotlar rasm ichidagi shisha panelda. */
@Composable
fun VideoCard(v: Video, onClick: (Video) -> Unit, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(32.dp)
    Box(modifier.padding(horizontal = 18.dp).fillMaxWidth().aspectRatio(16f / 9f).clip(shape).clickable { onClick(v) }) {
        VideoThumb(v, Modifier.fillMaxSize())
        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0.5f to Color.Transparent, 1f to Color(0xCC0A0A0C))))
        Pill(v.durationText, Modifier.align(Alignment.TopEnd).padding(16.dp), solid = false)
        Row(
            Modifier
                .align(Alignment.BottomCenter)
                .padding(10.dp)
                .fillMaxWidth()
                .glass(RoundedCornerShape(26.dp), tint = Color(0xE6151517), border = Color.White.copy(alpha = 0.22f))
                .padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Avatar(v.channel, v.hue, 44.dp)
            Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                Text(v.title, color = Palette.Text, fontSize = 17.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text("${v.channel}  ·  ${v.viewsText} ko'rish  ·  ${v.ageText}", color = Palette.Muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            GlyphIcon(Glyph.Dots, Palette.Text, 22.dp)
        }
    }
}

/** Vertikal qisqa video kartasi (gorizontal qatorda). */
@Composable
fun ShortCard(v: Video, onClick: (Video) -> Unit, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(24.dp)
    Box(modifier.width(128.dp).height(210.dp).clip(shape).clickable { onClick(v) }) {
        VideoThumb(v, Modifier.fillMaxSize())
        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0.55f to Color.Transparent, 1f to Color(0xCC0A0A0C))))
        Row(Modifier.align(Alignment.BottomStart).padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
            GlyphIcon(Glyph.Play, Palette.Text, 14.dp)
            Text(" ${v.viewsText}", color = Palette.Text, fontSize = 14.sp, fontWeight = FontWeight.Bold)
        }
    }
}
