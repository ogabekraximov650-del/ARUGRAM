# UZCODERSDB

UZ: Rust tilida noldan yozilgan ichki (embedded) baza. Dvigatel (`engine/`) HECH QANDAY tashqi kutubxonaga bog'liq emas (`[dependencies]` bo'sh; CI buni tekshiradi).
EN: An embedded database written from scratch in Rust. The engine has zero external dependencies (CI enforces an empty `[dependencies]`).
RU: Встраиваемая база данных, написанная с нуля на Rust. Движок не имеет внешних зависимостей (CI проверяет пустой `[dependencies]`).

## Nima bor / What exists
- Saralangan KV (BTreeMap) + CRC32 bilan o'ralgan WAL (bitta yozuv = bitta atomik paket) + snapshot/checkpoint; ochilishda buzilgan dumni kesadi; qayta o'ynash idempotent.
- `Sync::Always` (har commitda fsync) va `Sync::Never`.
- Tranzaksiyalar (BEGIN/COMMIT/ROLLBACK), rowid jadvallar, ikkilamchi va unikal indekslar, oddiy rejalovchi (PK tengligi/diapazoni, indeks, to'liq skan).
- SQL qismi: CREATE/DROP TABLE/INDEX, INSERT, SELECT (WHERE, ORDER BY, LIMIT, COUNT/SUM/MIN/MAX/AVG), UPDATE, DELETE, LIKE/IN/BETWEEN, 3 qiymatli mantiq.

## Halol cheklovlar / Honest limits
- Ma'lumot xotirada turadi (RSS SQLite'dan yuqori) — disk B-daraxti keyingi bosqich.
- Bitta yozuvchi (`&mut self`); parallel o'quvchilar yo'q.
- GROUP BY, JOIN, kompozit PK hali yo'q.

## Testlar / Tests
- `cargo test -p uzcodersdb` — dvigatel testlari.
- `cargo test --release -p uzcodersdb-bench --test differential` — tasodifiy buyruqlar SQLite bilan solishtiriladi (asosiy to'g'rilik kafolati).
- `uzcodersdb-bench --backend {uzcodersdb|sqlite|postgresql|mysql} [--relaxed] [--n N]` — taqqoslash. CI (`.github/workflows/uzcodersdb.yml`) hammasini ishga tushirib jadvalni Actions summary'ga yozadi.
- Eslatma: PostgreSQL/MySQL — server (tarmoq kechikishi bor), shuning uchun eng adolatli taqqoslash — SQLite bilan.
