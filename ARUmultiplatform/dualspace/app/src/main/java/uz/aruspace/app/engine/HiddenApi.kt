package uz.aruspace.app.engine

import java.lang.reflect.Method

/**
 * Android 9+ "yashirin API" cheklovini olib tashlaydi (meta-reflection: `VMRuntime.setHiddenApiExemptions`).
 * Android 10 da sinalgan usul; yangi versiyalarda ishlamasligi mumkin — shunda `false` qaytadi va jurnalga yoziladi.
 */
object HiddenApi {
    @Volatile
    private var done = false

    @Synchronized
    fun exemptAll(): Boolean {
        if (done) return true
        return try {
            val forName = Class::class.java.getDeclaredMethod("forName", String::class.java)
            val getDeclaredMethod = Class::class.java.getDeclaredMethod(
                "getDeclaredMethod",
                String::class.java,
                arrayOfNulls<Class<*>>(0).javaClass, // Class[].class
            )
            val vmRuntime = forName.invoke(null, "dalvik.system.VMRuntime") as Class<*>
            val getRuntime = getDeclaredMethod.invoke(vmRuntime, "getRuntime", null) as Method
            val setExemptions = getDeclaredMethod.invoke(
                vmRuntime,
                "setHiddenApiExemptions",
                arrayOf<Class<*>>(Array<String>::class.java),
            ) as Method
            val runtime = getRuntime.invoke(null)
            setExemptions.invoke(runtime, arrayOf("L"))
            done = true
            true
        } catch (t: Throwable) {
            ELog.e("HiddenApi bypass ishlamadi", t)
            false
        }
    }
}
