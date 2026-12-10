package uz.arumediatv.com.ui.season

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import kotlinx.coroutines.launch
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.filled.Check
import androidx.compose.ui.draw.alpha
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Star
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import uz.arumediatv.com.data.VideoStat
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uz.arumediatv.com.AppServices
import uz.arumediatv.com.data.Episode
import uz.arumediatv.com.data.Season
import uz.arumediatv.com.data.SeasonInfo
import uz.arumediatv.com.data.Voice
import uz.arumediatv.com.ui.common.AruIcons
import uz.arumediatv.com.ui.common.EmptyState
import uz.arumediatv.com.ui.common.LoadingBox
import uz.arumediatv.com.ui.common.TgImage
import uz.arumediatv.com.ui.profile.formatBytes
import uz.arumediatv.com.ui.theme.AruColors
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

/** `1.284.512` — mingliklar nuqta bilan (Flutter `formatCount`). */
fun formatCount(n: Long): String {
    val d = Math.abs(n).toString()
    val sb = StringBuilder()
    for (i in d.indices) {
        if (i > 0 && (d.length - i) % 3 == 0) sb.append('.')
        sb.append(d[i])
    }
    return if (n < 0) "-$sb" else sb.toString()
}

/** `12:05` — soat:daqiqa (Flutter `formatHours`). */
fun formatHours(ms: Long): String {
    val total = ms / 1000
    return "${formatCount(total / 3600)}:${((total % 3600) / 60).toString().padStart(2, '0')}"
}

fun formatYmd(ms: Long): String =
    SimpleDateFormat("dd.MM.yyyy", Locale.US).apply { timeZone = TimeZone.getTimeZone("GMT+5") }.format(Date(if (ms < 100_000_000_000L) ms * 1000 else ms))

/** `2026/10/16/09:44` (Flutter `formatMomentYmd`), Toshkent vaqti. */
fun formatMomentYmd(ms: Long): String =
    if (ms <= 0) "" else SimpleDateFormat("yyyy/MM/dd/HH:mm", Locale.US).apply { timeZone = TimeZone.getTimeZone("GMT+5") }.format(Date(if (ms < 100_000_000_000L) ms * 1000 else ms))

/** `10.00` (Flutter `formatRating`). */
fun formatRating(v: Double): String = String.format(Locale.US, "%05.2f", v.coerceIn(0.0, 10.0))

private val cardShape = RoundedCornerShape(18.dp)

@Composable
private fun CardBox(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Box(modifier.fillMaxWidth().clip(cardShape).background(AruColors.Card).border(1.dp, AruColors.Border, cardShape)) { content() }
}

// ══════════════════════════ MA'LUMOT ══════════════════════════

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun InfoTab(season: Season, info: SeasonInfo?, onRate: (Int) -> Unit, onFavorite: () -> Unit) {
    var rating by remember { mutableStateOf(false) }
    fun s(k: String, fallback: String = ""): String = info?.str(k)?.takeIf { it.isNotEmpty() } ?: fallback
    val ratingCount = info?.ratingCount ?: season.ratingCount.toLong()
    val myStars = info?.myStars ?: 0
    val isFav = info?.isFav == true

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            ActionTile(if (myStars > 0) Icons.Filled.Star else AruIcons.StarBorder, AruColors.Gold, if (myStars > 0) "Bahoyingiz: $myStars" else "Baholash", Modifier.weight(1f)) { rating = true }
            ActionTile(if (isFav) Icons.Filled.Favorite else AruIcons.FavoriteBorder, AruColors.Accent2, if (isFav) "Sevimlilarda" else "Sevimlilarga qo'shish", Modifier.weight(1f), onFavorite)
        }
        Spacer(Modifier.height(12.dp))
        CardBox {
            Column(Modifier.padding(16.dp)) {
                StatLine(AruIcons.Visibility, "Ko'rishlar", formatCount(info?.views ?: season.views))
                StatLine(AruIcons.Schedule, "Tomosha vaqti", "${formatHours(info?.watchMs ?: 0)} soat")
                StatLine(AruIcons.FavoriteBorder, "Sevimlilarga qo'shilgan", formatCount(info?.favCount ?: 0))
                StatLine(
                    AruIcons.StarBorder, "Reyting",
                    if (ratingCount > 0) "${formatRating(info?.rating ?: season.ratingAvg)}  (${formatCount(ratingCount)} ta baho)" else "hali baholanmagan",
                )
                val bolim = (info?.long("bolim_id")?.toInt() ?: season.sectionNo).takeIf { it > 0 } ?: 1
                StatLine(AruIcons.Movie, "Bo'lim", "$bolim-bo'lim · ${formatCount(info?.long("epizod_count") ?: season.episodes.toLong())} qism")
                val created = info?.long("created_at") ?: 0
                if (created > 0) StatLine(AruIcons.EventAvailable, "Qo'shilgan sana", formatMomentYmd(created))
            }
        }
        Spacer(Modifier.height(12.dp))
        CardBox {
            Column(Modifier.padding(16.dp)) {
                InfoRow("Turi", s("turi", season.kind))
                InfoRow("Yili", s("yili", season.year))
                InfoRow("Janri", s("janri", season.genres.joinToString(", ")))
                InfoRow("Studio", s("studio"))
                InfoRow("Holati", s("holati", season.status))
                val tavsif = s("tavsif")
                if (tavsif.isNotEmpty()) {
                    Spacer(Modifier.height(10.dp))
                    Text("Tavsif", color = AruColors.TextDim, fontSize = 12.sp, fontWeight = FontWeight.Medium)
                    Spacer(Modifier.height(6.dp))
                    Text(tavsif, color = Color.White.copy(alpha = 0.82f), fontSize = 14.sp, lineHeight = 22.sp)
                }
            }
        }
        // Tarjimon: logotip, nom va "haqida" matni (anime biriktirilgan tarjimon bo'lsa).
        val trName = s("tr_name")
        if (trName.isNotEmpty()) {
            Spacer(Modifier.height(12.dp))
            CardBox {
                Column(Modifier.padding(16.dp)) {
                    Text("Tarjimon", color = AruColors.TextDim, fontSize = 12.sp, fontWeight = FontWeight.Medium)
                    Spacer(Modifier.height(10.dp))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        val logo = s("tr_photo")
                        Box(Modifier.size(56.dp).clip(CircleShape).background(AruColors.CardAlt), contentAlignment = Alignment.Center) {
                            if (logo.isNotEmpty()) uz.arumediatv.com.ui.common.TgImage(logo, Modifier.fillMaxSize(), maxPx = 168)
                            else Text(trName.take(1).uppercase(), color = Color.White, fontSize = 22.sp, fontWeight = FontWeight.Bold)
                        }
                        Spacer(Modifier.width(14.dp))
                        Text(trName, color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                    }
                    val bio = s("tr_bio")
                    if (bio.isNotEmpty()) {
                        Spacer(Modifier.height(12.dp))
                        Text(bio, color = Color.White.copy(alpha = 0.82f), fontSize = 14.sp, lineHeight = 22.sp)
                    }
                }
            }
        }
        Spacer(Modifier.height(24.dp))
    }

    if (rating) {
        AlertDialog(
            onDismissRequest = { rating = false },
            title = { Text("Baholang (1–10)") },
            text = {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    (1..10).forEach { n ->
                        val on = n == myStars
                        Box(
                            Modifier.size(46.dp).clip(CircleShape)
                                .background(if (on) AruColors.Accent else AruColors.CardAlt)
                                .clickable { rating = false; onRate(n) },
                            contentAlignment = Alignment.Center,
                        ) { Text("$n", color = Color.White, fontWeight = FontWeight.Bold) }
                    }
                }
            },
            confirmButton = {},
            dismissButton = { TextButton(onClick = { rating = false }) { Text("Bekor qilish") } },
            containerColor = AruColors.Surface,
        )
    }
}

@Composable
private fun ActionTile(icon: androidx.compose.ui.graphics.vector.ImageVector, tint: Color, label: String, modifier: Modifier, onClick: () -> Unit) {
    Row(
        modifier.clip(cardShape).background(AruColors.Card).border(1.dp, AruColors.Border, cardShape).clickable(onClick = onClick).padding(horizontal = 14.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icon, null, tint = tint, modifier = Modifier.size(22.dp))
        Spacer(Modifier.width(8.dp))
        Text(label, color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun StatLine(icon: androidx.compose.ui.graphics.vector.ImageVector, label: String, value: String) {
    Row(Modifier.fillMaxWidth().padding(vertical = 5.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(icon, null, tint = Color.White.copy(alpha = 0.45f), modifier = Modifier.size(16.dp))
        Spacer(Modifier.width(9.dp))
        Text("$label:", color = AruColors.TextDim, fontSize = 13.sp)
        Spacer(Modifier.width(8.dp))
        Text(value, color = Color.White, fontSize = 13.5.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f), textAlign = androidx.compose.ui.text.style.TextAlign.End)
    }
}

@Composable
private fun InfoRow(label: String, value: String) {
    if (value.isEmpty()) return
    Row(Modifier.fillMaxWidth().padding(bottom = 8.dp)) {
        Text(label, color = AruColors.TextDim, fontSize = 13.sp, modifier = Modifier.width(90.dp))
        Text(value, color = Color.White, fontSize = 13.sp, modifier = Modifier.weight(1f))
    }
}

// ══════════════════════════ QISMLAR ══════════════════════════


private fun clockMs(ms: Long): String {
    val t = (ms / 1000).coerceAtLeast(0)
    val h = t / 3600
    val m = (t % 3600) / 60
    val sec = t % 60
    return if (h > 0) String.format(java.util.Locale.US, "%d:%02d:%02d", h, m, sec) else String.format(java.util.Locale.US, "%d:%02d", m, sec)
}

@Composable
fun EpisodesTab(
    canWatch: Boolean,
    animeId: Long = 0,
    seasonId: Long = 0,
    subscribed: Boolean = true,
    filtered: Boolean = false,
    loading: Boolean,
    episodes: List<Episode>,
    currentId: Long?,
    currentQuality: String?,
    onPlay: (Episode, String?) -> Unit,
    onSubscribe: () -> Unit,
    onDeleted: (Episode, String) -> Unit = { _, _ -> },
    onShare: (Episode) -> Unit = {},
    /** Mikrofon bosilganda: shu qismning ovozlarini tanlash oynasi. */
    onVoices: (Episode) -> Unit = {},
) {
    when {
        !canWatch -> EmptyState(Icons.Filled.PlayArrow, "Qismlarni ko'rish uchun obuna kerak")
        loading && episodes.isEmpty() -> LoadingBox()
        episodes.isEmpty() -> EmptyState(Icons.Filled.PlayArrow, if (filtered) "Bu bo'limda bepul qism yo'q — ko'rish uchun obuna oling" else "Qismlar mavjud emas")
        else -> {
            // UZ: HAMMA qismlar bitta ro'yxatda (50 talab bo'lish va "Yangi/Eski" tugmasi yo'q): 1-qism pastda, oxirgi qism tepada.
            // EN: one list with all episodes (no 50-chunks, no sort toggle): episode 1 at the bottom, the latest on top.
            val shown = remember(episodes) { episodes.sortedBy { it.number }.asReversed() }
            val ls = androidx.compose.foundation.lazy.rememberLazyListState()
            androidx.compose.runtime.LaunchedEffect(currentId, shown) {
                val i = shown.indexOfFirst { it.id == currentId }
                if (i >= 0) ls.animateScrollToItem((i - 1).coerceAtLeast(0))
            }
            Column(Modifier.fillMaxSize()) {
                LazyColumn(Modifier.fillMaxSize(), state = ls, contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(shown, key = { it.id }) { e -> EpisodeTile(e, e.id == currentId, onPlay, onDeleted, onShare, onVoices = onVoices, locked = !subscribed && !e.free, animeId = animeId, seasonId = seasonId) }
                }
            }
        }
    }
}

/** Qism kartasining ikkinchi qatoridagi yumaloq amal tugmasi (44dp — barmoq uchun qulay). */
@Composable
private fun EpAction(onClick: () -> Unit, content: @Composable () -> Unit) {
    Box(Modifier.size(44.dp).clip(CircleShape).clickable(onClick = onClick), contentAlignment = Alignment.Center) { content() }
}

@Composable
private fun EpisodeTile(e: Episode, isCurrent: Boolean, onPlay: (Episode, String?) -> Unit, onDeleted: (Episode, String) -> Unit, onShare: (Episode) -> Unit = {}, onVoices: (Episode) -> Unit = {}, locked: Boolean = false, animeId: Long = 0, seasonId: Long = 0) {
    val shape = RoundedCornerShape(16.dp)
    var expanded by remember { mutableStateOf(false) }
    var showFrames by remember { mutableStateOf(false) }
    val dm = AppServices.downloads
    DisposableEffect(expanded) {
        if (expanded) dm.watch(e, e.urls.values.toSet())
        onDispose { dm.unwatch(e) }
    }
    // Ko'rish holati: tomosha tarixi jadvalidan (`/api/history`) — qism raqami bo'yicha.
    val lib by AppServices.library.state.collectAsStateWithLifecycle()
    val hist = remember(lib.history, e.id) { lib.history.firstOrNull { it.epizodId == e.id } }
    val pos = hist?.positionMs ?: 0L
    val dur = hist?.durationMs ?: 0L
    val frac = if (dur > 0) (pos.toFloat() / dur).coerceIn(0f, 1f) else 0f
    val finished = dur > 0 && pos > dur - 5000
    val resumable = dur > 0 && pos >= 3000 && !finished
    val seen = !isCurrent && finished
    val status = when {
        locked -> "Obuna kerak"
        resumable -> "${clockMs(pos)} dan davom etasiz"
        finished -> "Ko'rildi ✓"
        isCurrent -> "Hozir ijro etilmoqda"
        else -> "Ko'rilmagan"
    }
    // Yuklash holati (barcha sifatlar bo'yicha): to'liq / yuklanmoqda (foiz) / yo'q.
    val all by dm.stats.collectAsStateWithLifecycle()
    var done = false
    var active = false
    var pct = 0
    e.urls.values.filter { it.isNotEmpty() }.forEach { u ->
        val st = all[u]
        if (st != null) {
            if (st.complete) done = true
            if (st.downloading || st.queued) { active = true; pct = maxOf(pct, st.percent) }
        }
    }
    val onDisk = remember(e.id) { e.urls.values.any { dm.isComplete(it) } }
    if (!done && !active) done = onDisk
    Column(
        Modifier.fillMaxWidth().alpha(if (seen) 0.6f else 1f).clip(shape)
            .background(if (isCurrent) AruColors.AccentTint else AruColors.Card)
            .border(1.dp, if (isCurrent) AruColors.Accent.copy(alpha = 0.5f) else AruColors.Border, shape),
    ) {
        // 1-qator: qism raqami va yozuv. Tugmalar bu yerda EMAS — shuning uchun nom/holat to'liq sig'adi.
        Row(
            Modifier.fillMaxWidth().clickable { onPlay(e, null) }.padding(start = 12.dp, end = 12.dp, top = 10.dp, bottom = 4.dp).heightIn(min = 48.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                Modifier.size(48.dp).clip(RoundedCornerShape(13.dp)).background(if (isCurrent) AruColors.Accent else AruColors.CardAlt),
                contentAlignment = Alignment.Center,
            ) {
                if (isCurrent) Icon(Icons.Filled.PlayArrow, null, tint = Color.White, modifier = Modifier.size(26.dp))
                else Text("${e.number}", color = Color.White, fontWeight = FontWeight.Bold, fontSize = 16.sp)
            }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text("${e.number}-qism", color = if (isCurrent) AruColors.Accent2 else Color.White, fontSize = 15.5.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                Text(
                    if (e.name.isNotBlank()) "$status · ${e.name}" else status,
                    color = AruColors.TextDim, fontSize = 12.sp, maxLines = 2, overflow = TextOverflow.Ellipsis,
                )
            }
        }
        // 2-qator: amallar — raqam va yozuv TAGIDA (foydalanuvchi tartibi): ulashish → kadr → ovoz → yuklash.
        Row(
            Modifier.fillMaxWidth().padding(start = 12.dp, end = 8.dp, bottom = 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // Ulashish: havola (arumediatvuz.pages.dev/s/...).
            EpAction(onClick = { onShare(e) }) {
                Icon(AruIcons.Share, null, tint = Color.White.copy(alpha = 0.6f), modifier = Modifier.size(22.dp))
            }
            // Kadrlar: shu qismning kadri (galereya belgisi).
            EpAction(onClick = { showFrames = !showFrames }) {
                Icon(AruIcons.Frames, null, tint = Color.White.copy(alpha = 0.6f), modifier = Modifier.size(22.dp))
            }
            // Ovoz (tarjima): bir xil qismning boshqa tarjimadagi varianti. Guruh bo'lmasa — ko'rinmaydi.
            if (e.voices.isNotEmpty()) {
                EpAction(onClick = { onVoices(e) }) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(AruIcons.Mic, null, tint = AruColors.Accent2, modifier = Modifier.size(20.dp))
                        Spacer(Modifier.width(2.dp))
                        Text("${e.voices.size + 1}", color = AruColors.Accent2, fontSize = 10.sp, fontWeight = FontWeight.ExtraBold)
                    }
                }
            }
            // Yuklash holati: bosilsa sifatlar ochiladi (adashib katta yuklash boshlanmasin).
            EpAction(onClick = { expanded = !expanded }) {
                when {
                    done -> Icon(Icons.Filled.Check, null, tint = Color(0xFF4ADE80), modifier = Modifier.size(24.dp))
                    active -> Box(Modifier.size(34.dp), contentAlignment = Alignment.Center) {
                        androidx.compose.material3.CircularProgressIndicator(
                            progress = { pct / 100f }, modifier = Modifier.fillMaxSize(), color = AruColors.Accent2,
                            trackColor = Color.White.copy(alpha = 0.12f), strokeWidth = 3.dp,
                        )
                        Text("$pct", color = AruColors.Accent2, fontSize = 9.sp, fontWeight = FontWeight.Bold)
                    }
                    else -> Icon(AruIcons.Download, null, tint = Color.White.copy(alpha = 0.6f), modifier = Modifier.size(24.dp))
                }
            }
        }
        if (resumable) {
            Box(Modifier.padding(horizontal = 12.dp).fillMaxWidth().height(3.dp).clip(RoundedCornerShape(2.dp)).background(Color.White.copy(alpha = 0.1f))) {
                Box(Modifier.fillMaxWidth(frac).fillMaxHeight().background(Brush.horizontalGradient(listOf(AruColors.Accent, AruColors.Accent2))))
            }
            Spacer(Modifier.height(10.dp))
        }
        if (showFrames) FramesPanel(animeId, seasonId, e.id)
        if (expanded) {
            Column(Modifier.padding(start = 12.dp, end = 12.dp, bottom = 10.dp)) {
                e.qualities.forEach { q -> QualityRow(e, q, { onPlay(e, q) }, { onDeleted(e, q) }) }
            }
        }
    }
}

/** Sifat qatori (Flutter `_QualityRow`): sifat, foiz, hajm, tezlik/navbat belgilari, chiziq, yuklash/pauza va o'chirish (tasdiq bilan). */
@Composable
private fun QualityRow(e: Episode, q: String, onPlay: () -> Unit, onDeleted: (String) -> Unit) {
    val dm = AppServices.downloads
    val all by dm.stats.collectAsStateWithLifecycle()
    val url = e.urls[q].orEmpty()
    val st = all[url] ?: VideoStat()
    val size = if (st.total > 0) st.total else e.sizes[q] ?: 0
    var confirm by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    e.qualityTitle(q), color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.ExtraBold,
                    modifier = Modifier.clip(RoundedCornerShape(6.dp)).clickable(onClick = onPlay),
                )
                Spacer(Modifier.width(8.dp))
                Text("${st.percent}%", color = if (st.complete) AruColors.Accent else Color.White, fontSize = 13.sp, fontWeight = FontWeight.ExtraBold)
                Spacer(Modifier.width(8.dp))
                Text(
                    "${formatBytes(st.downloaded)} / ${if (size > 0) formatBytes(size) else "—"}",
                    color = Color.White.copy(alpha = 0.65f), fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold, maxLines = 1,
                )
            }
            val speed = if (st.downloading && !st.queued) st.speedLabel else ""
            if (speed.isNotEmpty() || st.retrying || st.queued) {
                Spacer(Modifier.height(3.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (st.queued) DlChip("navbatda", Color.White.copy(alpha = 0.12f), Color.White.copy(alpha = 0.7f))
                    if (speed.isNotEmpty()) DlChip(speed, AruColors.Accent.copy(alpha = 0.18f), AruColors.Accent)
                    if (st.retrying) DlChip("qayta urinilmoqda", Color(0x2DFF9800), Color(0xFFFF9800))
                }
            }
            Spacer(Modifier.height(5.dp))
            Box(Modifier.padding(end = 12.dp).fillMaxWidth().height(4.dp).clip(RoundedCornerShape(3.dp)).background(Color.White.copy(alpha = 0.10f))) {
                Box(Modifier.fillMaxWidth(st.ratio).fillMaxHeight().background(if (st.complete) Color.White else AruColors.Accent))
            }
        }
        if (!st.complete) {
            SquareBtn(
                if (st.downloading) AruIcons.Pause else AruIcons.Download,
                if (st.downloading) AruColors.Accent else Color.White,
                if (st.downloading) AruColors.Accent.copy(alpha = 0.22f) else Color.White.copy(alpha = 0.08f),
                if (st.downloading) AruColors.Accent.copy(alpha = 0.4f) else Color.White.copy(alpha = 0.15f),
            ) { if (st.downloading) dm.pause(url) else dm.download(url) }
        }
        Spacer(Modifier.width(5.dp))
        SquareBtn(AruIcons.DeleteOutline, Color.White.copy(alpha = 0.7f), Color.White.copy(alpha = 0.08f), Color.Transparent) { confirm = true }
    }
    if (confirm) {
        AlertDialog(
            onDismissRequest = { confirm = false },
            containerColor = AruColors.Card,
            shape = RoundedCornerShape(20.dp),
            title = { Text("Tozalash", color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold) },
            text = { Text("Rostanham ${e.qualityTitle(q)} sifatidagi videoni tozalab tashlaysizmi?", color = Color.White.copy(alpha = 0.7f), fontSize = 14.sp) },
            dismissButton = { TextButton(onClick = { confirm = false }) { Text("Bekor qilish", color = Color.White.copy(alpha = 0.54f)) } },
            confirmButton = {
                TextButton(onClick = {
                    confirm = false
                    dm.delete(url)
                    onDeleted(q)
                }) { Text("Ha", color = AruColors.Accent, fontWeight = FontWeight.Bold) }
            },
        )
    }
}

@Composable
private fun DlChip(text: String, bg: Color, fg: Color) {
    Text(text, color = fg, fontSize = 11.sp, fontWeight = FontWeight.Bold, modifier = Modifier.clip(RoundedCornerShape(5.dp)).background(bg).padding(horizontal = 6.dp, vertical = 2.dp))
}

@Composable
private fun SquareBtn(icon: androidx.compose.ui.graphics.vector.ImageVector, tint: Color, bg: Color, border: Color, onClick: () -> Unit) {
    val sh = RoundedCornerShape(12.dp)
    Box(
        Modifier.size(44.dp).clip(sh).background(bg).border(1.dp, border, sh).clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { Icon(icon, null, tint = tint, modifier = Modifier.size(23.dp)) }
}

@Composable
private fun MiniBtn(text: String, danger: Boolean = false, onClick: () -> Unit) {
    Text(
        text, color = if (danger) Color(0xFFF87171) else Color.White, fontSize = 11.sp, fontWeight = FontWeight.SemiBold,
        modifier = Modifier.clip(RoundedCornerShape(8.dp)).background(if (danger) Color(0x22F87171) else AruColors.Accent).clickable(onClick = onClick).padding(horizontal = 10.dp, vertical = 6.dp),
    )
}

// ══════════════════════════ BO'LIMLAR ══════════════════════════

@Composable
fun SeasonsTab(seasons: List<Season>, current: Season, onOpen: (Season) -> Unit) {
    if (seasons.isEmpty()) {
        EmptyState(Icons.Filled.PlayArrow, "Bo'limlar topilmadi")
        return
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        items(seasons, key = { it.key }) { s ->
            val isCur = s.seasonId == current.seasonId
            val shape = RoundedCornerShape(16.dp)
            Row(
                Modifier.fillMaxWidth().clip(shape).background(if (isCur) AruColors.AccentTint else AruColors.Card)
                    .border(1.dp, if (isCur) AruColors.Accent.copy(alpha = 0.5f) else AruColors.Border, shape)
                    .clickable(enabled = !isCur) { onOpen(s) }.padding(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                TgImage(s.photoUrl, Modifier.size(54.dp).clip(RoundedCornerShape(10.dp)).background(AruColors.CardAlt), maxPx = 200)
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(s.name.ifEmpty { "${s.sectionNo}-bo'lim" }, color = if (isCur) AruColors.Accent2 else Color.White, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text("${s.sectionNo}-bo'lim · ${s.episodes} qism", color = AruColors.TextDim, fontSize = 12.sp)
                }
                if (s.free == false) Text("Pullik", color = AruColors.Gold, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                if (isCur) Icon(Icons.Filled.PlayArrow, null, tint = AruColors.Accent2)
            }
        }
    }
}

// ══════════════════════════ OVOZ (TARJIMA) TANLASH ══════════════════════════

/**
 * Bitta qismning ovozlari: joriy tarjima (tepada, `✓`) va boshqa tarjimadagi bir xil qismlar.
 *
 * Har ovoz o'z tarjimonining logotipi va nomi bilan chiqadi; tanlanganda pleyer o'sha faylni
 * ochadi — pozitsiya `SeasonScreen` da saqlanadi (`resumeAt`).
 */
@Composable
fun VoiceSheet(
    episode: Episode,
    currentTrName: String,
    currentTrPhoto: String,
    onPick: (Voice) -> Unit,
    onDismiss: () -> Unit,
) {
    PlayerSheetHost("Ovoz (tarjima)", onDismiss) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 28.dp)) {
            VoiceRow(
                name = currentTrName.ifEmpty { "Joriy tarjima" }, photo = currentTrPhoto,
                active = true, onClick = onDismiss,
            )
            episode.voices.forEach { v ->
                VoiceRow(
                    name = v.trName.ifEmpty { "Boshqa tarjima" }, photo = v.trPhoto,
                    active = false, locked = !v.free,
                    onClick = { onPick(v) },
                )
            }
        }
    }
}

@Composable
private fun VoiceRow(name: String, photo: String, active: Boolean, locked: Boolean = false, onClick: () -> Unit) {
    val shape = RoundedCornerShape(14.dp)
    Row(
        Modifier.fillMaxWidth().padding(top = 8.dp).clip(shape)
            .background(if (active) AruColors.AccentTint else AruColors.Card)
            .border(1.dp, if (active) AruColors.Accent.copy(alpha = 0.5f) else AruColors.Border, shape)
            .clickable(enabled = !active, onClick = onClick).padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(40.dp).clip(CircleShape).background(AruColors.CardAlt), contentAlignment = Alignment.Center) {
            if (photo.isNotEmpty()) TgImage(photo, Modifier.fillMaxSize(), maxPx = 120)
            else Text(name.take(1).uppercase(), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                name, color = if (active) AruColors.Accent2 else Color.White, fontSize = 14.5.sp,
                fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
            if (locked) Text("Pullik", color = AruColors.Gold, fontSize = 11.sp, fontWeight = FontWeight.Bold)
        }
        if (active) Icon(Icons.Filled.Check, null, tint = AruColors.Accent2, modifier = Modifier.size(20.dp))
    }
}

// ══════════════════════════ PLEYER SOZLAMALARI ══════════════════════════

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun PlayerSettingsSheet(
    episode: Episode?,
    currentUrl: String,
    speed: Float,
    autoNext: Boolean,
    autoSkipIntro: Boolean,
    sleepEndAt: Long,
    onQuality: (String) -> Unit,
    onSpeed: (Float) -> Unit,
    onAutoNext: (Boolean) -> Unit,
    onAutoSkip: (Boolean) -> Unit,
    onSleep: (Int) -> Unit,
    onDismiss: () -> Unit,
    onDeleted: (Episode, String) -> Unit = { _, _ -> },
    /** Admin ko'rik pleyeri: faqat sifat va tezlik (yuklab olish, avto va uyqu taymeri yashirin). */
    compact: Boolean = false,
) {
    val dm = AppServices.downloads
    val sheetOwner = remember { Any() }
    DisposableEffect(episode?.id) {
        if (episode != null) dm.watch(sheetOwner, episode.urls.values.toSet())
        onDispose { dm.unwatch(sheetOwner) }
    }
    PlayerSheetHost("Sozlamalar", onDismiss) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 28.dp)) {
            if (episode != null && episode.qualities.isNotEmpty()) {
                SheetTitle("Sifat")
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    val cur = episode.qualityOf(currentUrl)
                    episode.qualities.forEach { q ->
                        val size = episode.sizes[q] ?: 0
                        Chip("${episode.qualityTitle(q)}${if (size > 0) " · ${formatBytes(size)}" else ""}", q == cur) { onQuality(q); onDismiss() }
                    }
                }
            }
            if (!compact && episode != null && episode.qualities.isNotEmpty()) {
                SheetTitle("Yuklab olish")
                episode.qualities.forEach { q -> QualityRow(episode, q, { onQuality(q); onDismiss() }, { onDeleted(episode, q) }) }
            }
            SheetTitle("Tezlik")
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(0.5f, 0.75f, 1f, 1.25f, 1.5f, 2f).forEach { v -> Chip(if (v == 1f) "Oddiy" else "${v}x", speed == v) { onSpeed(v) } }
            }
            if (!compact) {
                SheetTitle("Avtomatik")
                ToggleRow("Keyingi qismni avto ochish", autoNext, onAutoNext)
                ToggleRow("Introni avto o'tkazish", autoSkipIntro, onAutoSkip)
                SheetTitle("Uyqu taymeri" + if (sleepEndAt > 0) " · ${((sleepEndAt - System.currentTimeMillis()) / 60_000 + 1).coerceAtLeast(1)} daqiqa qoldi" else "")
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Chip("O'chiq", sleepEndAt <= 0) { onSleep(0) }
                    listOf(15, 30, 45, 60, 90).forEach { m -> Chip("$m daqiqa", false) { onSleep(m); onDismiss() } }
                }
            }
        }
    }
}

/**
 * Pleyer oynalari (sozlamalar, qismlar ro'yxati) uchun qulay joylashuv: gorizontal (to'liq ekran) holatda o'ng tomondagi
 * to'liq balandlikdagi panel (bosh barmoq yetadi, kontent siljiydi), tik holatda esa to'liq ochiladigan pastki oyna.
 * Tashqarini bossangiz yopiladi.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PlayerSheetHost(title: String, onDismiss: () -> Unit, content: @Composable () -> Unit) {
    val landscape = androidx.compose.ui.platform.LocalConfiguration.current.orientation == android.content.res.Configuration.ORIENTATION_LANDSCAPE
    if (landscape) {
        // O'ngdan suzib chiqadi va yopilganda o'ngga suzib ketadi.
        var shown by remember { mutableStateOf(false) }
        val scope = androidx.compose.runtime.rememberCoroutineScope()
        androidx.compose.runtime.LaunchedEffect(Unit) { shown = true }
        val close: () -> Unit = { if (shown) { shown = false; scope.launch { kotlinx.coroutines.delay(240); onDismiss() } } }
        androidx.compose.ui.window.Dialog(
            onDismissRequest = close,
            properties = androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
        ) {
            // Video usti QORAYTIRILMAYDI (xiralashtiruvchi parda yo'q); tashqarini bossangiz panel yopiladi.
            Box(
                Modifier.fillMaxSize()
                    .clickable(interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }, indication = null, onClick = close),
            ) {
                androidx.compose.animation.AnimatedVisibility(
                    visible = shown,
                    modifier = Modifier.align(Alignment.CenterEnd),
                    enter = androidx.compose.animation.slideInHorizontally(androidx.compose.animation.core.tween(280, easing = androidx.compose.animation.core.FastOutSlowInEasing)) { it } + androidx.compose.animation.fadeIn(androidx.compose.animation.core.tween(200)),
                    exit = androidx.compose.animation.slideOutHorizontally(androidx.compose.animation.core.tween(220)) { it } + androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(200)),
                ) {
                    Column(
                        Modifier.fillMaxHeight().widthIn(max = 560.dp).fillMaxWidth(0.66f)
                            .clip(RoundedCornerShape(topStart = 22.dp, bottomStart = 22.dp)).background(AruColors.Surface)
                            .clickable(interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }, indication = null) {}
                            .statusBarsPadding().navigationBarsPadding(),
                    ) {
                        Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text(title, color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
                            Box(Modifier.size(48.dp).clip(CircleShape).clickable(onClick = close), contentAlignment = Alignment.Center) {
                                Text("✕", color = Color.White.copy(alpha = 0.8f), fontSize = 18.sp)
                            }
                        }
                        content()
                    }
                }
            }
        }
    } else {
        ModalBottomSheet(onDismissRequest = onDismiss, containerColor = AruColors.Surface, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) { content() }
    }
}

@Composable
private fun SheetTitle(t: String) {
    Text(t, color = AruColors.Accent2, fontSize = 12.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.sp, modifier = Modifier.padding(top = 16.dp, bottom = 8.dp))
}

@Composable
private fun Chip(text: String, selected: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(12.dp)
    Text(
        text, color = if (selected) Color.White else Color.White.copy(alpha = 0.75f), fontSize = 13.sp, fontWeight = FontWeight.SemiBold, maxLines = 1,
        modifier = Modifier.clip(shape).defaultMinSize(minHeight = 40.dp)
            .then(if (selected) Modifier.background(Brush.linearGradient(listOf(AruColors.Accent, AruColors.Accent2))) else Modifier.background(AruColors.Card).border(1.dp, AruColors.Border, shape))
            .clickable(onClick = onClick).padding(horizontal = 16.dp, vertical = 11.dp),
    )
}

@Composable
private fun ToggleRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().defaultMinSize(minHeight = 52.dp).clickable { onChange(!checked) }, verticalAlignment = Alignment.CenterVertically) {
        Text(label, color = Color.White, fontSize = 15.sp, modifier = Modifier.weight(1f))
        Switch(checked = checked, onCheckedChange = onChange, colors = SwitchDefaults.colors(checkedThumbColor = Color.White, checkedTrackColor = AruColors.Accent))
    }
}

/** To'liq ekrandagi "qismlar ro'yxati": bossa shu qism ochiladi. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EpisodeListSheet(episodes: List<Episode>, currentId: Long?, onPick: (Episode) -> Unit, onDismiss: () -> Unit) {
    PlayerSheetHost("Qismlar", onDismiss) {
        val desc = remember(episodes) { episodes.sortedByDescending { it.number } }
        val ls = androidx.compose.foundation.lazy.rememberLazyListState()
        // Ochilganda joriy qism ko'rinadigan joyga suriladi.
        androidx.compose.runtime.LaunchedEffect(Unit) {
            val i = desc.indexOfFirst { it.id == currentId }
            if (i > 1) ls.scrollToItem(i - 1)
        }
        LazyColumn(Modifier.fillMaxWidth(), state = ls, contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            items(desc, key = { it.id }) { e ->
                val cur = e.id == currentId
                Row(
                    Modifier.fillMaxWidth().defaultMinSize(minHeight = 54.dp).clip(RoundedCornerShape(14.dp)).background(if (cur) AruColors.AccentTint else AruColors.Card)
                        .clickable { onPick(e); onDismiss() }.padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("${e.number}-qism", color = if (cur) AruColors.Accent2 else Color.White, fontWeight = FontWeight.Bold, fontSize = 16.sp)
                    if (e.name.isNotBlank()) Text("  ${e.name}", color = AruColors.TextDim, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }    }
}

/** Qism kadrlari (Telegram slaydshou kadrlari): yuklash paneli kabi tile ostida ochiladi; o'ngga-chapga surib ko'riladi (Telegram slaydshousidagidek). */
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
private fun FramesPanel(animeId: Long, seasonId: Long, epId: Long) {
    var frames by remember(epId) { mutableStateOf<List<ByteArray>?>(null) }
    androidx.compose.runtime.LaunchedEffect(animeId, seasonId, epId) { frames = uz.arumediatv.com.data.EpisodeFrames.load(animeId, seasonId, epId) }
    Column(Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, bottom = 12.dp)) {
        val l = frames
        when {
            l == null -> Text("Kadrlar yuklanmoqda…", color = AruColors.TextDim, fontSize = 12.sp)
            l.isEmpty() -> Text("Bu qism uchun kadrlar hali tayyor emas", color = AruColors.TextDim, fontSize = 12.sp)
            else -> {
                val pager = androidx.compose.foundation.pager.rememberPagerState { l.size }
                Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(12.dp)).background(Color.Black)) {
                    androidx.compose.foundation.pager.HorizontalPager(pager, Modifier.fillMaxSize(), beyondViewportPageCount = 1) { i ->
                        val bmp = remember(l[i]) { uz.arumediatv.com.data.EpisodeFrames.decode(l[i], 1280) }
                        if (bmp != null) androidx.compose.foundation.Image(
                            bmp.asImageBitmap(), null, contentScale = androidx.compose.ui.layout.ContentScale.Crop, modifier = Modifier.fillMaxSize(),
                        )
                    }
                    Text(
                        "${pager.currentPage + 1}/${l.size}", color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.Bold,
                        modifier = Modifier.align(Alignment.TopEnd).padding(8.dp).clip(RoundedCornerShape(10.dp)).background(Color.Black.copy(alpha = 0.55f)).padding(horizontal = 8.dp, vertical = 3.dp),
                    )
                    Row(Modifier.align(Alignment.BottomCenter).padding(bottom = 8.dp), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                        repeat(l.size) { i ->
                            Box(Modifier.size(if (i == pager.currentPage) 7.dp else 5.dp).clip(CircleShape).background(Color.White.copy(alpha = if (i == pager.currentPage) 0.95f else 0.45f)))
                        }
                    }
                }
            }
        }
    }
}
