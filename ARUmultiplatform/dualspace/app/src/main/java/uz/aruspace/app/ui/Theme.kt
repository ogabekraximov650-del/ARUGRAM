package uz.aruspace.app.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val Scheme = darkColorScheme(
    primary = Color(0xFF3DD6C6),
    onPrimary = Color(0xFF00201D),
    secondary = Color(0xFF7C9CFF),
    background = Color(0xFF0B1020),
    onBackground = Color(0xFFE6E9F5),
    surface = Color(0xFF121A30),
    onSurface = Color(0xFFE6E9F5),
    surfaceVariant = Color(0xFF1A2440),
    onSurfaceVariant = Color(0xFFA9B2D0),
    error = Color(0xFFFF7A7A),
)

@Composable
fun SpaceTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = Scheme, content = content)
}
