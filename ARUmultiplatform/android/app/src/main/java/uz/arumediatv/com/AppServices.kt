package uz.arumediatv.com

import android.content.Context
import uz.arumediatv.com.core.RustCore
import uz.arumediatv.com.core.SecureStore
import uz.arumediatv.com.data.AuthService
import uz.arumediatv.com.data.ImageStore
import uz.arumediatv.com.data.LibraryStore
import uz.arumediatv.com.data.MyStatsStore
import uz.arumediatv.com.data.SyncQueue
import uz.arumediatv.com.data.BillingStore
import uz.arumediatv.com.data.LocalOverlay
import uz.arumediatv.com.data.SeasonRepository
import uz.arumediatv.com.data.WatchProgress
import uz.arumediatv.com.data.PublicRepository
import uz.arumediatv.com.data.VideoCache
import uz.arumediatv.com.data.UnreadBadge
import uz.arumediatv.com.data.TrafficMeter
import uz.arumediatv.com.data.PackStore
import kotlinx.coroutines.launch
import java.io.File
import uz.arumediatv.com.data.DownloadManager
import uz.arumediatv.com.data.DownloadsIndex
import uz.arumediatv.com.data.SeasonsRepository
import uz.arumediatv.com.data.SeasonsStore
import uz.arumediatv.com.data.TelegramService

/** Ilova bo'ylab yagona xizmatlar (qo'lda "dependency injection"): `AruApplication` yaratadi. */
object AppServices {
    lateinit var secure: SecureStore
        private set
    lateinit var auth: AuthService
        private set
    lateinit var telegram: TelegramService
        private set
    lateinit var images: ImageStore
    lateinit var thumbs: uz.arumediatv.com.data.ThumbStore
    lateinit var offlineLib: uz.arumediatv.com.data.OfflineLibrary
        private set
    lateinit var seasons: SeasonsStore
        private set
    lateinit var library: LibraryStore
        private set
    lateinit var sync: SyncQueue
        private set
    lateinit var billing: BillingStore
        private set
    lateinit var seasonData: SeasonRepository
        private set
    lateinit var progress: WatchProgress
        private set
    lateinit var publicData: PublicRepository
        private set
    lateinit var videoCache: VideoCache
        private set
    lateinit var unread: UnreadBadge
        private set
    lateinit var traffic: TrafficMeter
        private set
    /** Pleyer ochiq turgan ekranlar soni: shu paytda orqa fondagi kadr yaratish to'xtaydi (tarmoq faqat videoniki). */
    val playerBusy = java.util.concurrent.atomic.AtomicInteger(0)
    lateinit var packs: PackStore
    lateinit var tgStickers: uz.arumediatv.com.data.TgStickerStore
        private set
    /** Admin API (faqat admin build'da; user build'da null). */
    var adminApi: Any? = null
        private set

    /** Hisob almashtirilganda xotiradagi hisobga bog'liq holat tozalanadi (fayllar `AccountSwitcher` da ko'chadi). */
    fun resetAccountMemory() {
        library.clear()
        myStats.clear()
        billing.clear()
        unread.clear()
        packs.reset()
    }

    fun trafficOrNull(): TrafficMeter? = if (::traffic.isInitialized) traffic else null
    fun authOrNull(): AuthService? = if (::auth.isInitialized) auth else null
    lateinit var downloads: DownloadManager
        private set
    lateinit var downloadsIndex: DownloadsIndex
        private set
    lateinit var appContext: Context
        private set
    lateinit var myStats: MyStatsStore
        private set

    @Volatile
    var ready = false
        private set

    /** Asosiy kalit (shifrlash) Keystore ichida saqlanadi; Rust yadrosiga ilova ochilganda beriladi. */
    fun init(app: Context) {
        if (ready) return
        val ctx = app.applicationContext
        uz.arumediatv.com.core.Perf.init(ctx)
        secure = SecureStore(ctx)
        if (RustCore.load()) {
            RustCore.setAppVersion(BuildConfig.APP_VERSION)
            // Kalit HECH QACHON ustidan yozilmaydi: o'qib bo'lmasa (Keystore vaqtincha ishlamadi) yangisi yaratilmaydi —
            // aks holda Telegram sessiyasi va boshqa shifrlangan fayllar butunlay yo'qolardi.
            var hex = secure.getString("master_key_v1")
            if ((hex == null || hex.length != 64) && !secure.has("master_key_v1")) {
                hex = RustCore.generateMasterKey()
                if (hex.length == 64 && !secure.putString("master_key_v1", hex)) hex = ""
            }
            if (hex != null && hex.length == 64) RustCore.setMasterKey(hex)
        }
        auth = AuthService(secure)
        // UZ: sessiya tugasa (baza tozalangan, chiqish) — chat/kutubxona/izoh/navbat nusxalari ham o'chadi: eski ma'lumot ko'rinib qolmasin.
        // EN/RU: when the session ends, wipe the user-bound local copies so stale data does not linger on screen.
        auth.onSessionEnded = {
            try {
                File(ctx.filesDir, "cache").listFiles()?.filter { f -> f.name.startsWith("chat_") || f.name.startsWith("comments_") || f.name == "library.json" || f.name == "sync_queue.bin" }?.forEach { f -> f.delete() }
            } catch (_: Exception) {
            }
        }
        telegram = TelegramService(ctx, auth, secure)
        images = ImageStore(ctx, telegram)
        seasons = SeasonsStore(SeasonsRepository(ctx)) { sx -> LocalOverlay.list(sx, sync.pendingRatingChanges(), sync.pendingHistory()) }
        library = LibraryStore(ctx, auth)
        sync = SyncQueue(ctx, auth)
        myStats = MyStatsStore(ctx, auth)
        billing = BillingStore(ctx, auth)
        seasonData = SeasonRepository(ctx, auth, { sync }, { library }, { seasons })
        progress = WatchProgress(ctx)
        publicData = PublicRepository(ctx, auth)
        videoCache = VideoCache(ctx)
        unread = UnreadBadge(auth)
        traffic = TrafficMeter(ctx, auth)
        thumbs = uz.arumediatv.com.data.ThumbStore(ctx, telegram, videoCache)
        tgStickers = uz.arumediatv.com.data.TgStickerStore(ctx)
        packs = PackStore(ctx, auth, telegram, { sync })
        adminApi = AdminHost.createApi(auth)
        sync.trafficPending = { traffic.pendingBytes }
        sync.onTrafficReported = { traffic.markReported(it) }
        traffic.onNeedFlush = { sync.flushAsync(force = true) }
        traffic.start()
        downloads = DownloadManager(ctx, telegram, videoCache)
        downloadsIndex = DownloadsIndex(ctx, downloads)
        offlineLib = uz.arumediatv.com.data.OfflineLibrary(downloadsIndex)
        appContext = ctx
        auth.onSettings = { hidden, acct -> sync.putSettings(hidden, acct) }
        auth.hasPendingSettings = { sync.hasPendingSettings }
        watchNetwork(ctx)
        ready = true
    }

    /**
     * UZ: internet qaytishini DARHOL payqaydi: tarmoq qaytganda (onAvailable / tekshirilgan imkoniyat) va oflaynda har 3 soniyada ro'yxat
     * jimgina qayta olinadi — "Offline" belgisi o'z-o'zidan yo'qoladi, kutilayotgan yozuvlar yuboriladi.
     * EN: detects connectivity returning at once (callback + 3 s retry while offline), refreshes the list and flushes the sync queue.
     */
    private fun watchNetwork(ctx: Context) {
        val scope = kotlinx.coroutines.CoroutineScope(kotlinx.coroutines.SupervisorJob() + kotlinx.coroutines.Dispatchers.IO)
        val gate = kotlinx.coroutines.sync.Mutex()
        fun recover() {
            scope.launch {
                if (!gate.tryLock()) return@launch
                try {
                    if (seasons.state.value.offline) seasons.refreshQuiet()
                    sync.flushAsync(force = false)
                } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (_: Exception) {
                } finally { gate.unlock() }
            }
        }
        try {
            val cm = ctx.getSystemService(Context.CONNECTIVITY_SERVICE) as android.net.ConnectivityManager
            cm.registerDefaultNetworkCallback(object : android.net.ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: android.net.Network) = recover()
                override fun onCapabilitiesChanged(network: android.net.Network, caps: android.net.NetworkCapabilities) {
                    if (caps.hasCapability(android.net.NetworkCapabilities.NET_CAPABILITY_VALIDATED)) recover()
                }
            })
        } catch (_: Exception) {
        }
        scope.launch {
            while (true) {
                kotlinx.coroutines.delay(3_000)
                if (seasons.state.value.offline) recover()
            }
        }
    }
}
