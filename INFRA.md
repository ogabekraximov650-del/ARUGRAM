# Infratuzilma (haqiqiy holat)

Bu fayl ataylab yozildi: kod ichidagi ba'zi izohlar eskirgan va noto'g'ri taassurot beradi.

## Baza — Ample kompyuterida

- Baza **Ample kompyuterida** ishlaydi. Worker barcha SQL so'rovlarni shu yerga yuboradi:
  `worker/src/lib.rs` → `db_endpoint()` → `if let Some(a) = ample_cfg(env) { return Ok(a); }`.
- Sozlama: `AMPLE_URL` (https://…) + `AMPLE_TOKEN` (worker secret'lari). Ikkalasi berilgan bo'lsa — **hamma** so'rov Ample'ga ketadi.
- **Turso ishlatilmaydi** (taxminan 2–3 oydan beri). Kodda `TURSO_URL` / `TURSO_TOKEN` faqat zaxira yo'li sifatida qolgan.
- Supabase (`SUPABASE_*`) va Neon (`NEON_URL`) ham ishlatilmaydi.
- ⚠️ `worker/src/lib.rs` dagi «Ample ishlatilmaydi (o'lik server)» izohi **eskirgan** — haqiqat teskarisi.
- Ample bazasi Turso/libSQL uslubidagi `/v2/pipeline` interfeysini beradi, ichi SQLite: `pragma_page_count()`, `pragma_page_size()`, `pragma_freelist_count()` kabi so'rovlar ishlaydi.

### Hajm (2026-12-12 holati)

| Ko'rsatkich | Qiymat |
|---|---|
| `page_size` | 4 096 bayt |
| `page_count` | 934 sahifa → **≈ 3,65 MB** |
| Band | 552 sahifa ≈ 2,16 MB |
| Bo'sh (freelist) | 382 sahifa ≈ 1,49 MB |

## Worker

- Rust (`worker/`), deploy — GitHub Actions `deploy` workflow orqali Cloudflare'ga (`https://arumediatv.uzcom.workers.dev`).
- Ya'ni HTTP so'rovlar Cloudflare orqali o'tadi, **ma'lumot esa Ample'dagi bazada** turadi.
- Deploy'ni qo'lda (sandbox'dan) qilib bo'lmaydi — sandbox'da tashqi tarmoq yo'q, faqat `gh` ishlaydi. Deploy faqat `worker/**` push → Actions orqali.

## AniBla agenti

- Buyruq kanali: `ci/agent_cmd.json` (push → `.github/workflows/anibla-agent.yml` ishga tushadi, `ts` har safar oshiriladi).
- Natija: `ci/agent_out.txt` (commit) + check-run annotatsiyasi (log 403, artefakt 401 bo'lsa ham o'qiladi).
- `workflow_dispatch` 401 (App'da `actions: write` yo'q) — shuning uchun faqat push orqali.

## Kanaldagi postlar

- Slaydshou postlar daftari: `slaydshoupost.md`. Agent shu faylga qarab **takror joylamaydi**; har post darhol faylga yoziladi va workflow uni commit qiladi.
- Ikkinchi himoya: baza `announced` jadvali (panel botdan qo'lda joylangan post ham qayta yuborilmaydi).
