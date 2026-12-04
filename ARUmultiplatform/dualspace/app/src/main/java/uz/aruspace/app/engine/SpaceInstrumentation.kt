package uz.aruspace.app.engine

import android.app.Activity
import android.app.Application
import android.app.Instrumentation
import android.content.Context
import android.os.Bundle
import android.os.PersistableBundle

/** Virtual ilova `Context`larini yaratilishi bilan tuzatadi (`ContextPatcher`). Boshqa hamma narsa — standart `Instrumentation`. */
class SpaceInstrumentation : Instrumentation() {
    private fun isGuest(ctx: Context?): Boolean {
        val g = Engine.guestPkg ?: return false
        return ctx != null && ctx.packageName == g
    }

    override fun newApplication(cl: ClassLoader, className: String, context: Context): Application {
        if (isGuest(context)) ContextPatcher.patch(context)
        return super.newApplication(cl, className, context)
    }

    override fun callApplicationOnCreate(app: Application) {
        if (isGuest(app)) {
            ContextPatcher.patch(app)
            Engine.guestPkg?.let { GuestProviders.install(app, it) }
        }
        super.callApplicationOnCreate(app)
    }

    override fun callActivityOnCreate(activity: Activity, icicle: Bundle?) {
        if (isGuest(activity)) ContextPatcher.patch(activity)
        super.callActivityOnCreate(activity, icicle)
    }

    override fun callActivityOnCreate(activity: Activity, icicle: Bundle?, persistentState: PersistableBundle?) {
        if (isGuest(activity)) ContextPatcher.patch(activity)
        super.callActivityOnCreate(activity, icicle, persistentState)
    }
}
