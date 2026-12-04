package uz.aruspace.app.ui

import android.text.format.Formatter
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items as gridItems
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import uz.aruspace.app.data.HostApp
import uz.aruspace.app.data.VirtualApp

@Composable
private fun ScreenTitle(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.headlineSmall,
        color = MaterialTheme.colorScheme.onBackground,
        modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 20.dp, bottom = 12.dp),
    )
}

@Composable
private fun AppIcon(icon: androidx.compose.ui.graphics.ImageBitmap?, size: Int) {
    if (icon != null) {
        Image(
            bitmap = icon,
            contentDescription = null,
            contentScale = ContentScale.Fit,
            modifier = Modifier.size(size.dp).clip(RoundedCornerShape(12.dp)),
        )
    } else {
        Box(
            Modifier.size(size.dp).clip(RoundedCornerShape(12.dp)).padding(0.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text("?", color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

// ───────────────────────── Makon ─────────────────────────

@Composable
fun HomeScreen(
    apps: List<VirtualApp>,
    loading: Boolean,
    onOpen: (VirtualApp) -> Unit,
    onClear: (String) -> Unit,
    onRemove: (String) -> Unit,
) {
    var selected by remember { mutableStateOf<VirtualApp?>(null) }
    Column(Modifier.fillMaxSize()) {
        ScreenTitle(Uz.HOME_TITLE)
        when {
            loading -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
            apps.isEmpty() -> Column(
                Modifier.fillMaxSize().padding(32.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(Uz.HOME_EMPTY_TITLE, style = MaterialTheme.typography.titleMedium)
                Spacer(Modifier.height(8.dp))
                Text(
                    Uz.HOME_EMPTY_BODY,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                )
            }
            else -> LazyVerticalGrid(
                columns = GridCells.Adaptive(96.dp),
                modifier = Modifier.fillMaxSize().padding(horizontal = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                gridItems(apps, key = { it.info.packageName }) { app ->
                    Column(
                        Modifier.clip(RoundedCornerShape(14.dp)).clickable { selected = app }.padding(8.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        AppIcon(app.icon, 56)
                        Spacer(Modifier.height(6.dp))
                        Text(
                            app.label,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                            textAlign = TextAlign.Center,
                            style = MaterialTheme.typography.labelMedium,
                        )
                    }
                }
            }
        }
    }
    selected?.let { app ->
        AppDialog(
            app = app,
            onDismiss = { selected = null },
            onOpen = {
                selected = null
                onOpen(app)
            },
            onClear = {
                selected = null
                onClear(app.info.packageName)
            },
            onRemove = {
                selected = null
                onRemove(app.info.packageName)
            },
        )
    }
}

@Composable
private fun AppDialog(app: VirtualApp, onDismiss: () -> Unit, onOpen: () -> Unit, onClear: () -> Unit, onRemove: () -> Unit) {
    val ctx = LocalContext.current
    val p = app.info
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(app.label) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Line("Paket", p.packageName)
                Line("Versiya", "${p.versionName} (${p.versionCode})")
                Line("ABI", p.abi ?: "native kutubxonasiz")
                Line("Native kutubxonalar", p.nativeLibs.size.toString())
                Line("Hajm", Formatter.formatShortFileSize(ctx, p.sizeBytes))
                Line("Ruxsatlar", p.permissions.size.toString())
                Line("Komponentlar", p.components.toString())
                Line("Ishga tushirish", p.launcherActivity ?: "—")
                Line("Sertifikat SHA-1", p.certSha1 ?: "—")
                Spacer(Modifier.height(8.dp))
                TextButton(onClick = onClear) { Text(Uz.CLEAR_DATA) }
                TextButton(onClick = onRemove) { Text(Uz.REMOVE, color = MaterialTheme.colorScheme.error) }
            }
        },
        confirmButton = { TextButton(onClick = onOpen) { Text(Uz.OPEN) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(Uz.CLOSE) } },
    )
}

@Composable
private fun Line(k: String, v: String) {
    Column {
        Text(k, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(v, style = MaterialTheme.typography.bodySmall, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

// ───────────────────────── Qo'shish ─────────────────────────

@Composable
fun AddScreen(
    hostApps: List<HostApp>,
    loading: Boolean,
    busy: Set<String>,
    installingFile: Boolean,
    onPickFile: () -> Unit,
    onInstall: (HostApp) -> Unit,
) {
    Column(Modifier.fillMaxSize()) {
        ScreenTitle(Uz.ADD_TITLE)
        OutlinedButton(
            onClick = onPickFile,
            enabled = !installingFile,
            modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp),
        ) {
            if (installingFile) {
                CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp)
                Spacer(Modifier.width(8.dp))
                Text(Uz.ADD_INSTALLED)
            } else {
                Text(Uz.ADD_FROM_FILE)
            }
        }
        Spacer(Modifier.height(8.dp))
        when {
            loading -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
            hostApps.isEmpty() -> Text(
                Uz.ADD_NONE,
                modifier = Modifier.padding(20.dp),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            else -> LazyColumn(
                Modifier.fillMaxSize().padding(horizontal = 12.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                items(hostApps, key = { it.packageName }) { app ->
                    Card(
                        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Row(
                            Modifier.padding(12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            AppIcon(app.icon, 40)
                            Spacer(Modifier.width(12.dp))
                            Column(Modifier.weight(1f)) {
                                Text(app.label, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Text(
                                    app.packageName,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            Spacer(Modifier.width(8.dp))
                            if (app.packageName in busy) {
                                CircularProgressIndicator(Modifier.size(24.dp), strokeWidth = 2.dp)
                            } else {
                                Button(onClick = { onInstall(app) }) { Text(Uz.ADD_BUTTON) }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ───────────────────────── Sozlama ─────────────────────────

@Composable
fun SettingsScreen(
    engineVersion: String,
    engineError: String?,
    deviceAbis: List<String>,
    rootPath: String,
    engineSupported: Boolean,
    sdk: Int,
    onShareLog: () -> Unit,
    googleAdded: Boolean,
    googleBusy: Boolean,
    onInstallGoogle: () -> Unit,
    googleAccounts: List<String>,
    onAddGoogleAccount: () -> Unit,
) {
    // Ekran sig'masa aylantiriladi (pastdagi "Jurnalni ulashish" tugmasi ko'rinib qolsin).
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        ScreenTitle(Uz.SETTINGS_TITLE)
        Column(
            Modifier.fillMaxWidth().padding(horizontal = 20.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            InfoCard(
                Uz.ENGINE,
                if (engineError == null) "versiya $engineVersion — ishlayapti" else "YUKLANMADI: $engineError",
                isError = engineError != null,
            )
            InfoCard(
                Uz.ENGINE_TITLE,
                if (engineSupported) "Android $sdk — ishga tushirish qo'llanadi (sinov)" else "Android $sdk — ishga tushirish uchun Android 10+ kerak",
                isError = !engineSupported,
            )
            InfoCard(Uz.DEVICE, "ABI: ${deviceAbis.joinToString(", ")}")
            InfoCard(Uz.STORAGE, rootPath)
            InfoCard(Uz.STATUS_TITLE, Uz.STATUS_BODY)
            InfoCard(
                "Google xizmatlari",
                if (googleAdded) "Makonga qo'shilgan. Ilovada \"Google orqali kirish\" bosilsa, hisob yo'q bo'lsa hisob qo'shish sahifasi ochiladi."
                else "Qo'shilmagan. \"Google orqali kirish\" ishlashi uchun telefondagi Google xizmatlari makonga nusxalanadi (xotira ko'p ketadi).",
            )
            OutlinedButton(onClick = onInstallGoogle, enabled = !googleBusy, modifier = Modifier.fillMaxWidth()) {
                Text(if (googleBusy) "Qo'shilmoqda…" else if (googleAdded) "Google xizmatlarini qayta qo'shish" else "Google xizmatlarini qo'shish")
            }
            InfoCard(
                "Ulangan Google hisoblari",
                if (googleAccounts.isEmpty()) "Hali hisob ulanmagan." else googleAccounts.joinToString("\n"),
            )
            Button(onClick = onAddGoogleAccount, enabled = googleAdded, modifier = Modifier.fillMaxWidth()) {
                Text("Google orqali kirish (hisob ulash)")
            }
            OutlinedButton(onClick = onShareLog, modifier = Modifier.fillMaxWidth()) { Text(Uz.SHARE_LOG) }
            Spacer(Modifier.height(24.dp))
        }
    }
}

@Composable
private fun InfoCard(title: String, body: String, isError: Boolean = false) {
    Card(
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(title, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary)
            Text(
                body,
                style = MaterialTheme.typography.bodyMedium,
                color = if (isError) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface,
            )
        }
    }
}
