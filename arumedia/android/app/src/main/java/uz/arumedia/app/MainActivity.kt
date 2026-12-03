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

/** Qop qora ekran; pastda ARUMEDIATV'dagidek suzuvchi panel, ichida bitta tugma: "Bosh sahifa". */
@androidx.compose.runtime.Composable
private fun Root() {
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        val shape = RoundedCornerShape(28.dp)
        BoxWithConstraints(
            Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(horizontal = 12.dp, vertical = 12.dp)
                .fillMaxWidth()
                .shadow(16.dp, shape, ambientColor = Color.Black, spotColor = Color.Black)
                .background(Surface, shape)
                .border(1.dp, Border, shape)
                .padding(horizontal = 6.dp, vertical = 10.dp),
        ) {
            val pillShape = RoundedCornerShape(20.dp)
            // Tugma kengligi: kelajakda 5 tugma sig'adigan joy (panel kengligining 1/5 qismi).
            Column(
                Modifier
                    .width(maxWidth / 5 - 8.dp)
                    .height(52.dp)
                    .padding(start = 4.dp)
                    .shadow(8.dp, pillShape, ambientColor = Accent, spotColor = Accent)
                    .background(Brush.linearGradient(listOf(Accent, Accent2)), pillShape),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                HomeGlyph(Modifier.size(22.dp).graphicsLayer { scaleX = 1.22f; scaleY = 1.22f })
                Text("Bosh sahifa", maxLines = 1, fontSize = 9.sp, fontWeight = FontWeight.SemiBold, color = Color.White, modifier = Modifier.padding(top = 3.dp))
            }
        }
    }
}

/** To'ldirilgan "uy" belgisi (Material Home, 24x24). */
@androidx.compose.runtime.Composable
private fun HomeGlyph(modifier: Modifier) {
    val path = androidx.compose.runtime.remember { PathParser().parsePathString("M10 20v-6h4v6h5v-8h3L12 3 2 12h3v8z").toPath() }
    Canvas(modifier) {
        val k = size.width / 24f
        val m = androidx.compose.ui.graphics.Matrix().apply { scale(k, k) }
        val p = Path().apply { addPath(path); transform(m) }
        drawPath(p, Color.White)
    }
}
