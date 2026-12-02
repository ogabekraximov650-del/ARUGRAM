package uz.arumedia.app

import android.graphics.Color as AndroidColor
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
        )
        val ok = Core.load()
        Auth.init(applicationContext)
        ChunkStore.init(applicationContext)
        ThumbLoader.init(applicationContext)
        lifecycleScope.launch { Auth.refresh() }
        setContent {
            val user by Auth.user.collectAsStateWithLifecycle()
            var tab by rememberSaveable { mutableIntStateOf(0) }
            var uploading by rememberSaveable { mutableStateOf(false) }
            var playing by remember { mutableStateOf<Video?>(null) }
            // Suzuvchi panel balandligi + pastki xavfsiz joy: ro'yxatlar panel ostida qolmasin.
            val navSpace = 92.dp + 34.dp
            val u = user
            if (u == null) {
                LoginScreen()
            } else if (playing != null) {
                PlayerScreen(playing!!, onClose = { playing = null })
            } else if (uploading) {
                UploadScreen(onClose = { uploading = false })
            } else Box(Modifier.fillMaxSize()) {
                AuroraBackground()
                if (!ok) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text("Yadro yuklanmadi: ${Core.loadError ?: ""}", color = Palette.Muted, fontSize = 14.sp, modifier = Modifier.padding(24.dp))
                    }
                } else when (tab) {
                    0 -> HomeScreen(navSpace, onPlay = { playing = it })
                    1 -> ReelsScreen(navSpace)
                    else -> ProfileScreen(navSpace, u, onUpload = { uploading = true }, onLogout = { Auth.logout() }, onPlay = { playing = it })
                }
                FloatingNavBar(
                    selected = tab,
                    onSelect = { tab = it },
                    modifier = Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(bottom = 16.dp),
                )
            }
        }
    }
}
