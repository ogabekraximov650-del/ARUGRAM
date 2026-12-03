package uz.arumedia.app

import android.graphics.Color as AndroidColor
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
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

private val Accent = Color(0xFFE2620F)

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

/** Qop qora ekran; pastda faqat bitta tugmali panel: bosh sahifa. */
@androidx.compose.runtime.Composable
private fun Root() {
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        Box(
            Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(bottom = 14.dp)
                .clip(RoundedCornerShape(50))
                .background(Color(0xFF151517))
                .padding(horizontal = 30.dp, vertical = 14.dp),
        ) { HomeGlyph() }
    }
}

@androidx.compose.runtime.Composable
private fun HomeGlyph() {
    Canvas(Modifier.size(28.dp)) {
        val s = size.width
        val w = s * 0.085f
        val p = Path().apply {
            moveTo(s * 0.14f, s * 0.48f)
            lineTo(s * 0.50f, s * 0.16f)
            lineTo(s * 0.86f, s * 0.48f)
            moveTo(s * 0.24f, s * 0.42f)
            lineTo(s * 0.24f, s * 0.84f)
            lineTo(s * 0.76f, s * 0.84f)
            lineTo(s * 0.76f, s * 0.42f)
        }
        drawPath(p, Accent, style = Stroke(width = w, cap = StrokeCap.Round, join = StrokeJoin.Round))
        drawLine(Accent, Offset(s * 0.42f, s * 0.84f), Offset(s * 0.42f, s * 0.60f), strokeWidth = w, cap = StrokeCap.Round)
        drawLine(Accent, Offset(s * 0.58f, s * 0.84f), Offset(s * 0.58f, s * 0.60f), strokeWidth = w, cap = StrokeCap.Round)
        drawLine(Accent, Offset(s * 0.42f, s * 0.60f), Offset(s * 0.58f, s * 0.60f), strokeWidth = w, cap = StrokeCap.Round)
    }
}
