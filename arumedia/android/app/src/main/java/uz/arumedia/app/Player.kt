package uz.arumedia.app

import android.net.Uri
import android.view.LayoutInflater
import androidx.activity.compose.BackHandler
import androidx.annotation.OptIn
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.ui.AspectRatioFrameLayout
import androidx.media3.ui.PlayerView
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** Muqova: serverdan olinadi (kelguncha rang-gradient). */
@Composable
fun VideoThumb(v: Video, modifier: Modifier = Modifier) {
    val bmp by produceState<ImageBitmap?>(null, v.media, v.cover) { value = withContext(Dispatchers.IO) { ThumbLoader.load(v) } }
    Box(modifier) {
        Thumb(v.hue, Modifier.fillMaxSize())
        bmp?.let { Image(it, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) }
    }
}

/** ExoPlayer ustidagi yuza: shifrlangan bo'laklarni o'z manbamiz (`ChunkCtrDataSource`) orqali o'qiydi. Ekran yopilsa/fonga o'tsa to'xtaydi. */
@OptIn(UnstableApi::class)
@Composable
fun VideoSurface(v: Video, controller: Boolean, repeat: Boolean, modifier: Modifier = Modifier) {
    val ctx = LocalContext.current
    var error by remember(v.id) { mutableStateOf("") }
    val player = remember(v.id) {
        MediaRegistry.put(v)
        ExoPlayer.Builder(ctx)
            .setMediaSourceFactory(DefaultMediaSourceFactory(DataSource.Factory { ChunkCtrDataSource() }))
            .build()
            .apply {
                setMediaItem(MediaItem.fromUri(Uri.parse("arumedia:///${v.media}")))
                repeatMode = if (repeat) Player.REPEAT_MODE_ONE else Player.REPEAT_MODE_OFF
                playWhenReady = true
                prepare()
            }
    }
    DisposableEffect(player) {
        val l = object : Player.Listener {
            override fun onPlayerError(e: PlaybackException) {
                error = "Video ochilmadi: ${e.cause?.message ?: e.errorCodeName}"
            }
        }
        player.addListener(l)
        onDispose {
            player.removeListener(l)
            player.release()
        }
    }
    val owner = LocalLifecycleOwner.current
    DisposableEffect(owner, player) {
        val obs = LifecycleEventObserver { _, e -> if (e == Lifecycle.Event.ON_STOP) player.pause() }
        owner.lifecycle.addObserver(obs)
        onDispose { owner.lifecycle.removeObserver(obs) }
    }
    // Ko'rishlar soni: pleyer ochilganda bir marta.
    LaunchedEffect(v.id) {
        withContext(Dispatchers.IO) { runCatching { Api.postJson("/api/view", JSONObject().put("id", v.id), Auth.token) } }
    }
    Box(modifier) {
        AndroidView(
            factory = { c ->
                // Reels (boshqaruvsiz): TextureView — ustidagi elementlar to'g'ri aralashadi. To'liq ekran pleyer: oddiy PlayerView.
                val pv = if (controller) PlayerView(c) else LayoutInflater.from(c).inflate(R.layout.player_reels, null) as PlayerView
                pv.apply {
                    this.player = player
                    useController = controller
                    resizeMode = AspectRatioFrameLayout.RESIZE_MODE_FIT // video o'z o'lchamida (kesilmaydi)
                    setBackgroundColor(android.graphics.Color.TRANSPARENT)
                    if (!controller) setOnClickListener { if (player.isPlaying) player.pause() else player.play() }
                }
            },
            modifier = Modifier.fillMaxSize(),
        )
        if (error.isNotEmpty()) {
            Text(error, color = Color(0xFFFF8A8A), fontSize = 14.sp, modifier = Modifier.align(Alignment.Center).padding(24.dp))
        }
    }
}

/** To'liq ekran pleyer (oddiy videolar uchun): boshqaruv tugmalari bilan. */
@Composable
fun PlayerScreen(v: Video, onClose: () -> Unit) {
    BackHandler(onBack = onClose)
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        if (v.key.length == 32 && v.media.isNotEmpty()) {
            VideoSurface(v, controller = true, repeat = false, Modifier.fillMaxSize())
        } else {
            Text("Bu video hali ijro etib bo'lmaydi", color = Palette.Muted, fontSize = 16.sp, modifier = Modifier.align(Alignment.Center))
        }
        // Yopish: 45 gradusga burilgan "+" (X)
        Box(
            Modifier.align(Alignment.TopStart).statusBarsPadding().padding(12.dp).size(48.dp)
                .glass(androidx.compose.foundation.shape.CircleShape, tint = Color.Black.copy(alpha = 0.4f)).clickable { onClose() },
            contentAlignment = Alignment.Center,
        ) {
            GlyphIcon(Glyph.Plus, Palette.Text, 26.dp, Modifier.rotate(45f))
        }
    }
}
