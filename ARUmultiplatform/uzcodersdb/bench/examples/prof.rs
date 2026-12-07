use std::time::Instant;
use uzcodersdb::{Database, Value};
fn main() {
    let mut db = Database::memory();
    db.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, a INTEGER, b TEXT, c REAL)", &[]).unwrap();
    db.execute("BEGIN", &[]).unwrap();
    for i in 0..100_000i64 { db.execute("INSERT INTO t (id,a,b,c) VALUES (?,?,?,?)", &[Value::Int(i + 1), Value::Int(i % 1000), Value::Text(format!("name-{i}")), Value::Real(i as f64 * 0.5)]).unwrap(); }
    db.execute("COMMIT", &[]).unwrap();
    let t = Instant::now(); db.execute("CREATE INDEX ia ON t(a)", &[]).unwrap(); println!("create index {:?}", t.elapsed());
    for lim in [1, 10, 100] {
        let sql = format!("SELECT id, a FROM t WHERE id >= ? ORDER BY id LIMIT {lim}");
        let t = Instant::now();
        let n = 20_000;
        for k in 0..n { db.execute(&sql, &[Value::Int(1 + (k * 7919) % 99_000)]).unwrap(); }
        let s = t.elapsed().as_secs_f64();
        println!("limit {lim}: {:.2} us/query", s / n as f64 * 1e6);
    }
    for (name, sql) in [("count100", "SELECT COUNT(*) FROM t WHERE id >= ? AND id < ?+100"), ("id-only100", "SELECT id FROM t WHERE id >= ? ORDER BY id LIMIT 100")] {
        let t = Instant::now();
        let n = 20_000i64;
        for k in 0..n { let x = Value::Int(1 + (k * 7919) % 99_000); db.execute(sql, &[x.clone(), x]).unwrap(); }
        println!("{name}: {:.2} us/query", t.elapsed().as_secs_f64() / n as f64 * 1e6);
    }
    let t = Instant::now();
    for k in 0..20_000i64 { db.execute("SELECT id, b FROM t WHERE id = ?", &[Value::Int(1 + (k * 7919) % 99_000)]).unwrap(); }
    println!("point: {:.2} us/query", t.elapsed().as_secs_f64() / 20_000.0 * 1e6);
}
