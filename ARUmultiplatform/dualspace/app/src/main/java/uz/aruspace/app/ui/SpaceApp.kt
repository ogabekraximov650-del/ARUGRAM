package uz.aruspace.app.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import uz.aruspace.app.engine.Engine
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel

@Composable
fun SpaceApp(vm: SpaceViewModel = viewModel()) {
    val state by vm.state.collectAsStateWithLifecycle()
    var tab by rememberSaveable { mutableIntStateOf(0) }
    val snackbar = remember { SnackbarHostState() }
    val ctx = LocalContext.current

    // Sozlamaga qaytganda (masalan, hisob qo'shib bo'lgach) holat yangilanadi.
    LaunchedEffect(tab) { if (tab == 2) vm.refresh() }
    androidx.lifecycle.compose.LifecycleResumeEffect(Unit) {
        vm.refresh()
        onPauseOrDispose { }
    }

    LaunchedEffect(state.message) {
        state.message?.let {
            snackbar.showSnackbar(it)
            vm.messageShown()
        }
    }

    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) vm.installUri(uri)
    }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbar) },
        bottomBar = {
            NavigationBar {
                NavigationBarItem(
                    selected = tab == 0,
                    onClick = { tab = 0 },
                    icon = { Icon(Icons.Filled.Home, contentDescription = null) },
                    label = { Text(Uz.TAB_SPACE) },
                )
                NavigationBarItem(
                    selected = tab == 1,
                    onClick = { tab = 1 },
                    icon = { Icon(Icons.Filled.Add, contentDescription = null) },
                    label = { Text(Uz.TAB_ADD) },
                )
                NavigationBarItem(
                    selected = tab == 2,
                    onClick = { tab = 2 },
                    icon = { Icon(Icons.Filled.Settings, contentDescription = null) },
                    label = { Text(Uz.TAB_SETTINGS) },
                )
            }
        },
    ) { pad ->
        val mod = Modifier.padding(pad)
        androidx.compose.foundation.layout.Box(mod) {
            when (tab) {
                0 -> HomeScreen(
                    apps = state.apps,
                    loading = state.loading,
                    onOpen = { app -> vm.open(ctx, app.info) },
                    onClear = vm::clearData,
                    onRemove = vm::remove,
                )
                1 -> AddScreen(
                    hostApps = state.hostApps,
                    loading = state.loading,
                    busy = state.busy,
                    installingFile = state.installingFile,
                    onPickFile = {
                        picker.launch(arrayOf("application/vnd.android.package-archive", "application/octet-stream"))
                    },
                    onInstall = vm::install,
                )
                else -> SettingsScreen(
                    engineVersion = state.engineVersion,
                    engineError = state.engineError,
                    deviceAbis = vm.deviceAbis,
                    rootPath = vm.rootPath,
                    engineSupported = Engine.supported,
                    sdk = android.os.Build.VERSION.SDK_INT,
                    onShareLog = { vm.shareLog(ctx) },
                    googleAdded = state.apps.any { it.info.packageName == "com.google.android.gms" },
                    googleBusy = "google" in state.busy,
                    onInstallGoogle = vm::installGoogle,
                    googleAccounts = state.googleAccounts,
                    onAddGoogleAccount = { vm.addGoogleAccount(ctx) },
                )
            }
        }
    }
}
