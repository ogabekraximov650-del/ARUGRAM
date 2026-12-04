# ARU Space — virtual makon (Kotlin + Jetpack Compose + Rust)

Noldan yoziladigan "ikki makon" ilovasi: boshqa ilovalarni alohida makonga qo'shadi. Texnologiya: **Kotlin + Compose** (interfeys) va
**Rust** (og'ir ishlar: APK/ZIP/AXML tahlili, imzo, virtual ombor). Kotlin Rust bilan **JNA** orqali gaplashadi (`ds_*` C funksiyalari).

- Paket: `uz.aruspace.app`, nomi **ARU Space**, o'zbekcha interfeys.
- Yig'ish va testlar **FAQAT GitHub Actions'da** (`.github/workflows/dualspace-android.yml`): Rust testlari -> Rust yadrosi (32+64 bit) ->
  Kotlin testlari -> imzolangan APK -> **Telegram "Saqlangan xabarlar"ga yuboriladi** (`tool/notify/send_apk.py`).

## Tuzilma

| Joy | Nima |
|---|---|
| `rust/src/zipfile.rs` | ZIP/APK o'quvchi (markaziy katalog, deflate) |
| `rust/src/axml.rs` | AndroidManifest.xml (ikkilik XML) tahlilchisi: paket, versiya, ruxsatlar, komponentlar, MAIN/LAUNCHER |
| `rust/src/sig.rs` | Sertifikatni O'QISH (v1 PKCS#7, v2/v3 imzo bloki) va SHA-1/SHA-256 izi. **Imzoni tekshirmaydi** |
| `rust/src/store.rs` | Virtual ombor: tahlil, o'rnatish (APK nusxasi + mos ABI uchun `.so`), ro'yxat, tozalash, olib tashlash |
| `rust/src/lib.rs` | C ABI (`ds_*`), JSON javob, panic'dan himoya |
| `app/src/main/java/uz/aruspace/app/core` | JNA ko'prigi + JSON modellari (`DsCore`, `DsJson`) |
| `app/src/main/java/uz/aruspace/app/ui`, `data` | Compose ekranlari (Makon, Qo'shish, Sozlama), `SpaceViewModel`, `SpaceRepository` |
| `app/src/test/resources/golden_*.json` | Rust JSON'i bilan Kotlin modellari mosligining "oltin" namunalari (`cargo test golden` tekshiradi) |

## Bosqichlar (halol holat)

1. **Poydevor (TAYYOR, telefonda tekshirilgan):** ilovani tahlil qilish, makonga qo'shish/olib tashlash/tozalash, Compose interfeysi.
   Rust tomoni 30 ta testdan o'tadi va haqiqiy 21 MB APK bo'yicha `androguard` bilan solishtirilgan (paket, versiya, 212 ruxsat, komponentlar, sertifikat SHA-1).
2. **Virtual ishga tushirish (YOZILDI, telefonda hali SINALMAGAN):** `engine/` — har bir virtual ilova alohida stub jarayonda (`:p0..:p9`).
   - `Engine.launch` stub activity'ni ochadi; ilova jarayonida `HiddenApi` (meta-reflection) -> `SpaceInstrumentation` -> `LaunchSwap`
     (`ActivityThread.mH` callback: `EXECUTE_TRANSACTION`dagi `LaunchActivityItem.mInfo/mIntent` virtual activity'ga almashtiriladi) ->
     `Hooks` (IPackageManager, IActivityTaskManager, IActivityManager proksilari) -> `ContextPatcher` (`mBasePackageName/mOpPackageName` = asosiy ilova).
   - Virtual paketning `ApplicationInfo`si tizimning o'z `getPackageArchiveInfo`sidan olinib, yo'llar (APK, native, ma'lumot papkasi) ombor yo'llariga almashtiriladi.
   - Hozircha: **Android 10+**, **faqat asosiy (launcher) activity va undan ochiladigan ichki activity'lar**. Servis, provayder, broadcast, bildirishnoma, implicit intent — YO'Q.
   - Muammo bo'lsa: Sozlama > **Jurnalni ulashish** (`DSENG` tegi dvigatel qadamlarini ko'rsatadi).
3. **Google xizmatlari (REJA, foydalanuvchi talabi):** Google xizmatlari (GMS) ORQA FONDA ishlashi kerak; virtual ilovada "Google orqali kirish" bosilganda
   Google hisob yo'q bo'lsa avtomatik hisob qo'shish sahifasiga yo'naltirilishi kerak. Bu 2-bosqich barqaror bo'lgandan keyin: servis/provayder virtualizatsiyasi,
   AccountManager ilgagi (hisob so'rovi bo'sh bo'lsa `addAccount` oynasi), GMS jarayonlarini orqa fonda saqlash. Oldingi tajriba: Redmi 9A (2 GB) da xotira yetishmaydi.

## Mahalliy tekshiruv (yig'ishsiz)

```
cd ARUmultiplatform/dualspace/rust && cargo test
# Rust JSON o'zgarsa golden fayllarni yangilash:  DS_UPDATE_GOLDEN=1 cargo test golden
cargo run --example parse_apk -- <apk> [<ombor_papkasi>]
```

## Xavfsizlik

- Virtual omborga faqat tekshirilgan paket nomlari (`[A-Za-z0-9._]`, `..` yo'q) qabul qilinadi; ZIP ichidagi `..` bor `.so` nomlari tashlab ketiladi.
- Virtual ilovalar ASOSIY ilovaning UID'ida ishlaydi, shuning uchun manifestda ular ishlata oladigan ruxsatlar (INTERNET, CAMERA, ...) e'lon qilingan; `QUERY_ALL_PACKAGES` — o'rnatilgan ilovalar ro'yxati uchun.
- Dvigatel (2-bosqich) tizim ichki (hidden) API'laridan reflection orqali foydalanadi: Android versiyasiga bog'liq, hozir Android 10 uchun yozilgan.
