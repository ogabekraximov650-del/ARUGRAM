package uz.aruspace.app.ui

import android.app.Application
import android.content.Context
import android.net.Uri
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uz.aruspace.app.core.DsResult
import uz.aruspace.app.core.InstalledPackage
import uz.aruspace.app.data.HostApp
import uz.aruspace.app.data.SpaceRepository
import uz.aruspace.app.data.VirtualApp
import uz.aruspace.app.engine.Engine

data class SpaceUiState(
    val loading: Boolean = true,
    val apps: List<VirtualApp> = emptyList(),
    val hostApps: List<HostApp> = emptyList(),
    val busy: Set<String> = emptySet(),
    val installingFile: Boolean = false,
    val message: String? = null,
    val engineVersion: String = "",
    val engineError: String? = null,
    val googleAccounts: List<String> = emptyList(),
)

class SpaceViewModel(app: Application) : AndroidViewModel(app) {
    private val repo = SpaceRepository(app)
    private val _state = MutableStateFlow(SpaceUiState())
    val state: StateFlow<SpaceUiState> = _state.asStateFlow()

    val rootPath: String get() = repo.root.absolutePath
    val deviceAbis: List<String> get() = repo.deviceAbis

    init {
        refresh()
    }

    fun refresh() {
        viewModelScope.launch(Dispatchers.IO) {
            val engineError = repo.engineError()
            val version = if (engineError == null) repo.engineVersion() else ""
            when (val r = repo.virtualApps()) {
                is DsResult.Ok -> {
                    val added = r.value.map { it.info.packageName }.toSet()
                    val host = repo.hostApps(added)
                    _state.update {
                        it.copy(
                            loading = false,
                            apps = r.value,
                            hostApps = host,
                            engineVersion = version,
                            engineError = engineError,
                            googleAccounts = Engine.googleAccounts(getApplication()),
                        )
                    }
                }
                is DsResult.Err ->
                    _state.update {
                        it.copy(loading = false, engineVersion = version, engineError = engineError, message = r.message)
                    }
            }
        }
    }

    private fun describe(p: InstalledPackage): String {
        val abi = p.abi ?: "native kutubxonasiz"
        return "Qo'shildi: ${p.packageName} (${p.versionName}, $abi)"
    }

    fun install(host: HostApp) {
        _state.update { it.copy(busy = it.busy + host.packageName) }
        viewModelScope.launch(Dispatchers.IO) {
            val r = repo.install(host.apkPath, host.splits)
            _state.update { s ->
                s.copy(
                    busy = s.busy - host.packageName,
                    message = when (r) {
                        is DsResult.Ok -> describe(r.value)
                        is DsResult.Err -> "Qo'shib bo'lmadi: ${r.message}"
                    },
                )
            }
            refresh()
        }
    }

    fun installUri(uri: Uri) {
        _state.update { it.copy(installingFile = true) }
        viewModelScope.launch(Dispatchers.IO) {
            val r = repo.installFromUri(uri)
            _state.update { s ->
                s.copy(
                    installingFile = false,
                    message = when (r) {
                        is DsResult.Ok -> describe(r.value)
                        is DsResult.Err -> "Qo'shib bo'lmadi: ${r.message}"
                    },
                )
            }
            refresh()
        }
    }

    /** Google xizmatlarini (GMS + GSF) telefondan makonga qo'shadi: virtual ilovalar Google bilan shu nusxa orqali gaplashadi. */
    fun installGoogle() {
        _state.update { it.copy(busy = it.busy + "google") }
        viewModelScope.launch(Dispatchers.IO) {
            val names = listOf("com.google.android.gms", "com.google.android.gsf")
            val lines = names.map { n ->
                when (val r = repo.installSystemPackage(n)) {
                    is DsResult.Ok -> "OK: $n"
                    is DsResult.Err -> "XATO: $n — ${r.message}"
                }
            }
            _state.update { it.copy(busy = it.busy - "google", message = lines.joinToString("\n")) }
            refresh()
        }
    }

    fun remove(pkg: String) {
        viewModelScope.launch(Dispatchers.IO) {
            val r = repo.remove(pkg)
            _state.update {
                it.copy(
                    message = when (r) {
                        is DsResult.Ok -> "Olib tashlandi: $pkg"
                        is DsResult.Err -> "Olib tashlab bo'lmadi: ${r.message}"
                    },
                )
            }
            refresh()
        }
    }

    fun clearData(pkg: String) {
        viewModelScope.launch(Dispatchers.IO) {
            val r = repo.clearData(pkg)
            _state.update {
                it.copy(
                    message = when (r) {
                        is DsResult.Ok -> "Ma'lumot tozalandi: $pkg"
                        is DsResult.Err -> "Tozalab bo'lmadi: ${r.message}"
                    },
                )
            }
        }
    }

    /** Virtual ilovani ochadi (stub activity orqali). */
    fun open(ctx: Context, p: InstalledPackage) {
        // Rust manifest tahlili ishga tushirish activity'sini topmagan bo'lsa — telefondagi haqiqiy ilovadan olamiz
        // (Chrome, Google kabi ilovalarda alias/murakkab manifest bo'lishi mumkin).
        val activity = p.launcherActivity ?: try {
            ctx.packageManager.getLaunchIntentForPackage(p.packageName)?.component?.className
        } catch (_: Throwable) {
            null
        }
        val err = Engine.launch(ctx, p.packageName, activity)
        if (err != null) showMessage(err)
    }

    /** Sozlama: virtual Google xizmatlari orqali hisob qo'shish sahifasini ochadi. */
    private var lastAddAccount = 0L

    fun addGoogleAccount(ctx: Context) {
        val now = System.currentTimeMillis()
        if (now - lastAddAccount < 45_000) {
            showMessage("Google xizmatlari ochilmoqda — kuting, qayta bosmang (45 soniyagacha).")
            return
        }
        lastAddAccount = now
        val err = Engine.launchAddAccount(ctx)
        showMessage(err ?: "Google xizmatlari ochilmoqda — 20-30 soniya kuting, qayta bosmang.")
    }

    fun shareLog(ctx: Context) {
        viewModelScope.launch(Dispatchers.IO) {
            LogShare.share(ctx)?.let { showMessage(it) }
        }
    }

    fun showMessage(text: String) = _state.update { it.copy(message = text) }

    fun messageShown() = _state.update { it.copy(message = null) }
}
