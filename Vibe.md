# Vibe.md — agent (kod yordamchisi) xatolari va tuzatishlar jurnali

Bu faylda kod yordamchisi (agent) qilgan xatolar va ular qanday tuzatilgani yozib boriladi.
Har bir xatodan keyin **qoida** chiqariladi — keyingi ishlarda takrorlanmasin.

---

## 1. `addanime` qattiq kodlangan ma'lumotlar va tashqi poster URL (2026-12-10)

**Xato:** `addanime` rejimi janrni doim "Romantika, Drama" deb yozib qo'yardi va posterni
tashqi URL (`https://amediatv.up-it.uz/...`) sifatida bazaga yozardi — ilova bunday rasmlarni
ko'rsatolmaydi (vd tizimiga yuklangan bo'lishi shart).

**Tuzatish:** `tool/agent/anibla_agent.py` — AniBla detail (`movies/`, `series/`) dan haqiqiy
maydonlar (janrlar, studiya, rejissyor, davlat, yil, holati, yosh) o'qiladigan bo'ldi; poster
`vdsmall` orqali vd omborga (kanalga) yuklanib, bare nom yoziladi (`_vd_poster` yordamchisi).

**Qoida:** Poster/profil rasmlari HAR DOIM `vdsmall` orqali kanalga yuklanadi, bazaga faqat
bare nom (`anime_<ms>.jpg`) yoziladi. Tashqi URL hech qachon `photo_url`ga yozilmaydi.

## 2. Animega tarjimon bog'lanmagani (2026-12-10)

**Xato:** Laputa qo'shilganda `season_db.tarjimon` to'ldirildi, lekin `anime_db.translator_id=0`
qoldi — ilovada anime "tarjimonsiz" ko'rdi.

**Tuzatish:** `addanime` endi `translator_db` ichidan "anibla" nomlisini topib, `translator_id`
ham beradi, ham `UPDATE anime_db SET translator_id=...` yozadi.

**Qoida:** Anime qo'shishda tarjimonni ikkala joyda bog'lash shart: `anime_db.translator_id` va
`season_db.tarjimon`.

## 3. Dublikat anime yaratish (2026-12-10)

**Xato:** «Laputa samoviy saroy» bazada bor ekan (id=4, tozalashda posteri o'chgan edi), men
buni tekshirmasdan yangi anime (id=14) yaratdim → dublikat.

**Tuzatish:** Dublikat o'chirildi (yangi `delanime` akti bilan), bo'lim ma'lumotlari va poster
mavjud anime 4ga ko'chirildi.

**Qoida:** Anime qo'shishdan OLDIN albatta tekshirish: `SELECT id,name FROM anime_db` (nom
bo'yicha LIKE) — bor bo'lsa faqat bo'lim/qism qo'shish. Nom o'xshash bo'lsa ham so'rash.

## 4. `sqlq` DELETE bloklangani (2026-12-10)

**Xato:** Anime o'chirish uchun `sqlq` orqali `DELETE FROM anime_db` yubordim — worker 400
qaytardi (sqlq faqat SELECT/UPDATE), skript o'rtada uzilib qoldi.

**Tuzatish:** Worker'ga alohida **`delanime`** akti qo'shildi (`worker/src/bridge.rs`): anime +
bo'lim + qismlar + foydalanuvchi yozuvlari + navbatdagi joblarni xavfsiz o'chiradi. Agent'ga
`delanime` rejimi qo'shildi.

**Qoida:** `sqlq` faqat SELECT/UPDATE. O'chirish uchun maxsus aktlar (`delanime`, `purge_run`,
`wipe`) ishlatiladi.

## 5. Kanal o'chirilgacha eski vd fayllar o'lik bo'lishi (2026-12-10)

**Xato:** Eski kanal o'chirilgach, bazadagi barcha eski `anime_*.jpg` nomlari o'lik bo'lib
qoldi — men esa eski nomni qayta ishlatishga urindim, rasm ko'rinmadi.

**Tuzatish:** `reposter <anime_id>` rejimi qo'shildi: AniBla'dan poster qayta yuklab, YANGI
kanalga `vdsmall` bilan yuklaydi va `anime_db` + `season_db` `photo_url` yangilaydi.

**Qoida:** Kanal almashtirilgacha yaratilgan HECH BIR vd fayl nomiga ishonch yo'q — hammasi
qayta yuklanishi kerak. Fayl "kanalda bor" deb hisoblamaslik, `vdinfo`/`vdbin` bilan tekshirish.

## 6. To'g'ridan-to'g'ri DB yozgandan keyin worker keshi eskirishi (2026-12-10)

**Xato:** `anime_db.photo_url`ni sqlq bilan yangilaganimdan keyin ilova eski (postersiz)
ro'yxatni ko'rsataverdi — worker API javoblari Cloudflare keshida eskicha qolgan edi.

**Tuzatish:** `ci/CACHE_REFRESH` faylini o'zgartirib push qilish orqali «Worker keshini
yangilash» workflow'i ishga tushirildi (`/api/encode/refresh` → `bumped: 24`).

**Qoida:** Bazaga to'g'ridan-to'g'ri yozish (sqlq/sqlall) qilinsa — oxirida ALBATTA keshni
yangilash kerak (CACHE_REFRESH push yoki worker orqali yozish).

## 7. Ishlayotgan jobni `unqueue` bilan to'xtatib bo'lmaydi (2026-12-10)

**Xato:** `running` holatidagi jobni navbatdan olib tashlashga urindim — `unqueue` faqat
`queued` joblarni o'chiradi (`running_left` qaytdi), job esa abadiy "running" holatida
qotib qoldi (runner bekor qilingan edi).

**Tuzatish:** Job holati sqlq bilan `state='cancelled'` ga o'zgartirildi.

**Qoida:** Jobni bekor qilish: avval Actions runini to'xtatish, keyin bazada `state` ni
yangilash. `unqueue` faqat navbatdagilarga ta'sir qiladi.

## 8. `DRY_RUN` satr parsing xatosi (2026-12-09)

**Xato:** Workflow'da `DRY_RUN="false"` yozilgandi, skript esa `"false" not in ("","0")`
tekshiruvi bilan uni DRY=True deb o'qigan — 106 bo'lim o'chmagan qolgan.

**Tuzatish:** Parsing `in ("1","true","yes","y")` ko'rinishiga o'zgartirildi
(`tool/partdel/wipe.py`, `tool/partdel/partdel.py`).

**Qoida:** Flaglar **faqat** "1/true/yes/y" bo'lsa yoqiladi — "false" hech qachon yoqmaydi.

## 9. Agent kick fayli ts oshirilmasligi (2026-12-10)

**Xato:** `ci/agent_cmd.json` ning `ts` maydonini oshirmasdan yoki push qilmasdan qoldirib,
workflow ishga tushmasdan qolgan holatlar bo'ldi; bir marta heredoc yozuvi gitda ko'rinmadi
(noaniq holat) — natijada qaysi buyruq ketganini logdan tekshirish kerak bo'ldi.

**Qoida:** Har bir kickda: (1) `ts` ni oshirish, (2) pushdan keyin `git status`/log bilan
buyruq ketyotganini tasdiqlash, (3) run logidan javobni o'qib tasdiqlash.

---

## 10. TMA zanjiri bilan rasm tashxisi + B2 fallback 500 (2026-12-10)

**Muammo:** Skrinshotlarda barcha posterlar qora. Eski `sessprobe` `/api/auth/telegram/start`
yo'lidan o'tolmadi (gate'da) — haqiqiy sessiyani ololmagan edi.

**Yechim — `tmaprobe` rejimi (`tool/agent/anibla_agent.py`):**
1. `tool/bot/main_bot.enc` (ENCODE_TOKEN bilan) ochilib, initData imzolanadi
   (HMAC-SHA256, kalit = HMAC("WebAppData", bot_token); data_check_string =
   `auth_date=...\nuser=...` saralangan; user = asosiy admin 6805215964).
2. `POST /api/tma/auth` {init_data, session:true} -> X-Tma tokeni (gate ozod yo'l).
3. Aynan ilova zanjiri: `/api/anime` -> `POST /api/vd/imginfo` -> `GET /api/vd/img/<nom>`
   -> AES-CTR deshifrlash -> magic bytes tekshiruvi -> fallback `/api/image/?tma=`.

**Topilgan xatolar:**
1. **AES shifr tanlovi:** vd kalit 64 hex (32 bayt) = AES-256-CTR, men boshida AES-128
   ishlatdim -> openssl sukut bilan qisqartirdi -> deshifrlash chiqindisiz "garbage"
   berdi va hech qanday xato ko'rinmasdi. Tuzatish: shifr kalit uzunligiga qarab
   tanlanadi (32 hex = AES-128, 64 hex = AES-256). Brauzer `crypto.subtle` o'zi
   uzunlikni taniydi — shu sabab ilovada ko'rinmas edi.
2. **B2 fallback 500:** fayl B2'da yo'q bo'lsa (`b2_fetch_range`) B2 404 qaytarardi,
   bu `Error::RustError` bo'lib ilovaga 500 INTERNAL SERVER ERROR borardi. Tuzatish:
   `b2_fetch_range` endi `Option` qaytaradi — 404 da `None`, chaqiruvchilar (3 joy)
   toza `404 {"error":"not_found"}` qaytaradi.

**Tekshiruv natijasi (Actions):** vd zanjiri TO'LIQ ISHLAYDI — Laputa posteri
53303 bayt, AES-256-CTR deshifrlash = JPEG OK; fallback endi toza 404.

**Qolgan asosiy sabab (posterlar qora):** 11 ta animening 10 tasida `photo_url` BO'SH
(Naruto, Bleach, Avatar, Yurar qal'a, Soniyasiga 5 santimetr...) — serverda poster
umuman yo'q, UI `<img>` qo'ymaydi. Yangi kanalga o'tganda eski rasm manbalari yiqilgan.
Posterni qayta yuklash kerak (vd omboriga, `vdsmall` bilan).

**Qoida:** Rasm tashxisida ilova zanjirini AYNAN takrorlash kerak (TMA token bilan);
openssl'da kalit uzunligi / cipher nomi mos bo'lmasa CTR rejimi XATO BERMAYDI —
chiqindi baytlarni har doim magic bytes bilan tekshirish.

---

## 11. AniBla yuklovchi "chat not found" (2026-12-10)

**Muammo:** "Yuklash #238" (Laputa, 3 GB) saytdan yuklab olingach
`Telegram: HTTP 400 Bad Request: chat not found` bilan o'lgan (3 urinish).

**Sabab:** Ilova uchun (`target` bor) ishlarda xom video Bot API orqali
`tool/anibla/botup.enc` ichidagi kanalga 20 MiB qismlarda yuklanadi
(`botparts.creds`). Bu faylda MAIN kanal (-1005935278142) turardi —
xom (kodlanmangan) fayllar esa alohida kanalga ketishi kerak.

**Tuzatish:** `botup.enc` 2-qatori `-1005993866155` ga almashtirildi
(bot tokeni o'zgarmadi). `botparts.creds()` bilan tekshirildi: creds OK.

**Kanal taqsimoti:**
- Kodlangan tayyor fayllar -> `-1005935278142` (`ci/TG_CHANNEL_ID`,
  `ci/VD_CHANNEL_ID`, worker TG_CHANNEL_ID/VD_CHANNEL_ID vars).
- Kodlash uchun xom (kodlanmangan) 20 MiB qismlar -> `-1005993866155`
  (`tool/anibla/botup.enc`).

**Qoida:** Kanal ID ikki joyda: `ci/TG_CHANNEL_ID` (tayyor fayllar) va
`tool/anibla/botup.enc` (xom qismlar). Kanal o'zgarsa IKKALASI ham
tekshirilishi shart. `botup.enc` ochilmasa yuklovchi umuman ishga
tushmaydi (`creds None`).

---

## 12. Poster web'da ko'rinib, ilovada ko'rinmasligi (2026-12-10)

**Muammo:** Laputa posteri web appda OK, Android ilovada yo'q.

**Sabab:** Worker `vdsmall` yangi rasmlarni `random_hex(64)` — 64 hex (AES-256) kalit
bilan shifrlaydi. Web `crypto.subtle` va Kotlin `VdImages`/`VdCtr` kalit uzunligini
o'zi aniqlaydi (ikkalasi ham 32/64 hex ni qabul qiladi). Lekin Rust yadrosi
(`arumediatv-rs/src/vd.rs`) `hex16` faqat 32 hex ni olardi va
`key.len() != 32 -> continue` — 64 hex rasmlarni SEKRAYOTGAN. `load_posters` ham shu
funksiyani ishlatadi.

**Tuzatish:**
- `vd.rs`: `hex16` -> `hex_key` (32 YOKI 64 hex), `apply` endi AES-128 YOKI AES-256
  (`Ctr128BE<Aes128>` / `Ctr128BE<Aes256>`) tanlaydi; `key.len() != 32 && != 64 -> skip`.
- `vdsrv.rs`: info keshi va tarmoq tekshiruvi ham 64 hex ni qabul qildi.
- Testlar: AES-256 roundtrip + noto'g'ri uzunlik rad etilishi qo'shildi (4/4 OK).

**Qoida:** Kalit uzunligiga bog'liq cheklov uch joyda bir xil bo'lishi shart:
worker (yaratuvchi), web (brauzer), ilova (Rust/Kotlin). Bittasi yangi formatni
qo'llamasa — faqat o'sha yo'l sakraydi va xato KO'RINMAYDI (continue).

---

## 13. Kotlin ilova posteri — tekshiruv xulosasi (2026-12-10)

**Muammo (davomi):** 12-bo'limda Rust yadrosi tuzatildi, lekin foydalanuvchi
tushuntirdi: asosiy ilova KOTLIN (`ARUmultiplatform/android`), Rust
(`arumediatv-rs`) faqat test uchun. Kotlin tomoni tekshirildi.

**Tekshiruv natijasi (kod TO'G'RI, o'zgartirilmadi):**
- `VdImages.kt:70` — `i.key.length == 32 || i.key.length == 64` — 64 hex
  (AES-256) allaqachon qo'llanadi (commit `c59eb3c7`, 2026-12-03).
- `VdCtr.kt` — `SecretKeySpec(key, "AES")` — 16/32 baytni o'zi taniydi.
- `Http.kt` — `SignInterceptor` har so'rovga `X-App-Sig` qo'shadi (gate OK).
- `ImageStore.kt` — disk keshi `SecureStore.seal/open` bilan; buzilgan
  `.t.bin` o'chirilib qayta yuklanadi; `clearDisk()` mavjud.
- Oxirgi muvaffaqiyatli Kotlin build: run `47797758813` (2026-12-07 10:12,
  commit `f0da03c7`) — artifact `arumediatv-native-252` — c59eb3c7'dan KEYIN,
  demak o'sha APK AES-256'ni biladi.

**Xulosa:** Kod muammosi YO'Q. Ehtimolliklar: (a) foydalanuvchi telefonidagi
APK eskirgan (2026-12-03 dan oldingi); (b) ilova disk keshida buzilgan/eski
nusxa; (c) 10+ animeda `photo_url` bo'sh (7-bo'lim) — ular hech qanday
yo'ldan ko'rinmaydi, vd omboriga yuklash kerak.

**Harakat:** `android-native.yml`ga `workflow_dispatch` qo'shildi — qo'lda
yangi APK build qilish mumkin (`gh workflow run android-native.yml`).
Push o'zi ham yangi build ishga tushiradi.

**Qoida:** Ilova xatosi deb yozishdan oldin: (1) build qachon, qaysi
commit'dan — tekshir; (2) kod haqiqatan o'sha xususiyatni biladimi —
git log bilan tekshir; (3) eski APK + kesh — eng ko'p uchraydigan sabab.

---

## 14. Poster solishtirish: agent vs ilova yuklashi (2026-12-10)

**Savol:** Agent yuklagan poster ilovada ko'rinmaydi, foydalanuvchi ilova
orqali yuklagani ko'rinadi — format farqi bormi?

**Tekshiruv (ts=107..111):**
- Agent (bridge `vdsmall` -> `small_admin`) va ilova (`PUT /api/vd/small` ->
  `small`) IKKALASI ham `store_small()` ga boradi — bir xil 64 hex (AES-256)
  kalit, bir xil VD kanali, bir xil shifrlash. FORMAT FARQI YO'Q.
- Laputa: agent yuklagan `anime_1796881666732.jpg` (53 303 B) va ilova orqali
  yuklangan `anime_1796911029136.jpg` (53 303 B) — bir xil rasm, bir xil zanjir.
- Ilova orqali yuklangan fayl `attach_sweep` bilan `anime_db.photo_vd_*`
  ustunlariga bog'landi (chunks=1, klen=64) — hamma narsa ishlayapti.

**`imginfo` qidiruv tartibi** (`meta_many`): (1) mintaqa meta keshi, (2) egasi
jadvali (`anime_db WHERE photo_url=? AND photo_vd_chunks>0`), (3) `vd_queue`
`ready` qatorlari. Fayl uch joydan birida bo'lishi shart.

**Agent fayli nega ko'rinmaydi:** foydalanuvchi yangi poster yuklagach ilova
`anime_db.photo_url` ni yangi nomga almashtirdi va eski `photo_vd_*`
ma'lumoti tozalandi -> eski fayl uch joyni birortasida yo'q -> `imginfo`
`{}` qaytaradi. Faylning o'zi kanalda turgan bo'ladi (egasisiz chiqindi,
`tgclean` bilan tozalanadi). Bu YUKLASH formati emas, MA'LUMOT UYLASH
(ownership) masalasi: rasm faqat uning `photo_url`si uning nomini ko'rsatsa
ko'rinadi.

**Xulosa:** Ilovaning yuklash va ko'rsatish zanjiri to'liq ishlayapti
(foydalanuvchi o'zi yuklab, o'zi ko'rdi). Dastlabki "ilovada ko'rinmaslik"
eski APK/kesh muammosi bo'lgan; 10+ animeda esa `photo_url` bo'sh —
posterni AVVAL yuklash kerak (vd omborga), keyin ko'rinadi.

**Qoida:** Rasim `imginfo` uchta manbadan topiladi: kesh, egasi jadvali,
`vd_queue`. `photo_url` o'zgarsa eski fayl EGASIZ qoladi (ko'rinmaydi,
kanalda chiqindi). Orfannlarni davriy tozalash (`tgclean`) kerak.

---

## 15. Bem (anime 16) to'liq tozalash va qayta navbatga qo'yish (2026-12-11)

**Muammo:** Bem qismlarini AniPeak'dan qayta navbatga qo'yganda yuklovchi
`Series not found (HTTP 404)` bilan o'lgan. Sabab: foydalanuvchi "kanal o'zgargan"
deb aytdi — AniPeak'da fasllar ro'yxatida AXLAT fasl paydo bo'lgan.

**Tashxis:**
- `peak_seasons` 2 ta fasl qaytardi:
  - `95321695-...` — "-fasl" (nomlanmagan, count=2) → `peak_episodes` unga **404**;
  - `b496d9a4-...` — "1-fasl" (count=26) → HAQIQIY fasl.
- `cmd_peakq`/`cmd_peakspeed` doim `seasons[0]`ni olib axlat faslga tushibdi.
- Qiziq: qidiruv item uuid ham `b496d9a4` — serial uuid 1-fasl bilan bir xil.

**Tuzatish:**
1. `anibla_agent.py`: `peakq`/`peakspeed` endi eng KO'P qismli faslni tanlaydi
   (`max(seasons, key=count)`).
2. `season` act orqali 16/1 bo'limini qayta yaratish (tavsif AniPeak synopsisdan,
   studiya Dai-Ichi Douga, 1968, TV, Completed) — original spec git tarixdan
   (`c9b69065`) olindi.
3. `peakqueue a1=b496d9a4, a2="16/", a3="1-26"` → **26/26 navbatga qo'yildi, XATOSIZ**.
4. `ci/ENCODE_PAUSE` 0 qilindi — kodlash qayta ishga tushdi.
5. Kanal tasdiqlandi: `ci/TG_CHANNEL_ID` va `ci/VD_CHANNEL_ID` = `-1005935278142`
   (kodlangan fayllar), xom qismlar `botup.enc` = `-1005993866155`.

**Qoida:**
- `peak_seasons` natijasida `seasons[0]`ga ishonib bo'lmaydi — axlat "-fasl"
  bo'lishi mumkin. Har doim eng ko'p qismli (count) faslni tanla.
- Agent rejimlari: top-level rejim `sql` (sqlq faqat bridge act nomi).
- Kodlashni to'xtatgan bo'lsa (`ENCODE_PAUSE=1`), navbat tozalangach 0 qilishni
  unutma.

**Poster muammosining asl sababi (qo'shimcha, 2026-12-11):**

Boshqa sessiya Bemni `peakadd` rejimida yaratgan edi: poster avval `_vd_poster()`
 bilan **vd omborga** (vdsmall → shifrlangan, VD kanal) yuklanadi va `photo_url` ga
bare nom (`anime_*.jpg`) yoziladi. Ilova esa poster olish uchun `imginfo`/`vd/img`
zanjiridan foydalanadi va vd nomi zanjirini biladi → ko'rinadi.

Men qayta yaratishda `photo_url` ga **tashqi CDN havolasini** yozdim — ilova
vd zanjirida bunday nomni topolmaydi, `tg.fetchBytes` fallback ham tashqi CDN'dan
ololmaydi → QORA rasm. Bundan tashqari, `tgclean` (54 xabar) bilan VD kanal
xabarlarini o'chirganimda boshqa sessiya yuklagan poster blob'lari ham ketgan edi.

**Tuzatish (ishladi):** `vdposter` rejimi bilan poster qayta yuklandi
(`anime_1796965029572.jpg`, `season_1796965120637.jpg` — ready, AES-256 key),
so'ngra `photo_url` lar UPDATE qilindi + CACHE_REFRESH.

**Qoida:** `photo_url` FAQAT vd ombor bare nomi bo'lsin (`vdposter` rejimi).
Tashqi CDN havolani hech qachon ilova uchun photo_url qilib yozma — ilova ko'rmaydi.
`tgclean` bilan kanal xabarlarini o'chirishda poster blob'lari ham o'chishini hisobga ol.

---

## Umumiy qoidalar (har bir ishda)




1. **Ochirish/yozishdan oldin tekshir** — bazada nima borini SELECT bilan ko'r.
2. **Rasmlar** — faqat `vdsmall` (kanalga, shifrlangan), bazada bare nom.
3. **To'g'ridan-to'g'ri DB yozuvdan keyin** — keshni yangilash (CACHE_REFRESH).
4. **Yangi akt kerak bo'lsa** — `worker/src/bridge.rs`ga qo'shib, `cargo check`, deploy kutib
   keyin ishlatish.
5. **Xatolarni shu faylga yozib borish** — xato + tuzatish + qoida.
6. **Faqat main branchga push**, encode tokenni kod/secretga yozmaslik (faqat shifrlangan
   fayllar: `*.enc`).

## 16. AniPeak havola muammosi — sentinel + claim paytida yangi havola (2026-12-11)

**Muammo**: AniPeak havolalari vaqtinchalik (~2-3 soat). `queue` act navbatga tushish
paytida havolani olib qo'yardi; ish navbatda kutib turganda havola o'lib qolar edi.
17/1/48 (job 369) 3+ soat qotib qolganining asl sababi shu — havola eskirgan,
yuklovchi 0.0% da qotgan.

**Yechim**:
1. `worker/src/bridge.rs` `queue` act: anipeak berilsa endi havola OLINMAYDI —
   sentinel yoziladi: `anipeak://<uuid>|<group>|<h>`. Navbatga qo'yish tezlashdi
   (104 qism uchun alohida API chaqiruv yo'q).
2. `worker/src/anibla.rs` `claim`: job olinganda `url` `anipeak://` bilan boshlansa
   `anipeak::pick_video` bilan YANGI havola olinadi; xato bo'lsa job `error` +
   keyingi ishga o'tadi. Commit `7ca2d970`, deploy success.
3. Mavjud 83 ta navbat ishi (17/1/48-104, 18/1/1-26) bitta acts run'da
   `UPDATE anibla_jobs SET url='anipeak://<uuid>|HSUB|0'` bilan sentinelga
   o'tkazildi. Tekshiruv: `COUNT(*) url LIKE 'anipeak://%'` = 83 ✅.

**Qoidalar**:
- AniPeak havolasini hech qachon DB'da saqlamang — faqat sentinel; yangi havola
  faqat claim paytida olinadi.
- AniPeak'da fasl tanlashda `max(seasons, key=count)` (axlat "-fasl" 404 muammosi).
