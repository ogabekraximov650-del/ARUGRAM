# AniPeak — ARUGRAM panel botga ulash haqida

## Bu nima?

**AniPeak** (`com.ezaowsla.anipeak`) — anime ko'rish ilovasi. Uning yopiq API'sidan
foydalanib, panel botning **"🎬 AniPeak yuklash"** bo'limi orqali animelarni
qidirib, **SUB (yaponcha) / DUB (inglizcha)** va **sifatni** tanlab, ARUMEDIATV
ilovasiga yuklash uchun navbatga qo'yish mumkin.

Maqsad: o'z ilovamizda bir anime'ni **ikki uch xil tilda** (yaponcha, inglizcha,
o'zbekcha dublyaj) ko'rsatish.

## API (bazaviy manzil: `https://rust.ohya.men`)

| Endpoint | Token | Nima qaytaradi |
|---|---|---|
| `GET /api/series?search={q}&page={p}&year={y}` | Bearer kerak | Qidiruv / yil bo'yicha ro'yxat + `meta.total` |
| `GET /api/v2/home/series?page=` | Ochiq | Oxirgi qo'shilganlar |
| `GET /api/series/show/{uuid}` | Bearer | Anime tafsilotlari |
| `GET /api/series/seasons/{series_uuid}` | Bearer | Fasllar (bo'sh bo'lsa — faslsiz anime) |
| `GET /api/series/episode/{season_uuid}` | Bearer | Qismlar (series uuid bilan ham ishlaydi) |
| `GET /api/episode/show/{episode_uuid}` | Bearer | Qism videolari: `quality`, `url`, `group` (HSUB/DUB) |
| `GET /api/profile/me` | Bearer | Token tekshiruvi (foydalanuvchi nomi) |

- Videolar **to'g'ridan-to'g'ri MP4** (`cdn-vid.win`) — HLS emas, runner `ffmpeg -c copy` bilan yuklaydi.
- `per_page=1000` gacha ishlaydi; `per_page=1` bilan `meta.total` orqali yil sonlari olinadi.
- Token **HS256 JWT**, ~1 yil amal qiladi.
- Barcha so'rovlarda `User-Agent` kerak (brauzer UA bo'lsa 200, noto'g'ri UA bo'lsa 403).

## Kod joylashuvi

| Fayl | Nima |
|---|---|
| `worker/src/anipeak.rs` | Butun modul: token shifrlash, API, navigatsiya, yil filtri |
| `worker/src/lib.rs` | Ulanish: `mod anipeak`, BTN handler, cron'da `anibla::kick` |
| `worker/src/postbot.rs` | Bosh menyudagi tugma |
| `worker/src/anibla.rs` | Umumiy navbat (`anibla_jobs`) — AniPeak ham shu navbatga tushadi |

Navbat → `anibla::kick()` → GitHub Actions (`anibla.yml` ikkinchi akkauntdagi
repoda) → `tool/anibla/download.py` → video Telegram sessiya orqali yuklanib
ilovaga qism qilib qo'shiladi.

## Token qanday olinadi?

Token — `eyJ` bilan boshlanadigan JWT satr. Uni olishning 2 usuli bor:

### 1-usul: ilova so'rovlarini ushlash (tavsiya)

1. Telefonga paket-ushlash ilovasi o'rnating (masalan **HTTP Canary**, **Reqable**, yoki PC'da **mitmproxy**).
2. AniPeak ilovasini ochib, **Google akkaunt bilan kiriting** (Sign in with Google).
3. Kirgandan keyin ilova `https://rust.ohya.men` (yoki `anime.izanami.cc`) ga so'rov yuboradi — ushlangan so'rovlarda `Authorization: Bearer eyJ...` sarlavhasini toping.
4. `eyJ` dan boshlab, bitta uzluksiz uzun satrni to'liq nusxalang (3 qism: `xxx.yyy.zzz`).

### 2-usul: ilova zaxirasidan olish

1. AniPeak ilovasining ma'lumotlar zaxirasini oling (root yoki `adb backup`, yoki ZArchiver bilan).
2. Ilova xotirasidagi token/shared_prefs fayllari ichida `eyJ...` satrini qidiring.

### Botga ulash

1. Panel bot → **🎬 AniPeak yuklash**
2. Token ulanmagan bo'lsa bot o'zi so'raydi — `eyJ...` satrini **to'liq, bitta xabarda** yozing.
3. Bot tokenni `/api/profile/me` bilan tekshiradi → ✅ akkaunt nomini ko'rsatadi →
   **ENCODE_TOKEN bilan AES-128-CTR shifrlab** bazaga saqlaydi (`app_config.anipeak_tokens`,
   ochiq holda hech qayerda yotmaydi).
4. Token eskirsa (1 yildan keyin) bot o'zi "token eskirgan" deydi — yangisini yozasiz.

⚠️ **Xavfsizlik:** tokenni chat'dan boshqa joyga yozmang, repoga qo'shmang.
Bot uni faqat shifrlangan holda saqlaydi.

## Yil bo'yicha filtrlash

- **📅 Yil bo'yicha** tugmasi yillarni **10 tadan sahifa** qilib ko'rsatadi (yangi yil tepada).
- Har sahifada faqat shu 10 yil so'raladi (Cloudflare'ning 50-subrequest chegarasiga sig'ish uchun).
- Sonlar 24 soat keshda; eski yillarga `⬇️ Eski yillar` bilan tushiladi.
- Yilni yozib ham bo'ladi: masalan `2002` deb yozsangiz, shu yilning animelari chiqadi.

## Ma'lum cheklovlar

- Cloudflare Workers bitta invocation'da ~50 subrequest: yil skani va katta
  ro'yxatlar bunga moslab bo'laklangan.
- Fasllari bo'lmagan (yangi chiqqan) animelarda qismlar to'g'ridan-to'g'ri
  series uuid bilan olinadi — bot buni "1-fasl" sifatida ko'rsatadi.
- Ba'zi animelarda AniPeak hali qism yuklamagan bo'ladi — "hali qismlarsiz" deydi.
