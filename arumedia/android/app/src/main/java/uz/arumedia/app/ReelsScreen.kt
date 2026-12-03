package uz.arumedia.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.VerticalPager
import androidx.compose.foundation.pager.rememberPagerState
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

/** Videoning yorqin joyida ham yozuv ko'rinishi uchun soya. */
private val SHADOW = androidx.compose.ui.text.TextStyle(shadow = androidx.compose.ui.graphics.Shadow(Color.Black.copy(alpha = 0.75f), androidx.compose.ui.geometry.Offset(0f, 1f), 6f))

private val TAG_SETS = listOf(listOf("#anime", "#sarguzasht", "#kulgi"), listOf("#sayohat", "#vlog"), listOf("#oshxona", "#retsept"))

/** To'liq ekran vertikal lenta: tepada shisha almashtirgich, o'ngda amallar, pastda kanal va tavsif. */
@Composable
fun ReelsScreen(bottomInset: Dp, modifier: Modifier = Modifier) {
    val upDone = UploadManager.state.collectAsStateWithLifecycle().value is UpState.Done
    val loaded by produceState<List<Video>?>(Feed.cached(Core.SHORT), upDone) { Feed.load(Core.SHORT)?.let { value = it } }
    val reels = loaded
    if (reels == null || reels.isEmpty()) {
        Box(modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(if (reels == null) "Yuklanmoqda..." else "Hozircha video yo'q", color = Palette.Muted, fontSize = 16.sp)
        }
        return
    }
    // UZ: ekran pastidan hisoblanadi, shuning uchun tizim navigatsiya paneli (telefon tugmalari) balandligi ham qo'shiladi: chiziq panelning TEPASIDA bo'lsin.
    val lineOffset = bottomInset + WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val pager = rememberPagerState(pageCount = { reels.size })
    var tab by rememberSaveable { mutableIntStateOf(0) }

    Box(modifier.fillMaxSize()) {
        VerticalPager(pager, Modifier.fillMaxSize(), key = { reels[it].id }) { page ->
            ReelPage(reels[page], page, reels.size, lineOffset, active = pager.settledPage == page)
        }
        // Tepada: "Siz uchun | Kuzatilgan" shisha almashtirgich
        Row(
            Modifier
                .statusBarsPadding()
                .padding(top = 12.dp)
                .align(Alignment.TopCenter)
                .width(200.dp)
                .height(36.dp)
                .glass(RoundedCornerShape(18.dp), tint = Color.Black.copy(alpha = 0.40f), border = Color.White.copy(alpha = 0.30f))
                .padding(3.dp),
        ) {
            listOf("Siz uchun", "Kuzatilgan").forEachIndexed { i, t ->
                val on = i == tab
                Box(
                    Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .let { if (on) it.background(Palette.Accent, RoundedCornerShape(15.dp)) else it }
                        .clickable { tab = i },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(t, color = Color.White, fontSize = 13.sp, fontWeight = if (on) FontWeight.Bold else FontWeight.Medium, style = if (on) androidx.compose.ui.text.TextStyle.Default else SHADOW)
                }
            }
        }
    }
}

@Composable
private fun ReelPage(v: Video, page: Int, total: Int, bottomInset: Dp, active: Boolean) {
    Box(Modifier.fillMaxSize()) {
        VideoThumb(v, Modifier.fillMaxSize())
        if (active && v.key.length == 32 && v.media.isNotEmpty()) {
            // Qora fon: video o'z nisbatida, bo'sh joy qora.
            Box(Modifier.fillMaxSize().background(Color.Black))
            VideoSurface(v, controller = false, repeat = true, Modifier.fillMaxSize())
        }
        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0f to Color(0x99000000), 0.25f to Color.Transparent, 0.55f to Color.Transparent, 1f to Color(0xEB08060E))))

        // O'ng tomonda amallar
        Column(
            Modifier.align(Alignment.BottomEnd).padding(end = 10.dp, bottom = bottomInset + 30.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Action(Glyph.Heart, v.viewsText)
            Action(Glyph.Chat, "1,2 ming")
            Action(Glyph.Send, "9 ming")
            Action(Glyph.Bookmark, "")
            GlyphIcon(Glyph.Dots, Color.White, 26.dp)
        }

        // Jarayon chizig'i: butun kenglikda, pastki panelning aynan tepasida
        Box(Modifier.align(Alignment.BottomStart).fillMaxWidth().padding(bottom = bottomInset).height(3.dp).background(Color.White.copy(alpha = 0.28f))) {
            Box(Modifier.fillMaxWidth((page + 1f) / total).height(3.dp).background(Color.White))
        }

        // Pastda: kanal nomi + "Kuzatish", ko'rishlar, tavsif, teglar (chiziq tepasida)
        Column(
            Modifier.align(Alignment.BottomStart).fillMaxWidth().padding(start = 14.dp, end = 76.dp, bottom = bottomInset + 11.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Avatar(v.channel, v.hue, 30.dp)
                Column(Modifier.padding(start = 8.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(v.channel, color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.Bold, style = SHADOW)
                        Pill("Kuzatish", solid = true, fontSize = 11)
                    }
                    Text("${v.viewsText} ko'rish", color = Color(0xFFE6E6EE), fontSize = 10.sp, style = SHADOW)
                }
            }
            Text(v.title, color = Color.White, fontSize = 13.sp, maxLines = 2, style = SHADOW)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                TAG_SETS[page % TAG_SETS.size].forEach { Pill(it, fontSize = 10) }
            }
        }
    }
}

@Composable
private fun Action(glyph: Glyph, label: String) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        GlyphIcon(glyph, Color.White, 30.dp, filled = glyph == Glyph.Heart)
        if (label.isNotEmpty()) Text(label, color = Color.White, fontSize = 12.sp, style = SHADOW, modifier = Modifier.padding(top = 2.dp))
    }
}
