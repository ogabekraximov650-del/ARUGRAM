//! UZ: ARUmedia ma'lumotlar modeli: jadval, lenta so'rovi, yangi video tekshiruvi, namunaviy ma'lumot. Sof mantiq.
//! EN: ARUmedia data model: schema, feed query, new-video validation, sample data. Pure logic.
//! RU: Model dannykh ARUmedia: skhema, zapros lenty, proverka novogo video, primernye dannye.
use crate::hrana::{arg_int, arg_text};
use serde_json::{json, Value};

pub const SCHEMA: [&str; 6] = [
    "CREATE TABLE IF NOT EXISTS am_videos (
        id TEXT PRIMARY KEY, title TEXT NOT NULL, channel TEXT NOT NULL,
        views INTEGER NOT NULL DEFAULT 0, secs INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL DEFAULT 0, hue INTEGER NOT NULL DEFAULT 0,
        kind INTEGER NOT NULL DEFAULT 0, media TEXT NOT NULL DEFAULT ''
    )",
    "CREATE INDEX IF NOT EXISTS am_videos_kind ON am_videos (kind, created_at DESC)",
    "CREATE TABLE IF NOT EXISTS am_users (
        id TEXT PRIMARY KEY, google_sub TEXT NOT NULL UNIQUE, email TEXT NOT NULL DEFAULT '',
        name TEXT NOT NULL DEFAULT '', picture TEXT NOT NULL DEFAULT '',
        created_at INTEGER NOT NULL DEFAULT 0, last_login_at INTEGER NOT NULL DEFAULT 0
    )",
    "CREATE TABLE IF NOT EXISTS am_sessions (
        token_hash TEXT PRIMARY KEY, user_id TEXT NOT NULL, created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL
    )",
    "CREATE INDEX IF NOT EXISTS am_sessions_user ON am_sessions (user_id)",
    "CREATE TABLE IF NOT EXISTS am_files (
        name TEXT PRIMARY KEY, owner TEXT NOT NULL, size INTEGER NOT NULL, chunks INTEGER NOT NULL,
        vkey TEXT NOT NULL, chunk_ids TEXT NOT NULL DEFAULT '', msg_ids TEXT NOT NULL DEFAULT '',
        state TEXT NOT NULL DEFAULT 'cup', created_at INTEGER NOT NULL DEFAULT 0
    )",
];

pub const COLS: &str = "id, title, channel, views, secs, created_at, hue, kind";

/// UZ: LIKE belgilarini (`%`, `_`, `\`) oddiy harfga aylantiradi.
fn like_escape(q: &str) -> String {
    q.chars().flat_map(|c| if matches!(c, '%' | '_' | '\\') { vec!['\\', c] } else { vec![c] }).collect()
}

/// UZ: lenta so'rovi. `kind`: 0 oddiy, 1 qisqa. `q` — qidiruv. `limit` 1..=50.
pub fn feed_sql(kind: i64, q: &str, limit: i64, offset: i64) -> (String, Vec<Value>) {
    let kind = if kind == 1 { 1 } else { 0 };
    let limit = limit.clamp(1, 50);
    let offset = offset.clamp(0, 10_000);
    let q = q.trim().to_lowercase();
    let mut sql = format!("SELECT {COLS} FROM am_videos WHERE kind = ?");
    let mut args = vec![arg_int(kind)];
    if !q.is_empty() {
        let pat = format!("%{}%", like_escape(&q));
        sql.push_str(" AND (lower(title) LIKE ? ESCAPE '\\' OR lower(channel) LIKE ? ESCAPE '\\')");
        args.push(arg_text(&pat));
        args.push(arg_text(&pat));
    }
    sql.push_str(" ORDER BY created_at DESC LIMIT ? OFFSET ?");
    args.push(arg_int(limit));
    args.push(arg_int(offset));
    (sql, args)
}

/// UZ: bazadagi qator -> ilovaga JSON (xom raqamlar: ko'rishlar, soniyalar, yaratilgan vaqt ms; matnlashtirishni ilova qiladi).
pub fn video_json(row: &[Value]) -> Value {
    let g = |i: usize| row.get(i).cloned().unwrap_or(Value::Null);
    json!({"id": g(0), "title": g(1), "channel": g(2), "views": g(3), "secs": g(4), "created_at": g(5), "hue": g(6), "kind": g(7)})
}

/// UZ: yangi video: `INSERT` va argumentlar yoki xato matni.
pub fn insert_sql(body: &Value, now_ms: i64, media: &str) -> Result<(String, Vec<Value>), String> {
    let title = body["title"].as_str().unwrap_or("").trim();
    let channel = body["channel"].as_str().unwrap_or("").trim();
    if title.is_empty() || title.chars().count() > 120 {
        return Err("sarlavha 1..120 belgi bo'lsin".into());
    }
    if channel.is_empty() || channel.chars().count() > 60 {
        return Err("kanal nomi 1..60 belgi bo'lsin".into());
    }
    let kind = body["kind"].as_i64().unwrap_or(0);
    if kind != 0 && kind != 1 {
        return Err("kind 0 yoki 1 bo'lsin".into());
    }
    let secs = body["secs"].as_i64().unwrap_or(0);
    let hue = body["hue"].as_i64().unwrap_or(0);
    if !(0..=86_400).contains(&secs) || !(0..360).contains(&hue) {
        return Err("secs 0..86400, hue 0..359 bo'lsin".into());
    }
    let id = match body["id"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) if s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') => s.to_string(),
        Some(_) => return Err("id: faqat harf, raqam, '-' va '_' (<= 40)".into()),
        None => format!("v{now_ms}"),
    };
    let sql = format!(
        "INSERT INTO am_videos (id, title, channel, views, secs, created_at, hue, kind, media) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(id) DO UPDATE SET title=excluded.title, channel=excluded.channel, secs=excluded.secs, hue=excluded.hue, kind=excluded.kind, media=excluded.media"
    );
    let args = vec![
        arg_text(&id), arg_text(title), arg_text(channel), arg_int(body["views"].as_i64().unwrap_or(0).max(0)),
        arg_int(secs), arg_int(now_ms), arg_int(hue), arg_int(kind), arg_text(media),
    ];
    Ok((sql, args))
}

const H: i64 = 3_600_000;
const D: i64 = 86_400_000;

/// UZ: namunaviy videolar (id, sarlavha, kanal, ko'rishlar, soniya, necha ms oldin, hue, kind) — dastlabki to'ldirish uchun.
pub fn seed_rows(now_ms: i64) -> Vec<Value> {
    let data: [(&str, &str, &str, i64, i64, i64, i64, i64); 14] = [
        ("v1", "Kunning eng sara jangi | 4K", "ARUstudio", 1_200_000, 754, 2 * H, 20, 0),
        ("v2", "Bir kunda butun Toshkent bo'ylab", "Safar_uz", 480_000, 487, D, 210, 0),
        ("v3", "Yangi qism sharhi: kutilmagan burilish", "KinoTahlil", 96_000, 942, 3 * D, 150, 0),
        ("v4", "Eng yaxshi 10 ta sarguzasht anime", "AnimeUz", 2_400_000, 1_105, 6 * D, 300, 0),
        ("v5", "Uyda tez va mazali osh tayyorlash", "OshxonaTV", 740_000, 612, 9 * D, 35, 0),
        ("v6", "Telefon kamerasi bilan professional suratlar", "FotoDars", 58_000, 1_320, 14 * D, 260, 0),
        ("v7", "Rust tilida birinchi ilovamiz", "KodAka", 33_000, 2_480, 40 * D, 190, 0),
        ("v8", "Tog'dagi sokin kecha | Chorvoq", "Safar_uz", 205_000, 366, 70 * D, 120, 0),
        ("s1", "Eng zo'r lahzalar", "arumedia", 2_400_000, 28, 5 * H, 10, 1),
        ("s2", "Kulgili daqiqa", "KulguTV", 880_000, 21, 8 * H, 330, 1),
        ("s3", "Bir zumda tayyor", "OshxonaTV", 1_100_000, 34, D, 45, 1),
        ("s4", "Sahna ortida", "ARUstudio", 310_000, 40, 2 * D, 230, 1),
        ("s5", "Bir kunlik sayohat", "Safar_uz", 96_000, 52, 4 * D, 170, 1),
        ("s6", "Mashhur qahramon", "AnimeUz", 54_000, 19, 6 * D, 280, 1),
    ];
    data.iter()
        .map(|(id, t, c, v, s, ago, hue, kind)| json!({"id": id, "title": t, "channel": c, "views": v, "secs": s, "created_at": now_ms - ago, "hue": hue, "kind": kind}))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lenta_sorovi_chegaralanadi() {
        let (sql, args) = feed_sql(7, "", 999, -5);
        assert!(sql.contains("kind = ?") && !sql.contains("LIKE"));
        assert_eq!(args[0]["value"], "0");
        assert_eq!(args[1]["value"], "50");
        assert_eq!(args[2]["value"], "0");
    }

    #[test]
    fn qidiruv_belgilari_qochiriladi() {
        let (sql, args) = feed_sql(1, " 50%_Off ", 10, 0);
        assert!(sql.contains("LIKE ? ESCAPE"));
        assert_eq!(args[0]["value"], "1");
        assert_eq!(args[1]["value"], "%50\\%\\_off%");
        assert_eq!(args.len(), 5);
    }

    #[test]
    fn yangi_video_tekshiriladi() {
        let ok = json!({"title": " Salom ", "channel": "Kanal", "secs": 30, "hue": 100, "kind": 1});
        let (sql, args) = insert_sql(&ok, 1234, "").unwrap_or_default();
        assert!(sql.starts_with("INSERT INTO am_videos"));
        assert_eq!(args[0]["value"], "v1234");
        assert_eq!(args[1]["value"], "Salom");
        assert!(insert_sql(&json!({"title": "", "channel": "k"}), 1, "").is_err());
        assert!(insert_sql(&json!({"title": "t", "channel": "k", "kind": 5}), 1, "").is_err());
        assert!(insert_sql(&json!({"title": "t", "channel": "k", "hue": 400}), 1, "").is_err());
        assert!(insert_sql(&json!({"title": "t", "channel": "k", "id": "a b"}), 1, "").is_err());
    }

    #[test]
    fn namunalar_butun() {
        let r = seed_rows(1_000_000_000_000);
        assert_eq!(r.len(), 14);
        let shorts = r.iter().filter(|v| v["kind"] == 1).count();
        assert_eq!(shorts, 6);
        assert!(r.iter().all(|v| v["created_at"].as_i64().unwrap_or(0) < 1_000_000_000_000));
    }

    #[test]
    fn qator_jsonga() {
        let row = vec![json!("v1"), json!("T"), json!("K"), json!(5), json!(60), json!(99), json!(10), json!(0)];
        let j = video_json(&row);
        assert_eq!(j["views"], 5);
        assert_eq!(j["kind"], 0);
    }
}
