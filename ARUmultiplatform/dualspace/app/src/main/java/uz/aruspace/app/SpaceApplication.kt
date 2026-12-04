package uz.aruspace.app

import android.app.Application
import android.content.Context
import uz.aruspace.app.engine.Engine

/** UI jarayonida hech narsa qilmaydi; stub jarayonlarda (`:p<N>`) dvigatel ilgaklarini o'rnatadi. */
class SpaceApplication : Application() {
    override fun attachBaseContext(base: Context) {
        super.attachBaseContext(base)
        Engine.onAttach(this)
    }
}
