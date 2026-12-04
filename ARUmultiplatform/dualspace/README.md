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

1. **Poydevor (HOZIR TAYYOR):** ilovani tahlil qilish, makonga qo'shish/olib tashlash/tozalash, ro'yxat, Compose interfeysi.
   Rust tomoni 29 ta testdan o'tadi va haqiqiy 21 MB APK (`com.ludashi.superboost`) bo'yicha `androguard` bilan solishtirilgan:
   paket, versiya, 212 ruxsat, 375 activity, 119 servis, 19 receiver, 111 provayder, sertifikat SHA-1 — hammasi bir xil.
2. **Dvigatel (HALI YO'Q):** virtual ISHGA TUSHIRISH — stub activity/servis/provayderlar, ilova jarayonini yaratish, `ActivityThread`/Binder
   xizmatlarini (ActivityManager, PackageManager, AccountManager ...) almashtirish, fayl yo'llarini yo'naltirish (Rust). "Ochish" tugmasi
   shu bosqichgacha tushuntirish ko'rsatadi.
3. **Google xizmatlari (2-bosqichdan keyin):** GMS bilan ishlash.

## Mahalliy tekshiruv (yig'ishsiz)

```
cd ARUmultiplatform/dualspace/rust && cargo test
# Rust JSON o'zgarsa golden fayllarni yangilash:  DS_UPDATE_GOLDEN=1 cargo test golden
cargo run --example parse_apk -- <apk> [<ombor_papkasi>]
```

## Xavfsizlik

- Virtual omborga faqat tekshirilgan paket nomlari (`[A-Za-z0-9._]`, `..` yo'q) qabul qilinadi; ZIP ichidagi `..` bor `.so` nomlari tashlab ketiladi.
- Tarmoq ruxsati yo'q (`INTERNET` so'ralmaydi). `QUERY_ALL_PACKAGES` faqat o'rnatilgan ilovalar ro'yxati uchun.
