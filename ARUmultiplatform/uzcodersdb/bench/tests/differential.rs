//! UZ: DIFFERENSIAL TEST — bir xil tasodifiy buyruqlar UZCODERSDB va SQLite'da bajariladi, natijalar (qatorlar, xato/muvaffaqiyat) bir xil bo'lishi shart.
//! EN: differential fuzz test — the same random statements run on UZCODERSDB and SQLite; rows and success/failure must match.
//! RU: дифференциальный тест — одни и те же случайные запросы в UZCODERSDB и SQLite, результаты должны совпадать.
use rusqlite::types::Value as SV;
use uzcodersdb::{Database, Value};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    fn below(&mut self, n: u64) -> u64 { self.next() % n.max(1) }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T { &v[self.below(v.len() as u64) as usize] }
}

fn conv(v: SV) -> Value {
    match v { SV::Null => Value::Null, SV::Integer(i) => Value::Int(i), SV::Real(r) => Value::Real(r), SV::Text(s) => Value::Text(s), SV::Blob(b) => Value::Blob(b) }
}

fn sqlite_run(c: &rusqlite::Connection, sql: &str) -> Result<Vec<Vec<Value>>, String> {
    let mut st = c.prepare(sql).map_err(|e| e.to_string())?;
    let n = st.column_count();
    if n == 0 { st.execute([]).map_err(|e| e.to_string())?; return Ok(vec![]); }
    let mut rows = st.query([]).map_err(|e| e.to_string())?;
    let mut out = vec![];
    while let Some(r) = rows.next().map_err(|e| e.to_string())? {
        out.push((0..n).map(|i| conv(r.get::<_, SV>(i).unwrap())).collect());
    }
    Ok(out)
}

fn rnd_text(r: &mut Rng) -> String {
    let w = ["alpha", "beta", "gamma", "delta", "Anna", "anvar", "bobur", "x", "xy", "xyz", "a%b", "A_b"];
    r.pick(&w).to_string()
}
fn lit_int(r: &mut Rng) -> String { if r.below(12) == 0 { "NULL".into() } else { (r.below(40) as i64 - 5).to_string() } }
fn lit_txt(r: &mut Rng) -> String { if r.below(12) == 0 { "NULL".into() } else { format!("'{}'", rnd_text(r)) } }

fn pred(r: &mut Rng, depth: u32) -> String {
    if depth > 0 && r.below(3) == 0 {
        let op = if r.below(2) == 0 { "AND" } else { "OR" };
        return format!("({} {} {})", pred(r, depth - 1), op, pred(r, depth - 1));
    }
    if depth > 0 && r.below(10) == 0 { return format!("NOT ({})", pred(r, depth - 1)); }
    let ops = ["=", "!=", "<", "<=", ">", ">="];
    match r.below(9) {
        0 | 1 => format!("id {} {}", r.pick(&ops), r.below(60)),
        2 | 3 => format!("a {} {}", r.pick(&ops), r.below(40) as i64 - 5),
        4 => format!("a IS {}NULL", if r.below(2) == 0 { "NOT " } else { "" }),
        5 => format!("b {} '{}'", r.pick(&ops), rnd_text(r)),
        6 => format!("b {}LIKE '{}%'", if r.below(3) == 0 { "NOT " } else { "" }, ["a", "an", "x", "b", "A_"][r.below(5) as usize]),
        7 => format!("a {}IN ({}, {}, {})", if r.below(3) == 0 { "NOT " } else { "" }, r.below(10), r.below(40), r.below(40)),
        _ => format!("{} {} a", r.below(40), r.pick(&ops)),
    }
}

fn stmt(r: &mut Rng) -> (String, bool) {
    // (sql, tartibi qat'iymi) — tartibsiz SELECT natijasi saralab solishtiriladi
    match r.below(100) {
        0..=29 => (format!("INSERT INTO t (id, a, b) VALUES ({}, {}, {})", r.below(80), lit_int(r), lit_txt(r)), true),
        30..=39 => (format!("INSERT INTO t (a, b) VALUES ({}, {})", lit_int(r), lit_txt(r)), true),
        40..=49 => (format!("UPDATE t SET a = {} WHERE {}", lit_int(r), pred(r, 2)), true),
        50..=54 => (format!("UPDATE t SET a = a + {}, b = {} WHERE {}", r.below(5), lit_txt(r), pred(r, 1)), true),
        55..=64 => (format!("DELETE FROM t WHERE {}", pred(r, 2)), true),
        65..=79 => (format!("SELECT id, a, b FROM t WHERE {} ORDER BY id", pred(r, 3)), true),
        80..=86 => (format!("SELECT id, a FROM t WHERE {} ORDER BY a {}, id {} LIMIT {} OFFSET {}", pred(r, 2), ["ASC", "DESC"][r.below(2) as usize], ["ASC", "DESC"][r.below(2) as usize], r.below(10), r.below(5)), true),
        87..=90 => (format!("SELECT id FROM t WHERE {} ORDER BY id {} LIMIT {}", pred(r, 2), ["ASC", "DESC"][r.below(2) as usize], r.below(8) + 1), true),
        91..=95 => (format!("SELECT COUNT(*), COUNT(a), SUM(a), MIN(a), MAX(a), MIN(b), MAX(b) FROM t WHERE {}", pred(r, 2)), true),
        _ => (format!("SELECT id, a, b FROM t WHERE {}", pred(r, 2)), false),
    }
}

fn norm(mut rows: Vec<Vec<Value>>) -> Vec<Vec<Value>> {
    rows.sort_by(|a, b| { for (x, y) in a.iter().zip(b) { let o = uzcodersdb::value::total_cmp(x, y); if o != std::cmp::Ordering::Equal { return o; } } std::cmp::Ordering::Equal });
    rows
}

fn run_seed(seed: u64, steps: usize) {
    let mut rng = Rng(seed | 1);
    let c = rusqlite::Connection::open_in_memory().unwrap();
    let mut db = Database::memory();
    let ddl = "CREATE TABLE t (id INTEGER PRIMARY KEY, a INTEGER, b TEXT)";
    c.execute_batch(ddl).unwrap();
    db.execute(ddl, &[]).unwrap();
    // yarmi seed'larda indeks bilan sinaymiz / half of the seeds also use secondary indexes
    if seed % 2 == 0 {
        c.execute_batch("CREATE INDEX ia ON t(a); CREATE INDEX ib ON t(b)").unwrap();
        db.execute("CREATE INDEX ia ON t(a); CREATE INDEX ib ON t(b)", &[]).unwrap();
    }
    let mut in_tx = false;
    for step in 0..steps {
        // vaqti-vaqti bilan tranzaksiya ochamiz va ROLLBACK/COMMIT qilamiz
        if rng.below(25) == 0 {
            let cmd = if !in_tx { "BEGIN" } else if rng.below(2) == 0 { "COMMIT" } else { "ROLLBACK" };
            in_tx = cmd == "BEGIN";
            c.execute_batch(cmd).unwrap();
            db.execute(cmd, &[]).unwrap();
            continue;
        }
        let (sql, ordered) = stmt(&mut rng);
        let a = sqlite_run(&c, &sql);
        let b = db.execute(&sql, &[]).map(|r| r.rows).map_err(|e| e.to_string());
        match (a, b) {
            (Ok(x), Ok(y)) => {
                let (x, y) = if ordered { (x, y) } else { (norm(x), norm(y)) };
                assert_eq!(x, y, "seed {seed} step {step}: natija farq qildi\nSQL: {sql}");
            }
            (Err(_), Err(_)) => {}
            (Ok(x), Err(e)) => panic!("seed {seed} step {step}: SQLite muvaffaqiyatli ({} qator), UZCODERSDB xato: {e}\nSQL: {sql}", x.len()),
            (Err(e), Ok(_)) => panic!("seed {seed} step {step}: SQLite xato ({e}), UZCODERSDB muvaffaqiyatli\nSQL: {sql}"),
        }
    }
    if in_tx { c.execute_batch("ROLLBACK").unwrap(); db.execute("ROLLBACK", &[]).unwrap(); }
    // yakuniy to'liq holat bir xilmi / final full-state check
    let full = "SELECT id, a, b FROM t ORDER BY id";
    assert_eq!(sqlite_run(&c, full).unwrap(), db.execute(full, &[]).unwrap().rows, "seed {seed}: yakuniy holat farq qildi");
}

#[test]
fn differential_vs_sqlite() {
    let seeds: u64 = std::env::var("DIFF_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(40);
    let steps: usize = std::env::var("DIFF_STEPS").ok().and_then(|s| s.parse().ok()).unwrap_or(1500);
    for s in 1..=seeds { run_seed(s * 7919, steps); }
}
