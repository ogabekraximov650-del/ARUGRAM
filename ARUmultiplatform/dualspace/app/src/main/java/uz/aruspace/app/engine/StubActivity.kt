package uz.aruspace.app.engine

import android.app.Activity
import android.os.Bundle
import android.widget.Toast

/**
 * Stub activity. Odatda HECH QACHON ishga tushmaydi: tizim uni ochadi, lekin `LaunchSwap` uni haqiqiy virtual ilova
 * activity'siga almashtiradi. Bu sinf ishga tushsa — almashtirish ishlamagan: jurnalga yozib, yopiladi.
 */
open class StubActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (intent?.getBooleanExtra(Engine.EXTRA_ADD_ACCOUNT, false) == true) {
            // Sozlamadan "Google hisobini ulash": virtual autentifikatordan hisob qo'shish sahifasini so'raymiz.
            if (!AccountsHook.startAddAccount("com.google")) {
                Toast.makeText(this, "Google xizmatlari makonga qo'shilmagan.", Toast.LENGTH_LONG).show()
            }
            finish()
            return
        }
        ELog.e("StubActivity ishga tushdi (almashtirish ishlamadi): ${javaClass.simpleName}, guest=${Engine.guestPkg}")
        Toast.makeText(this, "Virtual ishga tushirish ishlamadi. Sozlama > Jurnalni ulashish.", Toast.LENGTH_LONG).show()
        finish()
    }
}

class StubP0 : StubActivity()
class StubP1 : StubActivity()
class StubP2 : StubActivity()
class StubP3 : StubActivity()
class StubP4 : StubActivity()
class StubP5 : StubActivity()
class StubP6 : StubActivity()
class StubP7 : StubActivity()
class StubP8 : StubActivity()
class StubP9 : StubActivity()
