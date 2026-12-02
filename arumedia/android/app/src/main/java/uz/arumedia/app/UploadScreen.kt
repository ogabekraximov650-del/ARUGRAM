package uz.arumedia.app

import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

private fun displayName(ctx: android.content.Context, u: Uri): String =
    ctx.contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }.orEmpty()

private fun mb(b: Long): String = "%.1f MB".format(b / 1048576.0)

/** Video yuklash oynasi: fayl tanlash, sarlavha, tur (oddiy / qisqa), jarayon. Yuklash telefonning o'zida 18 MB bo'laklarga bo'linib bajariladi. */
@Composable
fun UploadScreen(onClose: () -> Unit) {
    val ctx = LocalContext.current
    val st by UploadManager.state.collectAsStateWithLifecycle()
    var uri by remember { mutableStateOf<Uri?>(null) }
    var fileName by remember { mutableStateOf("") }
    var title by remember { mutableStateOf("") }
    var kind by remember { mutableIntStateOf(0) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { u ->
        if (u != null) {
            runCatching { ctx.contentResolver.takePersistableUriPermission(u, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
            uri = u
            fileName = displayName(ctx, u)
            if (title.isEmpty()) title = fileName.substringBeforeLast('.')
        }
    }
    val running = st is UpState.Running
    val close = { UploadManager.reset(); onClose() }
    BackHandler(onBack = close)

    Box(Modifier.fillMaxSize()) {
        AuroraBackground()
        Column(
            Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding().padding(22.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                Text("Video yuklash", color = Palette.Text, fontSize = 26.sp, fontWeight = FontWeight.Bold)
                Box(Modifier.clickable { close() }) { GlyphIcon(Glyph.Plus, Palette.Text, 30.dp, Modifier.padding(6.dp)) }
            }

            // Fayl tanlash
            Box(
                Modifier.fillMaxWidth().height(110.dp).glass(RoundedCornerShape(26.dp)).clickable(enabled = !running) { picker.launch(arrayOf("video/*")) },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    if (uri == null) "Video tanlash" else fileName.ifEmpty { "Tanlandi" },
                    color = Palette.Text, fontSize = 18.sp, fontWeight = FontWeight.Medium, modifier = Modifier.padding(horizontal = 18.dp),
                )
            }

            // Sarlavha
            Box(Modifier.fillMaxWidth().glass(RoundedCornerShape(22.dp)).padding(horizontal = 18.dp, vertical = 16.dp)) {
                BasicTextField(
                    value = title,
                    onValueChange = { if (it.length <= 120) title = it },
                    enabled = !running,
                    singleLine = true,
                    textStyle = TextStyle(color = Palette.Text, fontSize = 18.sp),
                    cursorBrush = SolidColor(Palette.Accent),
                    modifier = Modifier.fillMaxWidth(),
                    decorationBox = { inner ->
                        if (title.isEmpty()) Text("Sarlavha", color = Palette.Muted, fontSize = 18.sp)
                        inner()
                    },
                )
            }

            // Tur
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                listOf("Video", "Qisqa video").forEachIndexed { i, t ->
                    val on = i == kind
                    val shape = RoundedCornerShape(50)
                    Box(
                        Modifier.height(42.dp).clip(shape)
                            .let { if (on) it.background(Palette.Accent, shape) else it.glass(shape) }
                            .clickable(enabled = !running) { kind = i }
                            .padding(horizontal = 20.dp),
                        contentAlignment = Alignment.Center,
                    ) { Text(t, color = if (on) Color.White else Palette.Text, fontSize = 16.sp, fontWeight = if (on) FontWeight.Bold else FontWeight.Medium) }
                }
            }

            // Jarayon / natija
            when (val s = st) {
                is UpState.Running -> {
                    val p = if (s.total > 0) (s.done.toFloat() / s.total).coerceIn(0f, 1f) else 0f
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Box(Modifier.fillMaxWidth().height(8.dp).background(Color.White.copy(alpha = 0.22f), RoundedCornerShape(4.dp))) {
                            Box(Modifier.fillMaxWidth(p).height(8.dp).background(Palette.Accent, RoundedCornerShape(4.dp)))
                        }
                        Text("${mb(s.done)} / ${mb(s.total)}  (${(p * 100).toInt()}%)", color = Palette.Muted, fontSize = 14.sp)
                    }
                }
                is UpState.Done -> Text("\"${s.title}\" yuklandi va lentaga qo'shildi", color = Color(0xFF8CE99A), fontSize = 16.sp)
                is UpState.Failed -> Text(s.message, color = Color(0xFFFF8A8A), fontSize = 15.sp)
                UpState.Idle -> {}
            }

            Box(Modifier.weight(1f))
            val ready = uri != null && title.trim().isNotEmpty() && !running
            Box(
                Modifier.fillMaxWidth().height(58.dp).clip(RoundedCornerShape(29.dp))
                    .background(if (ready) Palette.Accent else Palette.Accent.copy(alpha = 0.35f))
                    .clickable(enabled = ready) { uri?.let { UploadManager.start(ctx, it, title, kind) } },
                contentAlignment = Alignment.Center,
            ) {
                Text(if (running) "Yuklanmoqda..." else if (st is UpState.Failed) "Qayta urinish" else "Yuklash", color = Color.White, fontSize = 19.sp, fontWeight = FontWeight.Bold)
            }
        }
    }
}
