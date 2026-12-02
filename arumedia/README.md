# ARUmedia — video platforma (YouTube + Instagram Reels uslubida)

Kotlin + Jetpack Compose (ilova) + Rust (yadro). Kod noldan yozilgan; ARUTUBE'dan nusxa olinmagan.
Yig'ish va testlar FAQAT GitHub Actions'da (`.github/workflows/arumedia-android.yml`).

| Papka | Nima |
|---|---|
| `rust/` | `libarumedia_core.so` — BARCHA og'ir ish: tarmoq (`net.rs`), sessiya (`state.rs`), yuklash mexanizmi (`upload.rs`), bo'laklar keshi + shifr ochish + muqova (`media.rs`, `crypto.rs`, `chunks.rs`), lenta matnlari (`feed.rs`, `fmt.rs`), C ABI (`lib.rs`). Kotlin JNA orqali chaqiradi |
| `worker/` | Cloudflare Worker `arumedia-api` (Rust → WASM): lenta, Google bilan kirish, 18 MiB bo'lakli video yuklash. Baza — Ample'dagi libSQL xizmati (`arumediatv` ilovasi), bo'laklar — Telegram "Storage" kanali. CI: `arumedia-worker.yml` (testlar, deploy, sirlar, E2E) |
| `android/app/` | Compose ilova (`uz.arumedia.app`): `Theme.kt` (aurora fon, shisha, muqova), `Glyphs.kt` (belgilar), `NavBar.kt` (suzuvchi 3 belgili panel), `HomeScreen.kt`, `ReelsScreen.kt`, `ProfileScreen.kt`, `Core.kt` (yadro ko'prigi) |

## Dizayn
To'q fon + aurora nurlari, "suyuq shisha" qatlamlar, juda yumaloq kartalar. Pastda faqat 3 ta belgi (yozuvsiz): bosh sahifa, reels, profil.

## Ish taqsimoti (Kotlin faqat ko'rsatadi)
- **Rust:** serverga so'rovlar, Google tokenini almashish va sessiya, videoni 18 MiB bo'laklarga bo'lib shifrlab yuklash (alohida oqimda, uzilsa davom etadi), shifrlangan bo'laklarni diskka keshlash (2 GiB) va oldindan yuklash, istalgan joydan AES-CTR ochish, muqova, lenta.
- **Kotlin:** Compose ekranlari; ExoPlayer (dekodlash tizimda, manba — Rust'dan `RustMediaDataSource`); Google'dan ID token olish (Credential Manager faqat Kotlin'da); fayl tanlash va muqova kadrini olish (Android API).
- Birinchi ishga tushish tezligi: `baseline-prof.txt` (Baseline Profile).

## Baza va saqlash
- **Baza:** Ample'dagi `arumediatv` ilovasi (`tgstore-jr`, libSQL) — mavjud tayyor tizim; kod o'zgartirilmagan. Eski ma'lumot tozalandi, xizmat YANGI bot/kanal va yangi kalit bilan ishlaydi (zaxira Telegram "Database" kanaliga).
- **Fayllar:** Telegram "Storage" kanali (bot `apiarumediabot`). Worker bo'lakni bot orqali hujjat qilib saqlaydi.
- **Sirlar:** bot tokeni `worker/bot.rsa` da (`tool/secrets/tg-key.pub.pem` bilan RSA-OAEP shifrlangan; CI `ENCODE_TOKEN` orqali ochadi). `STORE_KEY`/`ADMIN_KEY` = `sha256(ENCODE_TOKEN:arumedia[-admin])`.

## Kirish
Faqat Google (Credential Manager). Telegram hozircha ulanmaydi. Google Cloud'da (loyiha `818006812529`) **Android OAuth client** yaratilishi shart: paket `uz.arumedia.app`, SHA-1 `6D:A9:B7:46:D2:4A:BD:FA:55:58:A2:38:34:2C:3F:88:3F:67:DF:E0` (`ci/release.keystore`). Worker tokenni Google `tokeninfo` bilan tekshiradi (`aud` = ARUmedia'ning O'Z Web Client ID'si: `818006812529-2qjrc76nc1u2aads52gkoaar5k47lt63…`, ARUMEDIATV'nikidan alohida). Client secret ishlatilmaydi va saqlanmaydi.

## Video yuklash (ARUMEDIATV support-chatidagidek)
Telefonning o'zi faylni 18 MiB bo'laklarga bo'ladi, har bo'lakni bitta kalit bilan AES-128-CTR shifrlaydi (hisoblagich fayl bo'ylab davom etadi), `PUT /api/up/chunk` bilan ketma-ket yuboradi; uzilsa shu joydan davom etadi. `POST /api/up/complete` videoni lentaga qo'shadi.

## Holat (v0.1)
- Ekranlar tayyor, ma'lumot — Rust ichidagi namunaviy katalog (server hali yo'q). Muqovalar rang-gradient (rasm manbai ulanganda almashadi).
- Test (namunaviy) ma'lumotlar YO'Q: lenta serverdan olinadi (`Feed.kt`), bo'sh bo'lsa "Hozircha video yo'q" ko'rinadi. Yuklangan video muqovasi bilan lentada chiqadi va ijro etiladi (ExoPlayer + o'z shifr ochuvchi manbamiz).
- Pleyer, izoh/yoqtirish, obuna — keyingi bosqichlar.
