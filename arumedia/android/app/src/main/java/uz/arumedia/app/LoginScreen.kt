package uz.arumedia.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

/** Kirish ekrani: faqat "Google bilan kirish" (Telegram hozircha ulanmaydi). */
@Composable
fun LoginScreen(modifier: Modifier = Modifier) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf("") }

    Box(modifier.fillMaxSize()) {
        AuroraBackground()
        Column(
            Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding().padding(32.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Row {
                Text("ARU", color = Palette.Accent, fontSize = 48.sp, fontWeight = FontWeight.ExtraBold)
                Text("media", color = Palette.Text, fontSize = 48.sp, fontWeight = FontWeight.ExtraBold)
            }
            Text(
                "Videolar va qisqa videolar — bir joyda",
                color = Palette.Muted,
                fontSize = 17.sp,
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(top = 10.dp),
            )
            Spacer(Modifier.height(56.dp))
            Row(
                Modifier
                    .fillMaxWidth()
                    .height(60.dp)
                    .clip(RoundedCornerShape(30.dp))
                    .background(if (busy) Palette.Text.copy(alpha = 0.6f) else Palette.Text)
                    .clickable(enabled = !busy) {
                        busy = true
                        error = ""
                        scope.launch {
                            error = Auth.signIn(ctx).orEmpty()
                            busy = false
                        }
                    },
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.Center,
            ) {
                Text("G", color = Color(0xFF4285F4), fontSize = 26.sp, fontWeight = FontWeight.ExtraBold)
                Text(
                    if (busy) "  Kutilmoqda..." else "  Google bilan kirish",
                    color = Palette.Ink,
                    fontSize = 19.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
            if (error.isNotEmpty()) {
                Text(error, color = Color(0xFFFF8A8A), fontSize = 14.sp, textAlign = TextAlign.Center, modifier = Modifier.padding(top = 18.dp))
            }
        }
    }
}
