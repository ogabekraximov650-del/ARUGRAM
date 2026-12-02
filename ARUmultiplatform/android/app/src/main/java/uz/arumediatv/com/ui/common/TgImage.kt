package uz.arumediatv.com.ui.common

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.map
import uz.arumediatv.com.AppServices

private val tgReady: StateFlow<Boolean> by lazy {
    AppServices.telegram.state
        .map { it.authorized && it.configured && it.port > 0 }
        .distinctUntilChanged()
        .stateIn(
            CoroutineScope(SupervisorJob() + Dispatchers.Default),
            SharingStarted.Eagerly,
            AppServices.telegram.state.value.let { it.authorized && it.configured && it.port > 0 },
        )
}

/**
 * Telegram orqali keladigan rasm. Keshdagi rasm darhol (Telegram ulanishini kutmasdan) chiqadi; yo'q bo'lsa ulangach yuklanadi, bundan oldin `placeholder`.
 */
@Composable
fun TgImage(
    url: String,
    modifier: Modifier = Modifier,
    contentScale: ContentScale = ContentScale.Crop,
    maxPx: Int = 480,
    placeholder: @Composable () -> Unit = {},
) {
    // Butun Telegram holati emas, faqat "tayyor"mi — shu o'zgargandagina kartalar qayta chiziladi.
    // UZ: BITTA umumiy oqim (har karta uchun alohida `map`/kuzatuvchi yaratilmaydi) — aylantirishda ortiqcha ish kamayadi.
    // EN: one shared flow instead of a map+collector per card.
    val ready by tgReady.collectAsStateWithLifecycle()
    var bmp by remember(url) { mutableStateOf(AppServices.images.peek(url)) }
    LaunchedEffect(url, ready) {
        if (bmp == null && url.isNotEmpty()) {
            // Yangi tizim (`vd`, Cloudflare keshi) Telegram hisobini TALAB QILMAYDI — tarmoq har doim ochiq; Telegram ulangach (`ready`) eski yo'l
            // zaxira sifatida ham ishlaydi (qayta urinish shu sabab `ready` kaliti bilan).
            bmp = AppServices.images.load(url, maxPx, network = true)
        }
    }
    Box(modifier) {
        val b = bmp
        if (b == null) {
            placeholder()
        } else {
            val img = remember(b) { b.asImageBitmap() }
            Image(bitmap = img, contentDescription = null, contentScale = contentScale, modifier = Modifier.fillMaxSize())
        }
    }
}
