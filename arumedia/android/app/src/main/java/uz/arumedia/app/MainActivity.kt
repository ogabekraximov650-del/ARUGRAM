package uz.arumedia.app

import android.graphics.Color as AndroidColor
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Spacer
import androidx.compose.material3.Text
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import androidx.compose.ui.draw.shadow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.unit.dp

private val Accent = Color(0xFFC2410C)
private val Accent2 = Color(0xFFE2620F)
private val Surface = Color(0xFF101012)
private val Border = Color(0x0FFFFFFF)

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Tizim "majburiy tungi rejim" ranglarni o'zgartirmasin: ekran aynan qop qora bo'lsin.
        if (android.os.Build.VERSION.SDK_INT >= 29) window.decorView.isForceDarkAllowed = false
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
        )
        setContent { Root() }
    }
}

/** Qop qora ekran; pastda suzuvchi panel, ichida bitta bo'rtib turgan (hajmli) tugma: bosh sahifa. */
@androidx.compose.runtime.Composable
private fun Root() {
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        val shape = RoundedCornerShape(28.dp)
        Box(
            Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(horizontal = 12.dp, vertical = 12.dp)
                .fillMaxWidth()
                .shadow(16.dp, shape, ambientColor = Color.Black, spotColor = Color.Black)
                .background(Surface, shape)
                .border(1.dp, Border, shape)
                .padding(vertical = 10.dp),
            contentAlignment = Alignment.Center,
        ) { RaisedTile() }
    }
}

/** Ekrandan bo'rtib chiqqan tugma: gradient, yuqorida yaltiroq qatlam, yorug'/qorong'i chekka, tashqi soya, belgi soyasi bilan. */
@androidx.compose.runtime.Composable
private fun RaisedTile() {
    val shape = RoundedCornerShape(18.dp)
    Box(
        Modifier
            .size(60.dp)
            .shadow(10.dp, shape, ambientColor = Color.Black, spotColor = Color.Black)
            .clip(shape)
            .background(Brush.verticalGradient(listOf(Color(0xFFE2620F), Color(0xFFB8420A))))
            .border(
                1.dp,
                Brush.verticalGradient(listOf(Color.White.copy(alpha = 0.55f), Color.White.copy(alpha = 0.08f), Color.Black.copy(alpha = 0.35f))),
                shape,
            ),
        contentAlignment = Alignment.Center,
    ) {
        // Yuqoridagi yaltiroq qatlam
        Box(
            Modifier
                .align(Alignment.TopCenter)
                .padding(horizontal = 3.dp, vertical = 2.dp)
                .fillMaxWidth()
                .height(27.dp)
                .clip(RoundedCornerShape(15.dp, 15.dp, 12.dp, 12.dp))
                .background(Brush.verticalGradient(listOf(Color.White.copy(alpha = 0.38f), Color.White.copy(alpha = 0.04f)))),
        )
        // Pastki qorong'i qirra
        Box(
            Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .height(14.dp)
                .background(Brush.verticalGradient(listOf(Color.Transparent, Color.Black.copy(alpha = 0.28f)))),
        )
        HomeGlyph(Modifier.size(34.dp))
    }
}

/** To'ldirilgan "uy" belgisi (Material Home, 24x24), tagida yumshoq soya. */
@androidx.compose.runtime.Composable
private fun HomeGlyph(modifier: Modifier) {
    val path = androidx.compose.runtime.remember { PathParser().parsePathString("M10 20v-6h4v6h5v-8h3L12 3 2 12h3v8z").toPath() }
    Canvas(modifier) {
        val k = size.width / 24f
        val m = androidx.compose.ui.graphics.Matrix().apply { scale(k, k) }
        val p = Path().apply { addPath(path); transform(m) }
        val dy = 2.dp.toPx()
        translate(0f, dy) { drawPath(p, Color.Black.copy(alpha = 0.40f)) }
        drawPath(p, Color.White)
    }
}
