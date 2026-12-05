# CLAUDE.md — ARUMEDIATV

Bu fayl har sessiya boshida o'qiladi. Batafsil tarix va har bir
qarorning sababi: `KEYINGI_VAZIFA.md` (katta fayl, kerakli bo'limni
`grep -n '^## '` bilan toping va faqat o'shani o'qing).

## Ishlash tartibi (foydalanuvchi talabi, QAT'IY)

- **Ish davomida HECH QANDAY xabar yozma.** "Endi buni qilyapman",
  "Rust tayyor, endi Dart tomoni", "Now build.rs and Cargo.toml" kabi
  oraliq gaplar — YO'Q. Tool chaqiruvlari orasida matn yozilmaydi.
  Sabab: har bir xabar obuna limitini kamaytiradi.
- Vazifa to'liq bajarilib, tekshirilib, push qilingandan keyin
  **BITTA** yakuniy xabar: nima qilindi, qaysi fayllar o'zgardi,
  nimani qo'lda tekshirish kerak, nima qilinmay qoldi (bo'lsa).
- Faqat o'rtada to'xtash mumkin bo'lgan holatlar: qaytarib bo'lmaydigan
  amal (o'chirish, baza tozalash) yoki vazifani ikki xil tushunish
  mumkin bo'lsa — shunda bitta qisqa savol.
- Foydalanuvchi bilan **faqat o'zbek tilida**. Texnik narsalarni oddiy
  tilda tushuntiring. Taxmin qilmang — kodni o'qib tasdiqlang.
- Commit xabarlari ham o'zbek tilida (mavjud tarixdagidek).

## Emulator (foydalanuvchi talabi, QAT'IY)

- Workflow'larga emulator sinovini QO'SHMANG (oldtelegram.yml va boshqalar). Muammo bo'lsa foydalanuvchi ekrandagi log/skrinshotni yuboradi, shu orqali tuzatiladi.

## Git

- **Faqat `main` branchga push qiling** (foydalanuvchi talabi).
  Boshqa branch yaratib push qilmang, PR ochmang.
- Push'dan oldin `git fetch origin main` va ustiga qo'ying — lokal
  `main` eskirgan bo'lishi mumkin.
- Commit'dan oldin: `rm -rf rust/target rust/Cargo.lock worker/target worker/Cargo.lock`.
- `main`ga push avtomatik ishga tushiradi:
  - `lib/**`, `rust/**`, `assets/**`, `branding/**`, `android-template/**`,
    `pubspec.yaml` o'zgarsa — APK build (`build-flutter-apk.yml`);
  - `worker/**` o'zgarsa — worker deploy (`deploy-worker.yml`).
  Workflow'larni qo'lda `workflow_dispatch` qilmang.
  `encode.yml` ni worker o'zi ishga tushiradi (cron har 10 daqiqa,
  `encode_kick`) — siz ishga tushirmang.

## uzcoders kutubxonasi (foydalanuvchi talabi, QAT'IY)

- Kutubxona o'zgarishlari AVVAL ARUGRAM ichidagi nusxada (`ARUmultiplatform/uzcoders`) qilinadi va CI (`arumediatv-rs.yml`) yashil bo'lishi kerak.
- `ogabekraximov650-del/uzcoders` reposiga kod FAQAT foydalanuvchi o'zi aniq tasdiqlagandan keyin ko'chiriladi (CI yashil bo'lsa ham o'zboshimcha ko'chirmang). Ko'chirish: `crates/` va `README.md`.
- Kutubxonadagi barcha izohlar (Rust, Java, README, Cargo tavsifi) uch tilda yoziladi: `UZ:`, `EN:`, `RU:`. Baytli qator (`b"..."`, shader) ichiga rus harflari yozilmaydi.

## Loyiha tuzilishi

**YANGI (2026-10):** Flutter loyihasi (`lib/`, `pubspec.yaml`) TO'XTATILDI — unga tegilmaydi. Yangi ilovalar har platforma uchun alohida kodda:
`ARUmultiplatform/android` (Kotlin + Compose + Rust, `.github/workflows/android-native.yml`), keyin `ARUmultiplatform/ios`. Yig'ish va testlar
FAQAT GitHub Actions'da; mahalliy muhitga hech narsa o'rnatilmaydi; sub-agentlar ishlatilmaydi. Tafsilot: `ARUmultiplatform/README.md`.

ARUMEDIATV — anime ko'rish ilovasi. Videolar va fayllar yopiq Telegram
kanali orqali uzatiladi (xarajatni kamaytirish uchun).

| Joy | Nima |
|---|---|
| `lib/` | Flutter ilova (Dart). `screens/` — ekranlar, `services/` — mantiq, `widgets/` — Telegram uslubidagi chat komponentlari (`tg_*`) |
| `lib/services/rust_bridge.dart` | Dart ↔ Rust (`librust_core.so`) FFI ko'prigi |
| `lib/services/api_base.dart` | Server manzili (CI `--dart-define=API_BASE` bilan beradi) |
| `lib/services/sync_queue.dart` | **Yagona yozuv yo'li** → `POST /api/sync` |
| `lib/services/telegram_service.dart` | Telegram hisobi, yuklash, bot chatini tozalash |
| `rust/src/` | Rust yadrosi: `telegram.rs` (grammers/MTProto), `video_cache.rs` (shifrlangan bo'lak-kesh), `player_source.rs` (pleyer uchun JNI manba), `crypto.rs` |
| `packages/video_player_android` | `video_player_android` nusxasi: `AruDataSource` pleyerni mahalliy serversiz, diskdagi shifrlangan keshdan o'qitadi |
| `worker/src/lib.rs` | Cloudflare Worker (Rust → WASM), worker nomi `arumediatv`. Baza — Turso |
| Kodlash boti | `worker/src/lib.rs` → `encbot_*`: ikkinchi bot (`ENCODE_BOT_TOKEN`), faqat admin; bor anime/bo'limga qism qo'shadi yoki almashtiradi va avto-kodlash navbatiga qo'yadi |
| `tool/encode/` | H.265 avto-kodlash (Python, `encode.yml`) |
| `tool/post/`, `worker/src/postbot.rs` | Kodlash botining "Post kodlash" bo'limi: rasm+video+nom -> H.265 (logotip, cover) -> `<ID>_logo.png` dagi ID'ga. ALOHIDA workflow `post.yml` (avtoencode repoda, shablon `tool/post/post.workflow.yml`), worker `postbot::kick` ishga tushiradi |
| `worker/src/anibla.rs`, `tool/anibla/` | Kodlash botining "Anibla yuklash" bo'limi: anibla.uz dan qidirish -> qism -> sifat -> ALOHIDA workflow `anibla.yml` (avtoencode repoda) yuklab, bot chatiga yuboradi. Login/parol `tool/anibla/creds.enc` (kalit — `ENCODE_TOKEN`) |
| `worker/src/dubbot.rs`, `tool/dub/`, `tool/voicedub/` | Kodlash botining "🗣 Dublyaj" bo'limi: video -> VoiceStudio (CPU) bilan ovozlarni klonlab o'zbekchaga (yoki boshqa tilga) dublyaj. ALOHIDA workflow `dub.yml` (avtoencode repoda, shablon `tool/dub/dub.workflow.yml`); VoiceStudio nusxasi `tool/voicedub/voicestudio` (AGPL-3.0, `SOURCE.md`); foiz Actions'dan jonli |
| `worker/src/vd.rs`, `vcache.rs`, `tool/vd/`, `ARUmultiplatform/android/.../vd/` | Video ombori (ARUDRIVE uslubi): sifat fayllari 18 MiB bo'laklarda (bitta fayl = bitta AES-128-CTR kalit), Actions R2'ga yozadi (`vdmig.yml` migratsiya, `tool/encode/run.py` yangi kodlash), `vdstore.yml` R2 -> Telegram, ko'rish Telegram -> Cloudflare kesh, ilova shifrni o'zi ochadi. `KEYINGI_VAZIFA.md` "Video ombori vd" |
| `arumedia/` | ARUmedia video platforma: FAQAT server qismi (`worker/`, CI `arumedia-worker.yml`). Ilova (Kotlin+Rust) o'chirilgan, noldan yasaladi. Tafsilot: `arumedia/README.md`, `KEYINGI_VAZIFA.md` "ARUmedia" |
| `tool/packs/` | Emoji/GIF/stiker to'plamlarini yig'ish (ALOHIDA workflow `packs.yml`, yangi akkauntdagi repoda) |
| `worker/src/packs.rs` | Emoji/GIF/stiker to'plamlari (o'z tizimimiz; Telegram'niki olib tashlangan) — `KEYINGI_VAZIFA.md` oxirgi bo'lim |
| `web/`, `worker/src/tma.rs` | Telegram Mini App — ilovaning onlayn nusxasi (arumediatv.pages.dev, `deploy-web.yml`). `KEYINGI_VAZIFA.md` oxirgi bo'limlar |
| `ARUmultiplatform/tgstore/` | SINOV tizimi (production'ga tegmaydi): Worker `tgstore-rs` + Ample'dagi Rust xizmati `ample-rs` (libSQL, papka-jurnal, Telegram zaxira, arxiv). Tafsilot: `KEYINGI_VAZIFA.md` oxirgi `tgstore:` bo'limlari |
| `ci/` | Imzo kaliti (`release.keystore`), baza tozalash skripti |
| `android-template/` | CI `flutter create` dan keyin qo'yadigan `MainActivity.kt` (`/android/` repoda yo'q) |

Paket: `uz.arumediatv.com`. Worker nomi `arumediatv` (eski `arumediatv` worker ustiga deploy qilingan — foydalanuvchi talabi).

## Buzilmasligi kerak bo'lgan qoidalar

- **Turso yozuvlari pul turadi.** Hamma yozuv faqat `SyncQueue` +
  `POST /api/sync` orqali. Yangi to'g'ridan-to'g'ri yozuv yo'li qo'shmang;
  o'qishlarni ham kamaytirish (keshlash) ustun.
- **Worker orqali fayl baytlari o'tmaydi.** Yuklash va ko'rsatish
  ilovaning o'zi orqali (MTProto, bot chati).
- **Hamma fayl shifrlanadi** (Telegram'ga AES-128-CTR, diskda
  AES-128-GCM bo'laklar). Kalitlar ro'yxatlarda berilmaydi (`hide_keys`).
- `rust/src/video_cache.rs` bo'lak-kesh/shifrlash qismi — sinalgan,
  tegmang. `rust/Cargo.toml` dagi `panic = "abort"` — Rust'da panic
  butun ilovani o'ldiradi, `unwrap()` dan saqlaning.
- `glass_pumpkin = "=2.0.0-rc0"` qotirilgan — o'zgartirmang.
- Kanalda "Restrict saving content" yoqilmasin (bot `copyMessage` qila olmaydi).
- **Worker `placement` (Tokio/Smart Placement) HECH QACHON yoqilmaydi** (foydalanuvchi talabi, 2026-11-29): u bir necha marta barcha HTTP so'rovlarga bo'sh 500 qaytartirdi. Worker doim Cloudflare'ning odatiy joylashuvida (foydalanuvchiga yaqin) ishlaydi. `worker/wrangler.toml` ga `[placement]` qo'shmang.
- Vaqt mintaqasi — UTC+5 (Toshkent).
- Maxfiy kalitlar (`TG_API_ID`, `TG_API_HASH`, `TG_CHANNEL_ID`,
  `ENCODE_TOKEN` va h.k.) GitHub Secrets'da — kodga yozmang.

## Tekshiruv (har bir o'zgarishdan keyin)

```
flutter analyze                                   # 0 muammo
flutter test                                      # test/
cd rust && cargo test --lib
cd worker && cargo check --target wasm32-unknown-unknown
```

Muhitda Flutter bo'lmasa — faqat o'zgargan qismning Rust tekshiruvlarini
ishlating va yakuniy xabarda Dart tekshirilmaganini ayting.

## Hujjatlash

Katta o'zgarish yoki yangi arxitektura qarori bo'lsa — `KEYINGI_VAZIFA.md`
ga yangi `## ` bo'lim qo'shing (nima, nega, qaysi fayllar).
