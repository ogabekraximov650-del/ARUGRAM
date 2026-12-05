# mangaweb — ARUManga (Telegram Mini App)

Manga o'qish sayti: Telegram ichida ochiladigan Mini App. `web/` papkasidagi
(arumediatv) uslubida, lekin alohida va ancha kichik loyiha.

## Ishga tushirish (lokal)

```
cd mangaweb
npm install
node build.mjs     # dist/ tayyor bo'ladi
```

Lokal sinash: Mini App faqat Telegram ichida ochiladi (`initData` bo'lsa yuklanadi).
Telegram Desktop'da bot orqali ochib ko'rish mumkin.

## Tuzilish

| Joy | Nima |
|---|---|
| `src/index.html` | Qobiq: Telegram'dan tashqarida 404, ichida `js/app.js` yuklanadi |
| `src/js/app.js` | Kirish nuqtasi: tema, router, birinchi ekran |
| `src/js/tg.js` | `tg` (WebApp obyekti), `tgUser()` |
| `src/js/router.js` | `push(create, {transition})`, `back()` — BackButton bilan |
| `src/js/screens/` | Ekranlar: har biri `createX(el, ...)` funksiyasi |
| `src/css/` | Klasslar `mw-` prefiks bilan; build hammasini birlashtiradi |
| `build.mjs` | esbuild: `dist/` ga yig'adi (css bitta fayl, versiya bilan) |

## Kelgusi qadamlar

- Manga ro'yxati va qidiruv ekrani (`screens/catalog.js`)
- Manga sahifasi (boltim, tavsif, bo'limlar)
- O'qish ekrani (sahima almashtirish, keyingi/oldingi bob)
- Server API (worker'da yoki alohida) va `api.js`
- Deploy workflow (`deploy-mangaweb.yml` → Cloudflare Pages)
