package uz.arumediatv.com.ui.common

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.Drawable
import android.os.Build
import android.util.LruCache
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uz.arumediatv.com.core.Perf
import java.io.File
import java.lang.ref.WeakReference

/**
 * UZ: Rasmni ASOSIY OQIMDA dekodlamaslik uchun yordamchilar. Ilgari `remember { BitmapFactory.decodeByteArray(...) }` ekranni chizish oqimida
 *     to'liq o'lchamda dekodlardi: stiker/emoji paneli, Telegram hisob sahifasi, admin ekranlari ochilganda ekran qotardi.
 *     Endi dekodlash fon oqimida, `inSampleSize` bilan kichraytirilib (kuchsiz qurilmada RGB_565) bajariladi; natija kelguncha joy bo'sh turadi.
 * EN: helpers that keep bitmap decoding OFF the main thread (sampled, RGB_565 on low-RAM devices) instead of decoding full-size inside `remember`.
 * RU: pomoshchniki, kotorye dekodiruyut izobrazheniya vne glavnogo potoka s umensheniem razmera.
 */
private class Entry(val ref: WeakReference<ByteArray>, val bmp: ImageBitmap)

private val memo = LruCache<Int, Entry>(64)

private fun options(sample: Int): BitmapFactory.Options = BitmapFactory.Options().apply {
    inSampleSize = sample
    if (Perf.low) inPreferredConfig = Bitmap.Config.RGB_565
}

private fun sampleFor(w: Int, h: Int, maxPx: Int): Int {
    var s = 1
    while (w / (s * 2) >= maxPx && h / (s * 2) >= maxPx) s *= 2
    return s
}

/** Baytlardan kichraytirilgan rasm (fon oqimida). Buzuq bo'lsa `null`. */
fun decodeSampled(bytes: ByteArray, maxPx: Int): Bitmap? {
    val b = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, b)
    return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options(sampleFor(b.outWidth, b.outHeight, maxPx)))
}

/** Fayldan kichraytirilgan rasm (fon oqimida). */
fun decodeFileSampled(path: String, maxPx: Int): Bitmap? {
    val b = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(path, b)
    return BitmapFactory.decodeFile(path, options(sampleFor(b.outWidth, b.outHeight, maxPx)))
}

/** Baytlardan rasm: dekodlash fon oqimida, natija xotirada eslab qolinadi (ro'yxat qaytib aylantirilganda qayta dekodlanmaydi). */
@Composable
fun rememberDecoded(bytes: ByteArray?, maxPx: Int = 720): ImageBitmap? {
    if (bytes == null) return null
    val st by produceState(initialValue = memo.get(System.identityHashCode(bytes))?.takeIf { it.ref.get() === bytes }?.bmp, bytes, maxPx) {
        if (value == null) {
            val r = withContext(Dispatchers.Default) { runCatching { decodeSampled(bytes, maxPx) }.getOrNull() }?.asImageBitmap()
            if (r != null) memo.put(System.identityHashCode(bytes), Entry(WeakReference(bytes), r))
            value = r
        }
    }
    return st
}

/** Fayldan rasm: o'qish va dekodlash fon oqimida. */
@Composable
fun rememberDecodedFile(file: File?, maxPx: Int = 720): ImageBitmap? {
    if (file == null) return null
    val st by produceState<ImageBitmap?>(initialValue = null, file.absolutePath, maxPx) {
        value = withContext(Dispatchers.IO) { runCatching { decodeFileSampled(file.absolutePath, maxPx) }.getOrNull() }?.asImageBitmap()
    }
    return st
}

/** Animatsiyali WebP/GIF drawable (API 28+): `ImageDecoder` fon oqimida. */
@Composable
fun rememberAnimatedDrawable(bytes: ByteArray): Drawable? {
    val st by produceState<Drawable?>(initialValue = null, bytes) {
        value = if (Build.VERSION.SDK_INT < 28) null else withContext(Dispatchers.Default) {
            runCatching { android.graphics.ImageDecoder.decodeDrawable(android.graphics.ImageDecoder.createSource(java.nio.ByteBuffer.wrap(bytes))) }.getOrNull()
        }
    }
    return st
}
