# GigaCraft

Noldan yozilgan voxel o'yin: **Rust + OpenGL ES 2.0, tashqi kutubxonasiz**. Android (NativeActivity), APK ~1 MB.

## Asosiy g'oyalar
- **1 blok = 25 sm** (mayda "piksel"), o'yinchi bo'yi 7 blok (1.75 m). Qo'yish va buzish esa **1 m li (4x4x4) katak** bilan bo'ladi, ya'ni Minecraft'dagi kub o'lchamida, lekin ichi piksellarga bo'lingan. Ekin, sim, tutqich, sandiq va rele chirog'i 1 katakli qoladi (`blocks::big`).
- Uzoq relyef silliq (burchaklar o'rtachalanadi, normal gradientdan), yaqin-o'rta masofada katakchalar mayda (`lod.rs`).
- **Cheksiz dunyo**: `gen.rs` xeshga asoslangan — ixtiyoriy joy mustaqil hosil bo'ladi. Koordinatalar `f64`/`i64`, kamera atrofida "suzuvchi boshlang'ich nuqta" bilan chiziladi (uzoqda titramaydi).
- **Uzoqdagi relyef yirik kataklar bilan** (`lod.rs`): yaqinda bloklar, undan keyin har daraja 2 baravar yirik plitalar (halqalar), tutashgan joylarda "etak" yoriqlarni yopadi.
- **Faqat sirt chiziladi** (`mesh.rs`): havoga tegmaydigan yuzlar yo'q, burchaklarda AO.
- **Fon oqimlarida yuklash** (`stream.rs`): kadr qotmaydi; tahrirlangan ustun darhol qayta quriladi.
- **Kun/tun**, yulduzlar, oy, kechqurun binafsha-to'q sariq osmon (`sky.rs`); suv yarim shaffof.
- **Boshqaruv**: suzuvchi joystik, qarash uchun surish, Sakrash/Uchish/Buzish/Qo'yish tugmalari, 9 katakli panel, blok tanlash oynasi, pauza menyusi (sifat, vaqt, sezgirlik).
- **Uchish** 4 tezlikda (1x, 3x, 10x, 30x); 3x dan yuqorisida devorlardan o'tadi.

## Tuzilish
`src/`: `gen` → `world` → `mesh` / `lod` → `stream` → `render`; `player`, `ray`, `game`, `ui`, `hud`, `text`, `font/` (TTF o'quvchi), `sky`, `app` (hammasini birlashtiradi), `egl`, `gl`, `android` (NativeActivity qobig'i), `png` (testlardagi rasmlar).

## Yig'ish va testlar
Faqat GitHub Actions: `.github/workflows/android.yml` — birlik testlari, Mesa (llvmpipe) bilan **haqiqiy OpenGL kadrlari** (`tests/shots.rs` rasmlari artifact'da), keyin APK (arm64-v8a + armeabi-v7a), imzolanadi va **Releases → latest** ga yuklanadi.

## Yer qatlamlari (haqiqiy Yerdagidek)
Radius ulushlari haqiqiy Yerniki: qobiq 35 km (oddiy tosh, g'or, ruda), yuqori mantiya 660 km gacha, pastki mantiya 2891 km gacha, suyuq tashqi yadro 5150 km gacha, markazgacha qattiq ichki yadro (`gen.rs`: `LAYER_*`, `deep_layer`). Tashqi va ichki yadro yorqin (emissive). Pauza menyusidagi "QATLAM" tugmasi har bosishda keyingi qatlamga tushiradi (3 m li bo'shliq ochiladi), oxirgisidan keyin yuzaga qaytaradi.

## Uchinchi shaxs va rasmdan qahramon
Pauza menyusida "KAMERA" tugmasi 1-shaxs / 3-shaxs ko'rinishini almashtiradi (kamera orqada 4 m, devor bo'lsa yaqinlashadi). Qahramon `avatar.rs` bilan rasmdan yasaladi: PNG o'qiladi (siqilgan ham), fon olib tashlanadi, rasm 56 vokselli "shishirilgan" 3D figuraga aylanadi (oldi rasm, orqasi qoramtir nusxa, yonlari chekka ranglari). Rasm manbai: o'yin papkasidagi `avatar.png`, `Download/gigacraft_avatar.png`, bo'lmasa `assets/avatar.png` (o'yin ichida). Faqat PNG (JPEG emas).
