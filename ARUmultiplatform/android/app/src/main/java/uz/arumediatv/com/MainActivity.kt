package uz.arumediatv.com

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.materialIcon
import androidx.compose.material.icons.materialPath
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.border
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.activity.SystemBarStyle
import uz.arumediatv.com.ui.common.FloatingNav
import uz.arumediatv.com.ui.common.FloatingNavHeight
import uz.arumediatv.com.ui.common.LocalBarPad
import uz.arumediatv.com.ui.common.NavItem
import androidx.activity.compose.BackHandler
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.material.icons.filled.Lock
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.input.pointer.pointerInput
import uz.arumediatv.com.ui.billing.BillingScreen
import uz.arumediatv.com.ui.profile.PublicProfileScreen
import uz.arumediatv.com.ui.profile.StatDetailScreen
import uz.arumediatv.com.ui.profile.StatKind
import uz.arumediatv.com.ui.profile.StorageScreen
import uz.arumediatv.com.ui.support.SupportChatScreen
import uz.arumediatv.com.ui.packs.MyPacksScreen
import uz.arumediatv.com.ui.packs.PackDetailScreen
import uz.arumediatv.com.ui.admin.AdminHubScreen
import uz.arumediatv.com.ui.admin.AdminSection
import uz.arumediatv.com.ui.admin.AdminThreadsScreen
import uz.arumediatv.com.ui.admin.AdminUsersScreen
import uz.arumediatv.com.ui.admin.AdminReportsScreen
import uz.arumediatv.com.ui.admin.AdminDbScreen
import uz.arumediatv.com.ui.admin.AdminChannelsScreen
import uz.arumediatv.com.ui.admin.AdminChannelAddScreen
import uz.arumediatv.com.ui.admin.AdminPacksScreen
import uz.arumediatv.com.ui.admin.AdminStatsScreen
import uz.arumediatv.com.ui.admin.AdminAppScreen
import uz.arumediatv.com.ui.admin.AdminCookieScreen
import uz.arumediatv.com.ui.admin.AdminEncodeScreen
import uz.arumediatv.com.ui.admin.AdminAnimeScreen
import uz.arumediatv.com.ui.admin.AdminTranslatorsScreen
import uz.arumediatv.com.ui.admin.AdminTranslatorEditScreen
import uz.arumediatv.com.ui.admin.AdminAnimeEditScreen
import uz.arumediatv.com.ui.admin.AdminSeasonsScreen
import uz.arumediatv.com.ui.admin.AdminSeasonEditScreen
import uz.arumediatv.com.ui.admin.AdminEpisodesScreen
import uz.arumediatv.com.ui.admin.AdminEpisodeEditScreen
import uz.arumediatv.com.ui.season.SeasonScreen
import kotlinx.coroutines.launch
import uz.arumediatv.com.ui.catalog.CatalogScreen
import uz.arumediatv.com.ui.home.HomeScreen
import uz.arumediatv.com.ui.library.LibraryScreen
import uz.arumediatv.com.ui.login.LoginScreen
import uz.arumediatv.com.ui.login.BotLoginScreen
import uz.arumediatv.com.ui.profile.EditProfileScreen
import uz.arumediatv.com.ui.profile.ProfileScreen
import uz.arumediatv.com.ui.profile.SessionsScreen
import uz.arumediatv.com.ui.profile.SettingsScreen
import uz.arumediatv.com.ui.search.SearchScreen
import uz.arumediatv.com.ui.theme.AruColors
import uz.arumediatv.com.ui.theme.AruTheme

/** Papka belgisi (Flutter'dagi Kutubxona tugmasi). `icons-core` da yo'q, shuning uchun qo'lda chizilgan. */
private val FolderIcon: ImageVector = materialIcon(name = "Filled.Folder") {
    materialPath {
        moveTo(10.0f, 4.0f)
        horizontalLineTo(4.0f)
        curveToRelative(-1.1f, 0.0f, -1.99f, 0.9f, -1.99f, 2.0f)
        lineTo(2.0f, 18.0f)
        curveToRelative(0.0f, 1.1f, 0.9f, 2.0f, 2.0f, 2.0f)
        horizontalLineToRelative(16.0f)
        curveToRelative(1.1f, 0.0f, 2.0f, -0.9f, 2.0f, -2.0f)
        verticalLineTo(8.0f)
        curveToRelative(0.0f, -1.1f, -0.9f, -2.0f, -2.0f, -2.0f)
        horizontalLineToRelative(-8.0f)
        lineToRelative(-2.0f, -2.0f)
        close()
    }
}

private data class Tab(val title: String, val icon: ImageVector)

private val tabs = listOf(
    Tab("Bosh sahifa", Icons.Filled.Home),
    Tab("Qidiruv", Icons.Filled.Search),
    Tab("Katalog", uz.arumediatv.com.ui.common.AruIcons.GridView),
    Tab("Kutubxona", FolderIcon),
    Tab("Profil", Icons.Filled.Person),
)

/** Ekranlar stegi (tab ustiga ochiladi). Tablar ostida tirik turadi — qaytganda aylantirish joyi saqlanadi. */
private sealed interface Page {
    data object Login : Page
    data object AddAccount : Page
    data object ChooseLogin : Page
    data class Translator(val t: uz.arumediatv.com.data.Translator) : Page
    data object BotLogin : Page
    data object Edit : Page
    data object Sessions : Page
    data object Settings : Page
    data object Billing : Page
    data object Storage : Page
    data object Support : Page
    data object Packs : Page
    data class PackDetail(val id: Long) : Page
    data object AdminHub : Page
    data object AdminThreads : Page
    data object AdminUsers : Page
    data object AdminReports : Page
    data object AdminDb : Page
    data object AdminChannels : Page
    data object AdminChannelAdd : Page
    data object AdminPacks : Page
    data object AdminStats : Page
    data object AdminApp : Page
    data object AdminCookie : Page
    data object AdminTranslators : Page
    data class AdminTranslatorEdit(val translator: org.json.JSONObject?) : Page
    data class AdminAnime(val translator: org.json.JSONObject) : Page
    data object AdminEncode : Page
    data class AdminAnimeEdit(val anime: org.json.JSONObject?, val translatorId: Long) : Page
    data class AdminSeasons(val anime: org.json.JSONObject) : Page
    data class AdminSeasonEdit(val animeId: Long, val season: org.json.JSONObject?) : Page
    data class AdminEpisodes(val anime: org.json.JSONObject, val season: org.json.JSONObject) : Page
    data class AdminEpisodeEdit(val animeId: Long, val seasonId: Long, val episode: org.json.JSONObject?) : Page
    data class AdminChat(val userId: Long, val name: String) : Page
    data class PublicUser(val id: Long) : Page
    data class Stat(val userId: Long, val kind: StatKind, val owner: String) : Page
    data class AnimeDownloads(val animeId: Long, val seasonId: Long, val title: String) : Page
    data class AnimeHistory(val item: uz.arumediatv.com.data.HistoryItem) : Page
    data class SeasonPage(val season: uz.arumediatv.com.data.Season, val episodeId: Long = 0, val quality: String? = null) : Page
}

class MainActivity : ComponentActivity() {
    override fun onStop() {
        super.onStop()
        // Ilova fonga ketdi: navbatdagi yozuvlar (sozlamalar, sevimlilar...) darhol bitta paket bo'lib yuboriladi.
        if (AppServices.ready) { AppServices.sync.flushAsync(force = true); AppServices.library.flushNow() }
        // Qotish tashxisi hisoboti (Yuklashlar papkasiga): sezilarli qotish bo'lgan bo'lsagina.
        Thread { uz.arumediatv.com.core.JankWatch.dump(applicationContext) }.start()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        uz.arumediatv.com.data.DeepLink.offer(intent)
        uz.arumediatv.com.core.JankWatch.start()
        setContent { AruTheme { AuthGate() } }
    }

    override fun onNewIntent(intent: android.content.Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        uz.arumediatv.com.data.DeepLink.offer(intent)
    }
}

/**
 * Ilova DARHOL bosh sahifa bilan ochiladi (kirish talab qilinmaydi). Kirish va Telegram hisobini ulash — Profil bo'limida
 * («Telegram orqali kirish», «Telegram accountni ulash»); kirish kerak joyda (masalan anime ochish) shu oyna so'raladi.
 */
@Composable
private fun AuthGate() {
    val restored by AppServices.auth.restored.collectAsStateWithLifecycle()
    val epoch by uz.arumediatv.com.data.AccountSwitcher.epoch.collectAsStateWithLifecycle()
    // Hisob almashganda admin ekranlarining eslab qolingan joyi/ma'lumoti tozalanadi.
    androidx.compose.runtime.LaunchedEffect(epoch) { uz.arumediatv.com.ui.admin.AdminKeep.clear() }
    // Hisob almashtirilganda ekran daraxti qayta quriladi, lekin ochiq bo'lim (tab) saqlanadi.
    var tabKeep by androidx.compose.runtime.remember { mutableIntStateOf(0) }
    Box(Modifier.fillMaxSize().background(AruColors.Bg)) {
        // Saqlangan hisob aniqlanmaguncha bo'sh ekran (bosh sahifa «mehmon» holatida miltillamasin).
        if (restored) androidx.compose.runtime.key(epoch) { AruApp(tabKeep) { tabKeep = it } }
        SwitchOverlay()
    }
}

/** Account almashtirish/qo'shishda butun ekran qoplamasi: ilova "chiqib ketgandek" emas, bir tekis ochiladi. */
@Composable
private fun SwitchOverlay() {
    val text by uz.arumediatv.com.data.AccountSwitcher.switching.collectAsStateWithLifecycle()
    androidx.compose.animation.AnimatedVisibility(
        visible = text != null,
        enter = androidx.compose.animation.fadeIn(androidx.compose.animation.core.tween(180)),
        exit = androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(260)),
    ) {
        Box(
            Modifier.fillMaxSize().background(AruColors.Bg).pointerInput(Unit) { detectTapGestures { } },
            contentAlignment = Alignment.Center,
        ) {
            androidx.compose.foundation.layout.Column(horizontalAlignment = Alignment.CenterHorizontally) {
                androidx.compose.foundation.layout.Row {
                    androidx.compose.material3.Text("ARU", color = Color.White, fontSize = 28.sp, fontWeight = androidx.compose.ui.text.font.FontWeight.Black)
                    androidx.compose.material3.Text("MEDIATV", color = AruColors.Accent2, fontSize = 28.sp, fontWeight = androidx.compose.ui.text.font.FontWeight.Black)
                }
                androidx.compose.foundation.layout.Spacer(Modifier.height(18.dp))
                androidx.compose.material3.CircularProgressIndicator(color = AruColors.Accent, strokeWidth = 2.dp, modifier = Modifier.size(28.dp))
                androidx.compose.foundation.layout.Spacer(Modifier.height(14.dp))
                androidx.compose.material3.Text(text.orEmpty(), color = Color.White.copy(alpha = 0.6f), fontSize = 13.sp)
            }
        }
    }
}

@Composable
private fun AruApp(initialTab: Int, onTab: (Int) -> Unit) {
    var tab by rememberSaveable { mutableIntStateOf(initialTab) }
    androidx.compose.runtime.SideEffect { onTab(tab) }
    val stack = remember { mutableStateListOf<Page>() }
    val snack = remember { SnackbarHostState() }
    val ctx = androidx.compose.ui.platform.LocalContext.current
    fun push(p: Page) { stack.add(p) }
    fun pop() { if (stack.isNotEmpty()) stack.removeAt(stack.lastIndex) }
    var askLogin by remember { mutableStateOf(false) }
    // Jonli yangilanish: anime/bo'lim/qism o'zgarsa bosh sahifa va katalog ro'yxati bir necha soniyada yangilanadi (ekran ko'rinib turganda).
    uz.arumediatv.com.data.LiveEffect("content") { AppServices.seasons.refreshQuiet() }
    // Oldingi safar Rust ichida halokat bo'lgan bo'lsa — sababi ko'rsatiladi (Flutter `_showLastCrash`).
    var crashText by remember { mutableStateOf<String?>(null) }
    androidx.compose.runtime.LaunchedEffect(Unit) {
        val f = java.io.File(ctx.filesDir, "last_crash.txt")
        crashText = try { if (f.exists()) f.readText().also { f.delete() }.takeIf { it.isNotBlank() } else null } catch (_: Exception) { null }
    }
    // Ilova oldingi planga qaytganda hisob ma'lumoti (5 daqiqada bir marta) yangilanadi.
    val lifecycleOwner = androidx.lifecycle.compose.LocalLifecycleOwner.current
    val resumeScope = androidx.compose.runtime.rememberCoroutineScope()
    androidx.compose.runtime.DisposableEffect(lifecycleOwner) {
        var last = System.currentTimeMillis()
        val ob = androidx.lifecycle.LifecycleEventObserver { _, e ->
            if (e == androidx.lifecycle.Lifecycle.Event.ON_RESUME && System.currentTimeMillis() - last > 5 * 60_000L) {
                last = System.currentTimeMillis()
                if (AppServices.auth.isLoggedIn) resumeScope.launch { AppServices.auth.refresh() }
            }
        }
        lifecycleOwner.lifecycle.addObserver(ob)
        onDispose { lifecycleOwner.lifecycle.removeObserver(ob) }
    }
    // Havola (arumediatvuz.pages.dev/s/...) orqali kelgan: ro'yxat yuklangach va kirilgan bo'lsa shu qism ochiladi (kirilmagan bo'lsa kirish so'raladi, havola saqlanib turadi).
    val link by uz.arumediatv.com.data.DeepLink.pending.collectAsStateWithLifecycle()
    val seasonsState by AppServices.seasons.state.collectAsStateWithLifecycle()
    LaunchedEffect(link, seasonsState.items, AppServices.auth.isLoggedIn) {
        val t = link ?: return@LaunchedEffect
        AppServices.seasons.ensureLoaded()
        if (!AppServices.auth.isLoggedIn) { askLogin = true; return@LaunchedEffect }
        val season = seasonsState.items.firstOrNull { it.animeId == t.animeId && it.seasonId == t.seasonId }
        if (season != null) {
            uz.arumediatv.com.data.DeepLink.consume()
            stack.clear()
            push(Page.SeasonPage(season, episodeId = t.episodeId))
        } else if (!seasonsState.loading) {
            uz.arumediatv.com.data.DeepLink.consume()
            android.widget.Toast.makeText(ctx, "Havola topilmadi", android.widget.Toast.LENGTH_SHORT).show()
        }
    }
    val openSeason: (uz.arumediatv.com.data.Season) -> Unit = { if (!AppServices.auth.isLoggedIn) askLogin = true else push(Page.SeasonPage(it)) }
    // Kirish kerak joyda: Telegram bot orqali kirish (token -> Telegram ilovasini tanlash -> Start). Telegram hisobini ulash — Profilda.
    val login = { push(Page.ChooseLogin) }
    BackHandler(enabled = stack.isNotEmpty()) { pop() }
    // "Account qo'shish" dan keyin ilova qayta ochilgan: kirish oynasi darhol ochiladi.
    LaunchedEffect(Unit) { if (uz.arumediatv.com.data.AccountSwitcher.consumeOpenAdd()) push(Page.AddAccount) }
    // Kirilgach emoji shrifti fonda tayyorlanadi (chat va izohlarda ham Telegram emojisi ko'rinsin).
    LaunchedEffect(Unit) {
        kotlinx.coroutines.delay(4000)
        uz.arumediatv.com.ui.packs.EmojiFonts.ensure()
        uz.arumediatv.com.vd.VdChat.trim(ctx)
    }
    crashText?.let { t ->
        androidx.compose.material3.AlertDialog(
            onDismissRequest = { crashText = null },
            title = { androidx.compose.material3.Text("Ilova oldingi safar xato bilan yopilgan") },
            text = { androidx.compose.material3.Text(t, fontSize = 12.sp, modifier = Modifier.verticalScroll(androidx.compose.foundation.rememberScrollState())) },
            confirmButton = { androidx.compose.material3.TextButton(onClick = { crashText = null }) { androidx.compose.material3.Text("Yopish") } },
            containerColor = AruColors.Surface,
        )
    }
    if (askLogin) {
        androidx.compose.material3.AlertDialog(
            onDismissRequest = { askLogin = false },
            icon = { androidx.compose.material3.Icon(androidx.compose.material.icons.Icons.Filled.Lock, null, tint = AruColors.Accent) },
            text = { androidx.compose.material3.Text("Anime ko'rish uchun avval accountga kiring.") },
            confirmButton = { androidx.compose.material3.TextButton(onClick = { askLogin = false; push(Page.ChooseLogin) }) { androidx.compose.material3.Text("Accountga kirish") } },
            dismissButton = { androidx.compose.material3.TextButton(onClick = { askLogin = false }) { androidx.compose.material3.Text("Bekor qilish") } },
            containerColor = AruColors.Surface,
        )
    }
    // Admin xabari yozgan bo'lsa Profil tugmasida nuqta; har 30 soniyada arzon so'rov (faqat o'qilmaganlar soni).
    val unreadUser by AppServices.unread.count.collectAsStateWithLifecycle()
    val me by AppServices.auth.user.collectAsStateWithLifecycle()
    androidx.compose.runtime.LaunchedEffect(me?.id) {
        while (me != null) {
            AppServices.unread.refresh()
            kotlinx.coroutines.delay(30_000)
        }
    }
    val statusTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val navBottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    // Menyu: balandligi 68dp + pastki chekka 12dp + navigatsiya paneli. Kontent shuning ostigacha cho'ziladi.
    val barPad = PaddingValues(top = statusTop, bottom = navBottom + BAR_HEIGHT + 12.dp)
    Box(Modifier.fillMaxSize().background(AruColors.Bg)) {
        CompositionLocalProvider(LocalBarPad provides barPad) {
            when (tab) {
                0 -> HomeScreen(onOpenSeason = openSeason, onLogin = login)
                1 -> SearchScreen(onOpenSeason = openSeason)
                2 -> CatalogScreen(onOpenSeason = openSeason, onOpenTranslator = { push(Page.Translator(it)) })
                3 -> LibraryScreen(onOpenSeason = openSeason, onLogin = login, onOpenDownload = { s, e, q -> push(Page.SeasonPage(s, e, q)) }, onOpenAnimeHistory = { push(Page.AnimeHistory(it)) }, onOpenAnimeDownloads = { d -> push(Page.AnimeDownloads(d.animeId, d.seasonId, d.title)) })
                4 -> ProfileScreen(
                    onLogin = { push(Page.Login) },
                    onBotLogin = login,
                    onEdit = { push(Page.Edit) },
                    onSessions = { push(Page.Sessions) },
                    onSettings = { push(Page.Settings) },
                    onBilling = { push(Page.Billing) },
                    onStorage = { push(Page.Storage) },
                    onSupport = { push(Page.Support) },
                    onPacks = { push(Page.Packs) },
                    onAdmin = { push(Page.AdminHub) },
                    onOpenStat = { k -> AppServices.auth.user.value?.id?.let { push(Page.Stat(it, k, "")) } },
                )
                else -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text("${tabs[tab].title} — tez orada", color = AruColors.TextFaint)
                }
            }
        }
        // Suzuvchi menyu: chetlardan ajralgan yumaloq oyna (Flutter'dagidek), ostidan kontent ko'rinib turadi.
        FloatingNav(
            items = tabs.map { NavItem(it.title, it.icon) },
            selected = tab,
            onSelect = { tab = it },
            badges = if (unreadUser > 0) setOf(4) else emptySet(),
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(start = 16.dp, end = 16.dp, bottom = 12.dp),
        )
        SnackbarHost(
            snack,
            modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = navBottom + BAR_HEIGHT + 20.dp),
        )

        // ── Ekranlar steki: eng ustkisi ko'rinadi ──
        stack.lastOrNull()?.let { page ->
            Box(Modifier.fillMaxSize().background(AruColors.Bg).pointerInput(Unit) { detectTapGestures { } }.then(if (uz.arumediatv.com.core.Immersive.on) Modifier else Modifier.statusBarsPadding().navigationBarsPadding())) {
                when (page) {
                    Page.Login -> LoginScreen(onDone = ::pop, onClose = {
                        // "Account qo'shish" rejimida bekor qilinsa — avvalgi accountga qaytiladi.
                        pop()
                    }, onBot = { pop(); push(Page.BotLogin) })
                    Page.AddAccount -> uz.arumediatv.com.ui.login.AddAccountScreen(
                        onTelegram = { push(Page.BotLogin) },
                        onDone = { pop() },
                        onBack = { if (!uz.arumediatv.com.data.AccountSwitcher.cancelAdd(ctx)) pop() },
                    )
                    is Page.Translator -> uz.arumediatv.com.ui.catalog.TranslatorScreen(page.t, onBack = ::pop, onOpenSeason = openSeason)
                    Page.ChooseLogin -> uz.arumediatv.com.ui.login.AddAccountScreen(
                        onTelegram = { push(Page.BotLogin) },
                        onDone = { pop() },
                        onBack = { pop() },
                        title = "Accountga kirish",
                        subtitle = "Kirish usulini tanlang",
                    )
                    Page.BotLogin -> BotLoginScreen(onDone = { pop(); if (stack.lastOrNull() is Page.AddAccount || stack.lastOrNull() is Page.ChooseLogin) pop() }, onBack = ::pop)
                    Page.Edit -> EditProfileScreen(onBack = ::pop)
                    Page.Sessions -> SessionsScreen(onBack = ::pop)
                    Page.Settings -> SettingsScreen(onBack = ::pop)
                    Page.Billing -> BillingScreen(onBack = ::pop)
                    Page.Storage -> StorageScreen(onBack = ::pop)
                    Page.Support -> SupportChatScreen(userId = null, title = "Admin bilan bog'lanish", onBack = ::pop, onPacks = { push(Page.Packs) })
                    Page.Packs -> MyPacksScreen(onBack = ::pop, onOpenPack = { p -> push(Page.PackDetail(p.id)) })
                    is Page.PackDetail -> PackDetailScreen(page.id, onBack = ::pop)
                    Page.AdminHub -> AdminHubScreen(onBack = ::pop, onOpen = { s ->
                        when (s) {
                            AdminSection.CHATS -> push(Page.AdminThreads)
                            AdminSection.USERS -> push(Page.AdminUsers)
                            AdminSection.REPORTS -> push(Page.AdminReports)
                            AdminSection.DB -> push(Page.AdminDb)
                            AdminSection.CHANNELS -> push(Page.AdminChannels)
                            AdminSection.PACKS -> push(Page.AdminPacks)
                            AdminSection.STATS -> push(Page.AdminStats)
                            AdminSection.APP -> push(Page.AdminApp)
                            AdminSection.COOKIE -> push(Page.AdminCookie)
                            AdminSection.ANIME -> push(Page.AdminTranslators)
                            AdminSection.ENCODE -> push(Page.AdminEncode)
                            else -> android.widget.Toast.makeText(ctx, "${s.title}: keyingi qadamda", android.widget.Toast.LENGTH_SHORT).show()
                        }
                    })
                    Page.AdminThreads -> AdminThreadsScreen(onBack = ::pop, onOpenThread = { t -> push(Page.AdminChat(t.userId, t.name)) })
                    Page.AdminUsers -> AdminUsersScreen(onBack = ::pop, onOpenProfile = { id -> push(Page.PublicUser(id)) }, onOpenChat = { id, n -> push(Page.AdminChat(id, n)) })
                    Page.AdminDb -> AdminDbScreen(onBack = ::pop)
                    Page.AdminReports -> AdminReportsScreen(onBack = ::pop, onOpenProfile = { id -> if (id > 0) push(Page.PublicUser(id)) })
                    Page.AdminChannels -> AdminChannelsScreen(onBack = ::pop, onAdd = { push(Page.AdminChannelAdd) })
                    Page.AdminChannelAdd -> AdminChannelAddScreen(onBack = ::pop, onDone = ::pop)
                    Page.AdminPacks -> AdminPacksScreen(onBack = ::pop)
                    Page.AdminStats -> AdminStatsScreen(onBack = ::pop)
                    Page.AdminApp -> AdminAppScreen(onBack = ::pop)
                    Page.AdminCookie -> AdminCookieScreen(onBack = ::pop)
                    Page.AdminEncode -> AdminEncodeScreen(onBack = ::pop)
                    Page.AdminTranslators -> AdminTranslatorsScreen(onBack = ::pop, onOpen = { t -> push(Page.AdminAnime(t)) }, onEdit = { t -> push(Page.AdminTranslatorEdit(t)) })
                    is Page.AdminTranslatorEdit -> AdminTranslatorEditScreen(page.translator, onBack = ::pop, onDone = ::pop)
                    is Page.AdminAnime -> AdminAnimeScreen(page.translator, onBack = ::pop, onOpenAnime = { a -> push(Page.AdminSeasons(a)) }, onEdit = { a -> push(Page.AdminAnimeEdit(a, page.translator.optLong("id"))) })
                    is Page.AdminAnimeEdit -> AdminAnimeEditScreen(page.anime, page.translatorId, onBack = ::pop, onDone = ::pop)
                    is Page.AdminSeasons -> AdminSeasonsScreen(page.anime, onBack = ::pop, onOpenSeason = { s -> push(Page.AdminEpisodes(page.anime, s)) }, onEdit = { s -> push(Page.AdminSeasonEdit(page.anime.optLong("id"), s)) })
                    is Page.AdminSeasonEdit -> AdminSeasonEditScreen(page.animeId, page.season, onBack = ::pop, onDone = ::pop)
                    is Page.AdminEpisodes -> AdminEpisodesScreen(page.anime, page.season, onBack = ::pop, onEdit = { e -> push(Page.AdminEpisodeEdit(page.anime.optLong("id"), page.season.optLong("season_id"), e)) })
                    is Page.AdminEpisodeEdit -> AdminEpisodeEditScreen(page.animeId, page.seasonId, page.episode, onBack = ::pop, onDone = ::pop)
                    is Page.AdminChat -> SupportChatScreen(userId = page.userId, title = page.name, onBack = ::pop)
                    is Page.PublicUser -> PublicProfileScreen(page.id, onBack = ::pop, onOpenStat = { u, k, o -> push(Page.Stat(u, k, o)) })
                    is Page.Stat -> StatDetailScreen(
                        page.userId, page.kind, page.owner, onBack = ::pop, onOpenSeason = openSeason,
                        onOpenEpisode = { h ->
                            val s = uz.arumediatv.com.data.Season(h.animeId, h.seasonId, h.title, h.sectionNo, 0, h.photoUrl, 0.0, 0, 0, 0, emptyList(), "", null)
                            push(Page.SeasonPage(s, h.epizodId, h.quality.ifEmpty { null }))
                        },
                    )
                    is Page.AnimeDownloads -> uz.arumediatv.com.ui.library.DownloadsAnimeScreen(
                        page.animeId, page.seasonId, page.title, onBack = ::pop,
                        onOpen = { s, e, q -> push(Page.SeasonPage(s, e, q)) },
                    )
                    is Page.AnimeHistory -> uz.arumediatv.com.ui.library.AnimeHistoryScreen(
                        page.item.animeId, page.item.seasonId, page.item.title, onBack = ::pop,
                        onOpenEpisode = { h ->
                            val s = uz.arumediatv.com.data.Season(h.animeId, h.seasonId, h.title, h.sectionNo, 0, h.photoUrl, 0.0, 0, 0, 0, emptyList(), "", null)
                            push(Page.SeasonPage(s, h.epizodId, h.quality.ifEmpty { null }))
                        },
                    )
                    is Page.SeasonPage -> SeasonScreen(
                        season = page.season,
                        onBack = ::pop,
                        onOpenSeason = { s -> pop(); push(Page.SeasonPage(s)) },
                        onOpenBilling = { push(Page.Billing) },
                        onOpenProfile = { id -> if (id > 0) push(Page.PublicUser(id)) },
                        onLogin = { push(Page.Login) },
                        startEpisodeId = page.episodeId,
                        startQuality = page.quality,
                        onPacks = { push(Page.Packs) },
                    )
                }
            }
        }
    }
}

private val BAR_HEIGHT = FloatingNavHeight
