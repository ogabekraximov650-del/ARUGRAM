# ARUmedia — video platforma (server qismi)

Ilova (Kotlin + Rust) o'chirildi (2026-12, foydalanuvchi talabi): yangi ilova noldan, foydalanuvchining g'oyasi bo'yicha yasaladi.
Qoldi: server, bot, baza va kanallar.

| Papka | Nima |
|---|---|
| `worker/` | Cloudflare Worker `arumedia-api` (Rust → WASM): lenta, Google bilan kirish, 18 MiB bo'lakli yuklash, muqova, bo'lak berish, ko'rishlar. CI: `arumedia-worker.yml` |
| `worker/ci/e2e.py` | Worker uchun E2E tekshiruv |

- **Baza:** Ample'dagi `arumediatv` ilovasi (libSQL), jadvallar `am_videos`, `am_users`, `am_sessions`, `am_files`.
- **Fayllar:** Telegram "Storage" kanali (bot `apiarumediabot`), `worker/bot.rsa` da RSA-OAEP bilan shifrlangan token.
- **Kirish:** Google ID token, worker `tokeninfo` bilan tekshiradi.
- API ro'yxati: `worker/src/lib.rs` oxiridagi marshrutlar.

## Ilova (yangi, noldan)
`android/` — Kotlin + Compose, paket `uz.arumedia.app`. v0.0.1: qop qora ekran va pastda bitta "bosh sahifa" tugmali panel, boshqa hech narsa yo'q. CI: `.github/workflows/arumedia-android.yml` (Kotlin testlari + imzolangan APK + Telegramga yuborish).
