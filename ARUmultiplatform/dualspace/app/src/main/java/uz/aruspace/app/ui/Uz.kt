package uz.aruspace.app.ui

/** Ilova matnlari (o'zbekcha) — bitta joyda. */
object Uz {
    const val TAB_SPACE = "Makon"
    const val TAB_ADD = "Qo'shish"
    const val TAB_SETTINGS = "Sozlama"

    const val HOME_TITLE = "Virtual makon"
    const val HOME_EMPTY_TITLE = "Makon hozircha bo'sh"
    const val HOME_EMPTY_BODY = "\"Qo'shish\" bo'limidan ilovani tanlang: u ARU Space ichiga nusxalanadi va tahlil qilinadi."

    const val ADD_TITLE = "Ilova qo'shish"
    const val ADD_FROM_FILE = "APK fayldan qo'shish"
    const val ADD_BUTTON = "Qo'shish"
    const val ADD_NONE = "Qo'shish uchun ilova topilmadi."
    const val ADD_INSTALLED = "Qo'shilmoqda…"

    const val OPEN = "Ochish"
    const val CLOSE = "Yopish"
    const val CLEAR_DATA = "Ma'lumotni tozalash"
    const val REMOVE = "Makondan olib tashlash"
    const val ENGINE_NOT_YET =
        "Ilovani virtual ishga tushirish dvigateli hali yozilmagan (2-bosqich). Hozir ilova makonga qo'shiladi, tahlil qilinadi va saqlanadi."

    const val SETTINGS_TITLE = "Sozlama va holat"
    const val ENGINE = "Yadro (Rust)"
    const val DEVICE = "Qurilma"
    const val STORAGE = "Makon papkasi"
    const val STATUS_TITLE = "Hozirgi holat"
    const val STATUS_BODY =
        "Ishlaydi: ilovani tahlil qilish (paket, versiya, ruxsatlar, komponentlar, sertifikat izi), makonga nusxalash, " +
            "mos ABI uchun native kutubxonalarni ajratish, ro'yxat, tozalash, olib tashlash.\n\n" +
            "Hali yo'q: virtual ishga tushirish (jarayon/activity virtualizatsiyasi), Google hisob va tizim xizmatlari. " +
            "Bular dvigatelning 2-bosqichi."
}
