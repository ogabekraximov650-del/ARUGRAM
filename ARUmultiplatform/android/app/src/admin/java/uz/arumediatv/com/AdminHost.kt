package uz.arumediatv.com

import uz.arumediatv.com.admin
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import uz.arumediatv.com.data.AdminApi
import uz.arumediatv.com.data.AuthService
import uz.arumediatv.com.ui.admin.AdminAnimeEditScreen
import uz.arumediatv.com.ui.admin.AdminAnimeScreen
import uz.arumediatv.com.ui.admin.AdminAppScreen
import uz.arumediatv.com.ui.admin.AdminChannelAddScreen
import uz.arumediatv.com.ui.admin.AdminChannelsScreen
import uz.arumediatv.com.ui.admin.AdminCookieScreen
import uz.arumediatv.com.ui.admin.AdminDbScreen
import uz.arumediatv.com.ui.admin.AdminEncodeScreen
import uz.arumediatv.com.ui.admin.AdminEpisodeEditScreen
import uz.arumediatv.com.ui.admin.AdminEpisodesScreen
import uz.arumediatv.com.ui.admin.AdminHubScreen
import uz.arumediatv.com.ui.admin.AdminKeep
import uz.arumediatv.com.ui.admin.AdminPacksScreen
import uz.arumediatv.com.ui.admin.AdminReportsScreen
import uz.arumediatv.com.ui.admin.AdminSeasonEditScreen
import uz.arumediatv.com.ui.admin.AdminSeasonsScreen
import uz.arumediatv.com.ui.admin.AdminSection
import uz.arumediatv.com.ui.admin.AdminStatsScreen
import uz.arumediatv.com.ui.admin.AdminThreadsScreen
import uz.arumediatv.com.ui.admin.AdminTranslatorEditScreen
import uz.arumediatv.com.ui.admin.AdminTranslatorsScreen
import uz.arumediatv.com.ui.admin.AdminUsersScreen
import uz.arumediatv.com.ui.support.SupportChatScreen

/** Admin API (admin build'da har doim bor). */
val AppServices.admin: AdminApi get() = adminApi as AdminApi

/** Admin ekranlari marshruti (faqat admin build'da). */
internal sealed interface AdminRoute {
    data object Hub : AdminRoute
    data object Threads : AdminRoute
    data object Users : AdminRoute
    data object Reports : AdminRoute
    data object Db : AdminRoute
    data object Channels : AdminRoute
    data object ChannelAdd : AdminRoute
    data object Packs : AdminRoute
    data object Stats : AdminRoute
    data object App : AdminRoute
    data object Cookie : AdminRoute
    data object Translators : AdminRoute
    data object Encode : AdminRoute
    data class TranslatorEdit(val translator: org.json.JSONObject?) : AdminRoute
    data class Anime(val translator: org.json.JSONObject) : AdminRoute
    data class AnimeEdit(val anime: org.json.JSONObject?, val translatorId: Long) : AdminRoute
    data class Seasons(val anime: org.json.JSONObject) : AdminRoute
    data class SeasonEdit(val animeId: Long, val season: org.json.JSONObject?) : AdminRoute
    data class Episodes(val anime: org.json.JSONObject, val season: org.json.JSONObject) : AdminRoute
    data class EpisodeEdit(val animeId: Long, val seasonId: Long, val episode: org.json.JSONObject?) : AdminRoute
    data class Chat(val userId: Long, val name: String) : AdminRoute
}

object AdminHost {
    fun createApi(auth: AuthService): Any = AdminApi(auth)
    fun clear() = AdminKeep.clear()
    internal fun start(): Any = AdminRoute.Hub
}

@Composable
internal fun AdminPageHost(page: Page.Admin, push: (Page) -> Unit, pop: () -> Unit) {
    val ctx = LocalContext.current
    fun go(r: AdminRoute) = push(Page.Admin(r))
    when (val r = page.route as AdminRoute) {
        AdminRoute.Hub -> AdminHubScreen(onBack = pop, onOpen = { s ->
            when (s) {
                AdminSection.CHATS -> go(AdminRoute.Threads)
                AdminSection.USERS -> go(AdminRoute.Users)
                AdminSection.REPORTS -> go(AdminRoute.Reports)
                AdminSection.DB -> go(AdminRoute.Db)
                AdminSection.CHANNELS -> go(AdminRoute.Channels)
                AdminSection.PACKS -> go(AdminRoute.Packs)
                AdminSection.STATS -> go(AdminRoute.Stats)
                AdminSection.APP -> go(AdminRoute.App)
                AdminSection.COOKIE -> go(AdminRoute.Cookie)
                AdminSection.ANIME -> go(AdminRoute.Translators)
                AdminSection.ENCODE -> go(AdminRoute.Encode)
                else -> android.widget.Toast.makeText(ctx, "${s.title}: keyingi qadamda", android.widget.Toast.LENGTH_SHORT).show()
            }
        })
        AdminRoute.Threads -> AdminThreadsScreen(onBack = pop, onOpenThread = { t -> go(AdminRoute.Chat(t.userId, t.name)) })
        AdminRoute.Users -> AdminUsersScreen(onBack = pop, onOpenProfile = { id -> push(Page.PublicUser(id)) }, onOpenChat = { id, n -> go(AdminRoute.Chat(id, n)) })
        AdminRoute.Db -> AdminDbScreen(onBack = pop)
        AdminRoute.Reports -> AdminReportsScreen(onBack = pop, onOpenProfile = { id -> if (id > 0) push(Page.PublicUser(id)) })
        AdminRoute.Channels -> AdminChannelsScreen(onBack = pop, onAdd = { go(AdminRoute.ChannelAdd) })
        AdminRoute.ChannelAdd -> AdminChannelAddScreen(onBack = pop, onDone = pop)
        AdminRoute.Packs -> AdminPacksScreen(onBack = pop)
        AdminRoute.Stats -> AdminStatsScreen(onBack = pop)
        AdminRoute.App -> AdminAppScreen(onBack = pop)
        AdminRoute.Cookie -> AdminCookieScreen(onBack = pop)
        AdminRoute.Encode -> AdminEncodeScreen(onBack = pop)
        AdminRoute.Translators -> AdminTranslatorsScreen(onBack = pop, onOpen = { t -> go(AdminRoute.Anime(t)) }, onEdit = { t -> go(AdminRoute.TranslatorEdit(t)) })
        is AdminRoute.TranslatorEdit -> AdminTranslatorEditScreen(r.translator, onBack = pop, onDone = pop)
        is AdminRoute.Anime -> AdminAnimeScreen(r.translator, onBack = pop, onOpenAnime = { a -> go(AdminRoute.Seasons(a)) }, onEdit = { a -> go(AdminRoute.AnimeEdit(a, r.translator.optLong("id"))) })
        is AdminRoute.AnimeEdit -> AdminAnimeEditScreen(r.anime, r.translatorId, onBack = pop, onDone = pop)
        is AdminRoute.Seasons -> AdminSeasonsScreen(r.anime, onBack = pop, onOpenSeason = { s -> go(AdminRoute.Episodes(r.anime, s)) }, onEdit = { s -> go(AdminRoute.SeasonEdit(r.anime.optLong("id"), s)) })
        is AdminRoute.SeasonEdit -> AdminSeasonEditScreen(r.animeId, r.season, onBack = pop, onDone = pop)
        is AdminRoute.Episodes -> AdminEpisodesScreen(r.anime, r.season, onBack = pop, onEdit = { e -> go(AdminRoute.EpisodeEdit(r.anime.optLong("id"), r.season.optLong("season_id"), e)) })
        is AdminRoute.EpisodeEdit -> AdminEpisodeEditScreen(r.animeId, r.seasonId, r.episode, onBack = pop, onDone = pop)
        is AdminRoute.Chat -> SupportChatScreen(userId = r.userId, title = r.name, onBack = pop)
    }
}
