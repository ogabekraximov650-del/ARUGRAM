package uz.arumediatv.com

import androidx.compose.runtime.Composable
import uz.arumediatv.com.data.AuthService

/** User build'da admin kodi YO'Q: bu yerda faqat bo'sh o'rinbosarlar (admin kodi `src/admin` da). */
object AdminHost {
    fun createApi(auth: AuthService): Any? = null
    fun clear() {}
    internal fun start(): Any = Unit
}

@Composable
internal fun AdminPageHost(page: Page.Admin, push: (Page) -> Unit, pop: () -> Unit) {
}
