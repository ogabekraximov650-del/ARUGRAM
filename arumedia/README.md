# ARUmedia — video platforma (YouTube + Instagram Reels uslubida)

Kotlin + Jetpack Compose (ilova) + Rust (yadro). Kod noldan yozilgan; ARUTUBE'dan nusxa olinmagan.
Yig'ish va testlar FAQAT GitHub Actions'da (`.github/workflows/arumedia-android.yml`).

| Papka | Nima |
|---|---|
| `rust/` | `libarumedia_core.so`: son/davomiylik/vaqt formatlash (`fmt.rs`), namunaviy katalog va qidiruv (`catalog.rs`), C ABI (`lib.rs`). Kotlin JNA orqali chaqiradi |
| `android/app/` | Compose ilova (`uz.arumedia.app`): `Theme.kt` (aurora fon, shisha, muqova), `Glyphs.kt` (belgilar), `NavBar.kt` (suzuvchi 3 belgili panel), `HomeScreen.kt`, `ReelsScreen.kt`, `ProfileScreen.kt`, `Core.kt` (yadro ko'prigi) |

## Dizayn
To'q fon + aurora nurlari, "suyuq shisha" qatlamlar, juda yumaloq kartalar. Pastda faqat 3 ta belgi (yozuvsiz): bosh sahifa, reels, profil.

## Holat (v0.1)
- Ekranlar tayyor, ma'lumot — Rust ichidagi namunaviy katalog (server hali yo'q). Muqovalar rang-gradient (rasm manbai ulanganda almashadi).
- Video pleyer, yuklash, hisob/kirish, backend — keyingi bosqichlar.
