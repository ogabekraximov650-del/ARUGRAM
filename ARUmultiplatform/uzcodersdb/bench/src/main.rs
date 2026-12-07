//! UZ: UZCODERSDB ni SQLite, PostgreSQL va MySQL bilan bir xil yuklama ostida taqqoslash. Har bir baza ALOHIDA jarayonda ishga tushadi (xotira sof o'lchanadi); natija — bitta JSON qator.
//! EN: benchmark of UZCODERSDB against SQLite, PostgreSQL and MySQL under the same workload. One backend per process (clean RSS); output is one JSON line.
//! RU: сравнение UZCODERSDB с SQLite, PostgreSQL и MySQL на одной нагрузке; один бэкенд на процесс; вывод — одна строка JSON.
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, Debug)]
enum P { I(i64), T(String), F(f64) }

trait Backend {
    fn name(&self) -> String;
    fn setup(&mut self);
    fn exec(&mut self, sql: &str, p: &[P]);
    /// qaytgan qatorlar soni / number of rows returned
    fn query(&mut self, sql: &str, p: &[P]) -> usize;
}

// ── uzcodersdb ───────────────────────────────────────────────────────────────────────────────────────
struct Aru { db: uzcodersdb::Database }
impl Aru {
    fn new(relaxed: bool) -> Aru {
        let dir = std::env::temp_dir().join(format!("uzcodersdb_bench_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let sync = if relaxed { uzcodersdb::Sync::Never } else { uzcodersdb::Sync::Always };
        Aru { db: uzcodersdb::Database::open(&dir, sync).expect("open") }
    }
}
fn av(p: &[P]) -> Vec<uzcodersdb::Value> {
    p.iter().map(|x| match x { P::I(i) => uzcodersdb::Value::Int(*i), P::T(s) => uzcodersdb::Value::Text(s.clone()), P::F(f) => uzcodersdb::Value::Real(*f) }).collect()
}
impl Backend for Aru {
    fn name(&self) -> String { "uzcodersdb".into() }
    fn setup(&mut self) { self.db.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, a INTEGER, b TEXT, c REAL)", &[]).unwrap(); }
    fn exec(&mut self, sql: &str, p: &[P]) { self.db.execute(sql, &av(p)).unwrap(); }
    fn query(&mut self, sql: &str, p: &[P]) -> usize { self.db.execute(sql, &av(p)).unwrap().rows.len() }
}

// ── SQLite (rusqlite, bundled) ─────────────────────────────────────────────────────────────────────────
struct Lite { c: rusqlite::Connection }
impl Lite {
    fn new(relaxed: bool) -> Lite {
        let path = std::env::temp_dir().join(format!("uzcodersdb_bench_{}.sqlite", std::process::id()));
        for ext in ["", "-wal", "-shm", "-journal"] { let _ = std::fs::remove_file(format!("{}{}", path.display(), ext)); }
        let c = rusqlite::Connection::open(path).unwrap();
        c.execute_batch(&format!("PRAGMA journal_mode=WAL; PRAGMA synchronous={};", if relaxed { "OFF" } else { "FULL" })).unwrap();
        Lite { c }
    }
}
fn sv(p: &[P]) -> Vec<rusqlite::types::Value> {
    p.iter().map(|x| match x { P::I(i) => rusqlite::types::Value::Integer(*i), P::T(s) => rusqlite::types::Value::Text(s.clone()), P::F(f) => rusqlite::types::Value::Real(*f) }).collect()
}
impl Backend for Lite {
    fn name(&self) -> String { "sqlite".into() }
    fn setup(&mut self) { self.c.execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY, a INTEGER, b TEXT, c REAL)").unwrap(); }
    fn exec(&mut self, sql: &str, p: &[P]) {
        if sql == "BEGIN" || sql == "COMMIT" { self.c.execute_batch(sql).unwrap(); return; }
        if sql.starts_with("CREATE") { self.c.execute_batch(sql).unwrap(); return; }
        self.c.prepare_cached(sql).unwrap().execute(rusqlite::params_from_iter(sv(p))).unwrap();
    }
    fn query(&mut self, sql: &str, p: &[P]) -> usize {
        let mut st = self.c.prepare_cached(sql).unwrap();
        let mut rows = st.query(rusqlite::params_from_iter(sv(p))).unwrap();
        let mut n = 0;
        while let Some(r) = rows.next().unwrap() { let _ = r.get_ref(0).unwrap(); n += 1; }
        n
    }
}

// ── PostgreSQL ───────────────────────────────────────────────────────────────────────────────────────
struct Pg { c: postgres::Client, stmts: HashMap<String, postgres::Statement> }
impl Pg {
    fn new() -> Pg {
        let url = std::env::var("PG_URL").expect("PG_URL kerak (e.g. host=localhost user=postgres password=... dbname=postgres)");
        let c = postgres::Client::connect(&url, postgres::NoTls).expect("postgres ulanmadi");
        Pg { c, stmts: HashMap::new() }
    }
    fn conv(sql: &str) -> String {
        let mut n = 0;
        let mut out = String::new();
        for ch in sql.chars() { if ch == '?' { n += 1; out.push('$'); out.push_str(&n.to_string()); } else { out.push(ch); } }
        out
    }
    fn stmt(&mut self, sql: &str) -> postgres::Statement {
        if let Some(s) = self.stmts.get(sql) { return s.clone(); }
        let s = self.c.prepare(&Self::conv(sql)).unwrap();
        self.stmts.insert(sql.to_string(), s.clone());
        s
    }
}
fn pv(p: &[P]) -> Vec<Box<dyn postgres::types::ToSql + Sync>> {
    p.iter().map(|x| -> Box<dyn postgres::types::ToSql + Sync> { match x { P::I(i) => Box::new(*i), P::T(s) => Box::new(s.clone()), P::F(f) => Box::new(*f) } }).collect()
}
impl Backend for Pg {
    fn name(&self) -> String { "postgresql".into() }
    fn setup(&mut self) {
        self.c.batch_execute("DROP TABLE IF EXISTS t; CREATE TABLE t (id BIGINT PRIMARY KEY, a BIGINT, b TEXT, c DOUBLE PRECISION)").unwrap();
    }
    fn exec(&mut self, sql: &str, p: &[P]) {
        if sql == "BEGIN" || sql == "COMMIT" || sql.starts_with("CREATE") { self.c.batch_execute(sql).unwrap(); return; }
        let st = self.stmt(sql);
        let b = pv(p);
        let refs: Vec<&(dyn postgres::types::ToSql + Sync)> = b.iter().map(|x| &**x).collect();
        self.c.execute(&st, &refs).unwrap();
    }
    fn query(&mut self, sql: &str, p: &[P]) -> usize {
        let st = self.stmt(sql);
        let b = pv(p);
        let refs: Vec<&(dyn postgres::types::ToSql + Sync)> = b.iter().map(|x| &**x).collect();
        self.c.query(&st, &refs).unwrap().len()
    }
}

// ── MySQL ────────────────────────────────────────────────────────────────────────────────────────────
struct My { c: mysql::Conn }
impl My {
    fn new() -> My {
        let url = std::env::var("MYSQL_URL").expect("MYSQL_URL kerak (e.g. mysql://root:pw@127.0.0.1:3306/bench)");
        My { c: mysql::Conn::new(mysql::Opts::from_url(&url).expect("MYSQL_URL noto'g'ri")).expect("mysql ulanmadi") }
    }
}
fn mv(p: &[P]) -> mysql::Params {
    mysql::Params::Positional(p.iter().map(|x| match x { P::I(i) => mysql::Value::Int(*i), P::T(s) => mysql::Value::Bytes(s.clone().into_bytes()), P::F(f) => mysql::Value::Double(*f) }).collect())
}
impl Backend for My {
    fn name(&self) -> String { "mysql".into() }
    fn setup(&mut self) {
        use mysql::prelude::Queryable;
        self.c.query_drop("DROP TABLE IF EXISTS t").unwrap();
        self.c.query_drop("CREATE TABLE t (id BIGINT PRIMARY KEY, a BIGINT, b VARCHAR(64), c DOUBLE) ENGINE=InnoDB").unwrap();
    }
    fn exec(&mut self, sql: &str, p: &[P]) {
        use mysql::prelude::Queryable;
        if sql == "BEGIN" || sql == "COMMIT" || sql.starts_with("CREATE") { self.c.query_drop(sql).unwrap(); return; }
        self.c.exec_drop(sql, mv(p)).unwrap();
    }
    fn query(&mut self, sql: &str, p: &[P]) -> usize {
        use mysql::prelude::Queryable;
        self.c.exec::<mysql::Row, _, _>(sql, mv(p)).unwrap().len()
    }
}

// ── yuklama / workload ───────────────────────────────────────────────────────────────────────────────
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    fn below(&mut self, n: u64) -> u64 { self.next() % n.max(1) }
}

fn peak_rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok()))
        .map_or(0.0, |kb| kb / 1024.0)
}

fn timed<F: FnMut()>(mut f: F) -> f64 { let t = Instant::now(); f(); t.elapsed().as_secs_f64() }

fn run(b: &mut dyn Backend, n: i64) -> Vec<(&'static str, u64, f64)> {
    let mut out: Vec<(&'static str, u64, f64)> = vec![];
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    b.setup();

    // 1) INSERT: 1000 qatordan tranzaksiyalarda / inserts, 1000 rows per transaction
    let secs = timed(|| {
        let mut i = 0;
        while i < n {
            b.exec("BEGIN", &[]);
            for _ in 0..1000.min(n - i) {
                b.exec("INSERT INTO t (id, a, b, c) VALUES (?, ?, ?, ?)", &[P::I(i + 1), P::I(i % 1000), P::T(format!("name-{i}")), P::F(i as f64 * 0.5)]);
                i += 1;
            }
            b.exec("COMMIT", &[]);
        }
    });
    out.push(("insert", n as u64, secs));

    // 2) nuqtali o'qish / point lookups by primary key
    let ops = (n / 2).max(1) as u64;
    let secs = timed(|| { for _ in 0..ops { let id = 1 + rng.below(n as u64) as i64; assert_eq!(b.query("SELECT id, a, b, c FROM t WHERE id = ?", &[P::I(id)]), 1); } });
    out.push(("point_select", ops, secs));

    // 3) indeks yaratish (bir marta) / create index (one op)
    let secs = timed(|| b.exec("CREATE INDEX ia ON t(a)", &[]));
    out.push(("create_index", 1, secs));

    // 4) indeks bo'yicha qidiruv (~n/1000 qator) / secondary index lookups
    let ops = 2000u64;
    let secs = timed(|| { for _ in 0..ops { let a = rng.below(1000) as i64; b.query("SELECT id, b FROM t WHERE a = ?", &[P::I(a)]); } });
    out.push(("index_select", ops, secs));

    // 5) diapazon + ORDER BY + LIMIT / range scan
    let secs = timed(|| { for _ in 0..ops { let id = 1 + rng.below(n as u64) as i64; b.query("SELECT id, a FROM t WHERE id >= ? ORDER BY id LIMIT 100", &[P::I(id)]); } });
    out.push(("range_scan", ops, secs));

    // 6) UPDATE (100 tadan tranzaksiyada) / updates
    let ops = (n / 10).max(1) as u64;
    let secs = timed(|| {
        let mut k = 0;
        while k < ops {
            b.exec("BEGIN", &[]);
            for _ in 0..100.min(ops - k) { let id = 1 + rng.below(n as u64) as i64; b.exec("UPDATE t SET c = c + 1 WHERE id = ?", &[P::I(id)]); k += 1; }
            b.exec("COMMIT", &[]);
        }
    });
    out.push(("update", ops, secs));

    // 7) agregatlar / full-table aggregates
    let ops = 20u64;
    let secs = timed(|| { for _ in 0..ops { assert_eq!(b.query("SELECT COUNT(*), SUM(a), MIN(a), MAX(a) FROM t", &[]), 1); } });
    out.push(("aggregate", ops, secs));

    // 8) DELETE
    let ops = (n / 10).max(1) as u64;
    let secs = timed(|| {
        let mut k = 0;
        while k < ops {
            b.exec("BEGIN", &[]);
            for _ in 0..100.min(ops - k) { b.exec("DELETE FROM t WHERE id = ?", &[P::I(k as i64 + 1)]); k += 1; }
            b.exec("COMMIT", &[]);
        }
    });
    out.push(("delete", ops, secs));

    // tekshiruv / sanity: o'chirilgandan keyin qolgan qatorlar soni
    let left = b.query("SELECT id FROM t WHERE id > ? ORDER BY id LIMIT 1", &[P::I(ops as i64)]);
    assert_eq!(left, 1, "delete'dan keyin qator qolishi kerak");
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let backend = get("--backend").unwrap_or_else(|| "uzcodersdb".into());
    let relaxed = args.iter().any(|a| a == "--relaxed");
    let n: i64 = get("--n").and_then(|s| s.parse().ok()).or_else(|| std::env::var("BENCH_N").ok().and_then(|s| s.parse().ok())).unwrap_or(100_000);
    let mut b: Box<dyn Backend> = match backend.as_str() {
        "uzcodersdb" => Box::new(Aru::new(relaxed)),
        "sqlite" => Box::new(Lite::new(relaxed)),
        "postgresql" => Box::new(Pg::new()),
        "mysql" => Box::new(My::new()),
        x => { eprintln!("noma'lum backend: {x}"); std::process::exit(2) }
    };
    let name = b.name();
    let res = run(&mut *b, n);
    let in_process = matches!(backend.as_str(), "uzcodersdb" | "sqlite");
    let mode = if !in_process { "durable(server)" } else if relaxed { "relaxed(no-fsync)" } else { "durable(fsync)" };
    let mut s = format!("{{\"backend\":\"{}\",\"mode\":\"{}\",\"n\":{},\"rss_mb\":{:.1},\"in_process\":{},\"results\":{{", name, mode, n, peak_rss_mb(), in_process);
    for (i, (k, ops, secs)) in res.iter().enumerate() {
        if i > 0 { s.push(','); }
        s.push_str(&format!("\"{}\":{{\"ops\":{},\"secs\":{:.4},\"ops_per_sec\":{:.1}}}", k, ops, secs, *ops as f64 / secs.max(1e-9)));
    }
    s.push_str("}}");
    println!("{s}");
}
