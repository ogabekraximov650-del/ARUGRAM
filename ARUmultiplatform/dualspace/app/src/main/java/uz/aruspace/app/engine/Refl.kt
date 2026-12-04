package uz.aruspace.app.engine

import java.lang.reflect.Field
import java.lang.reflect.Method

/** Yashirin (hidden) API'larga reflection yordamchilari. Hamma narsa satr nomlari bilan: kompilyatsiya xavfsiz. */
internal object Refl {
    fun cls(name: String): Class<*> = Class.forName(name)

    fun field(c: Class<*>, name: String): Field {
        var k: Class<*>? = c
        while (k != null) {
            try {
                val f = k.getDeclaredField(name)
                f.isAccessible = true
                return f
            } catch (_: NoSuchFieldException) {
            }
            k = k.superclass
        }
        throw NoSuchFieldException("${c.name}.$name")
    }

    fun method(c: Class<*>, name: String, vararg params: Class<*>): Method {
        var k: Class<*>? = c
        while (k != null) {
            try {
                val m = k.getDeclaredMethod(name, *params)
                m.isAccessible = true
                return m
            } catch (_: NoSuchMethodException) {
            }
            k = k.superclass
        }
        throw NoSuchMethodException("${c.name}.$name")
    }

    fun get(o: Any, name: String): Any? = field(o.javaClass, name).get(o)

    fun getStatic(c: Class<*>, name: String): Any? = field(c, name).get(null)

    fun set(o: Any, name: String, v: Any?) = field(o.javaClass, name).set(o, v)

    fun setIn(o: Any?, c: Class<*>, name: String, v: Any?) = field(c, name).set(o, v)

    fun setStatic(c: Class<*>, name: String, v: Any?) = field(c, name).set(null, v)

    /** Maydon bo'lmasa yoki yozib bo'lmasa — false (yiqilmaydi). */
    fun trySet(o: Any, name: String, v: Any?): Boolean =
        try {
            set(o, name, v)
            true
        } catch (_: Throwable) {
            false
        }
}
