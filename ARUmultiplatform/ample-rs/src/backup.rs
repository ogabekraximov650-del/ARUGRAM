//! UZ: Ample → Supabase bir tomonlama zaxira (Rust). Bazadan MAHALLIY o'qiydi (Ample trafigi sarflanmaydi), faqat o'zgargan jadvalni yuboradi.
//! EN: one-way Ample → Supabase backup. Reads the local DB (no Ample traffic) and pushes only tables whose content hash changed.
//! RU: односторонняя копия Ample → Supabase; читает локально, отправляет только изменённые таблицы.
use crate::store::Shared;
use base64::Engine;
use libsql::Value;
use serde_json::{json, Value as J};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

/// UZ: Ample'ning ichki jadvallari zaxiraga kirmaydi. EN: Ample-internal tables are never backed up.
pub fn skip_table(n: &str) -> bool {
    matches!(n, "aru_errlog" | "sqlite_sequence" | "kv_conf" | "kv_marks" | "jr_state")
        || ["sqlite_", "am_", "arch_"].iter().any(|p| n.starts_with(p))
}

fn q(id: &str) -> String { format!("\"{}\"", id.replace('"', "\"\"")) }

/// UZ: libSQL qiymati -> Hrana turli qiymat. EN: libSQL value -> typed Hrana value.
pub fn to_arg(v: &Value) -> J {
    match v {
        Value::Null => json!({"type": "null"}),
        Value::Integer(i) => json!({"type": "integer", "value": i.to_string()}),
        Value::Real(f) => json!({"type": "float", "value": f}),
        Value::Text(s) => json!({"type": "text", "value": s}),
        Value::Blob(b) => json!({"type": "blob", "base64": base64::engine::general_purpose::STANDARD.encode(b)}),
    }
}

pub fn insert_sql(table: &str, cols: &[String]) -> String {
    let c: Vec<String> = cols.iter().map(|c| q(c)).collect();
    let p: Vec<String> = (1..=cols.len()).map(|i| format!("?{}", i)).collect();
    format!("insert into {} ({}) values ({})", q(table), c.join(","), p.join(","))
}

fn hash_rows(rows: &[Vec<Value>]) -> String {
    let mut h = Sha256::new();
    for r in rows { h.update(format!("{:?}\n", r).as_bytes()); }
    hex::encode(h.finalize())
}

/// UZ: bitta so'rovda yuboriladigan statement'lar: [delete] + insertlar (har paketda `per` qator). EN: statement batches.
pub fn batches(table: &str, cols: &[String], rows: &[Vec<Value>], per: usize) -> Vec<Vec<J>> {
    let sql = insert_sql(table, cols);
    let ins = |r: &Vec<Value>| json!({"type": "execute", "stmt": {"sql": sql, "args": r.iter().map(to_arg).collect::<Vec<_>>()}});
    let del = json!({"type": "execute", "stmt": {"sql": format!("delete from {} where 1=1", q(table)), "args": []}});
    let mut out: Vec<Vec<J>> = vec![];
    if rows.is_empty() { out.push(vec![del]); return out; }
    for (i, ch) in rows.chunks(per.max(1)).enumerate() {
        let mut b = vec![];
        if i == 0 { b.push(del.clone()); }
        b.extend(ch.iter().map(|r| ins(r)));
        out.push(b);
    }
    out
}

pub struct Cfg { pub url: String, pub anon: String, pub key: String, pub secs: u64 }

impl Cfg {
    pub fn from_env() -> Option<Cfg> {
        let g = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        Some(Cfg { url: g("SB_URL")?.trim_end_matches('/').to_string(), anon: g("SB_ANON")?, key: g("SB_KEY")?, secs: g("BACKUP_SECS").and_then(|s| s.parse().ok()).unwrap_or(900).max(60) })
    }
}

async fn push(http: &reqwest::Client, c: &Cfg, mut stmts: Vec<J>) -> anyhow::Result<()> {
    stmts.push(json!({"type": "close"}));
    let r = http.post(format!("{}/rest/v1/rpc/aru_pipeline", c.url)).header("apikey", &c.anon).header("Authorization", format!("Bearer {}", c.anon))
        .json(&json!({"k": c.key, "req": {"requests": stmts}})).send().await?;
    let st = r.status();
    let t = r.text().await?;
    if !st.is_success() { anyhow::bail!("http {}: {}", st, t.chars().take(200).collect::<String>()); }
    let j: J = serde_json::from_str(&t).unwrap_or(J::Null);
    if let Some(a) = j["results"].as_array() {
        for x in a { if x["type"] == "error" { anyhow::bail!("{}", x["error"]["message"].as_str().unwrap_or("xato")); } }
    }
    Ok(())
}

/// UZ: bir davr. Qaytadi: yuborilgan jadvallar soni. EN: one cycle; returns number of pushed tables.
pub async fn cycle(st: &Shared, http: &reqwest::Client, c: &Cfg, hashes: &mut HashMap<String, String>, last_seq: &mut u64) -> anyhow::Result<usize> {
    let seq = st.lock().await.seq;
    if seq == *last_seq && !hashes.is_empty() { return Ok(0); }
    let (_, names) = st.lock().await.query_raw("select name from sqlite_master where type='table' order by name", vec![]).await?;
    let mut pushed = 0;
    let mut errs: Vec<String> = vec![];
    for n in names.iter().filter_map(|r| if let Some(Value::Text(s)) = r.first() { Some(s.clone()) } else { None }).filter(|n| !skip_table(n)) {
        let (cols, rows) = { let s = st.lock().await; s.query_raw(&format!("select * from {}", q(&n)), vec![]).await? };
        let h = hash_rows(&rows);
        if hashes.get(&n) == Some(&h) { continue; }
        let mut ok = true;
        for b in batches(&n, &cols, &rows, 200) {
            if let Err(e) = push(http, c, b).await { errs.push(format!("{}: {}", n, e)); ok = false; break; }
        }
        if ok { hashes.insert(n, h); pushed += 1; }
    }
    if !errs.is_empty() { anyhow::bail!("{} jadval xato: {}", errs.len(), errs.iter().take(3).cloned().collect::<Vec<_>>().join(" | ")); }
    *last_seq = seq;
    Ok(pushed)
}

pub fn spawn(st: Shared) {
    let Some(c) = Cfg::from_env() else { eprintln!("zaxira (Supabase): o'chirilgan (SB_URL/SB_ANON/SB_KEY yo'q)"); return; };
    tokio::spawn(async move {
        let http = reqwest::Client::new();
        let (mut hashes, mut last) = (HashMap::new(), 0u64);
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        loop {
            match cycle(&st, &http, &c, &mut hashes, &mut last).await {
                Ok(0) => {}
                Ok(n) => eprintln!("zaxira (Supabase): {} jadval yuborildi", n),
                Err(e) => eprintln!("zaxira xato: {}", e),
            }
            tokio::time::sleep(std::time::Duration::from_secs(c.secs)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_internal() {
        for n in ["kv_conf", "kv_marks", "jr_state", "arch_rows", "am_x", "sqlite_sequence", "aru_errlog"] { assert!(skip_table(n), "{}", n); }
        for n in ["chat_messages", "users", "stats_daily"] { assert!(!skip_table(n), "{}", n); }
    }

    #[test]
    fn typed_args() {
        assert_eq!(to_arg(&Value::Integer(7)), json!({"type": "integer", "value": "7"}));
        assert_eq!(to_arg(&Value::Null), json!({"type": "null"}));
        assert_eq!(to_arg(&Value::Blob(vec![1, 2])), json!({"type": "blob", "base64": "AQI="}));
    }

    #[test]
    fn insert_quotes() {
        assert_eq!(insert_sql("t", &["a".into(), "b\"c".into()]), "insert into \"t\" (\"a\",\"b\"\"c\") values (?1,?2)");
    }

    #[test]
    fn batching() {
        let cols = vec!["a".to_string()];
        let rows: Vec<Vec<Value>> = (0..5).map(|i| vec![Value::Integer(i)]).collect();
        let b = batches("t", &cols, &rows, 2);
        assert_eq!(b.len(), 3);
        assert_eq!(b[0].len(), 3);
        assert_eq!(b[2].len(), 1);
        assert_eq!(batches("t", &cols, &[], 2)[0].len(), 1);
        assert!(batches("t", &cols, &rows, 2)[0][0]["stmt"]["sql"].as_str().unwrap().ends_with("where 1=1"));
    }

    #[test]
    fn hash_changes() {
        let a = vec![vec![Value::Integer(1)]];
        let b = vec![vec![Value::Integer(2)]];
        assert_eq!(hash_rows(&a), hash_rows(&a));
        assert_ne!(hash_rows(&a), hash_rows(&b));
    }
}
