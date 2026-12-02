//! UZ: ARUmedia API (Cloudflare Worker, Rust -> WASM). Baza — Ample'dagi libSQL xizmati (Hrana pipeline); fayl baytlari worker'dan o'tmaydi.
//! EN: ARUmedia API (Cloudflare Worker). Database = libSQL service on Ample; file bytes never pass through the worker.
//! RU: API ARUmedia (Cloudflare Worker). Baza — libSQL-servis na Ample.
//!
//! GET  /                          — holat
//! GET  /api/feed?kind=0|1&q=&limit=&offset=   (Bearer) — video lentasi (fayl hajmi, kalit, muqova bormi)
//! GET  /api/my (Bearer) — foydalanuvchining o'z videolari
//! GET  /api/thumb?name=, /api/chunk?name=&i= (Bearer) — muqova / shifrlangan bo'lak (Telegram'dan oqim bilan)
//! POST /api/view {id} (Bearer) — ko'rishlar soni
//! POST /api/auth/google {id_token} — Google bilan kirish -> {token, user}
//! GET  /api/me  (Bearer token)    — joriy foydalanuvchi
//! POST /api/logout (Bearer token) — sessiyani yopish
//! POST /api/up/init, PUT /api/up/chunk, POST /api/up/complete (Bearer) — video yuklash (18 MiB bo'laklar -> Telegram Storage kanali)
//! POST /api/video (X-Admin-Key) — video qo'shish
pub mod auth;
pub mod hrana;
pub mod model;
pub mod upload;

use hrana::rows;
use serde_json::{json, Value};
use worker::wasm_bindgen::{JsCast, JsValue};
use worker::js_sys;
use worker::*;

fn cors(mut r: Response) -> Result<Response> {
    let h = r.headers_mut();
    h.set("Access-Control-Allow-Origin", "*")?;
    h.set("Access-Control-Allow-Headers", "Authorization, X-Admin-Key, Content-Type")?;
    h.set("Access-Control-Allow-Methods", "GET, POST, PUT, OPTIONS")?;
    Ok(r)
}

fn reply(v: &Value, status: u16) -> Result<Response> {
    cors(Response::from_json(v)?.with_status(status))
}

fn fail(msg: &str, status: u16) -> Result<Response> {
    reply(&json!({"error": msg}), status)
}

fn now_ms() -> i64 {
    Date::now().as_millis() as i64
}

type Stmts = Vec<(String, Vec<Value>)>;

/// UZ: Ample bazasiga bitta tranzaksiya (pipeline). Natija — Hrana javobi; xato matn bilan.
async fn db(env: &Env, stmts: &Stmts) -> std::result::Result<Value, String> {
    let base = env.var("AMPLE_URL").map_err(|_| "AMPLE_URL yo'q".to_string())?.to_string();
    let key = env.secret("STORE_KEY").map_err(|_| "STORE_KEY yo'q".to_string())?.to_string();
    let headers = Headers::new();
    headers.set("Authorization", &format!("Bearer {key}")).map_err(|e| e.to_string())?;
    headers.set("Content-Type", "application/json").map_err(|e| e.to_string())?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_headers(headers).with_body(Some(JsValue::from_str(&hrana::pipeline_body(stmts).to_string())));
    let req = Request::new_with_init(&format!("{}/v2/pipeline", base.trim_end_matches('/')), &init).map_err(|e| e.to_string())?;
    let mut resp = Fetch::Request(req).send().await.map_err(|_| "baza bilan bog'lanib bo'lmadi".to_string())?;
    if resp.status_code() != 200 {
        return Err(format!("baza javobi {}", resp.status_code()));
    }
    resp.json::<Value>().await.map_err(|_| "baza javobi tushunarsiz".to_string())
}

fn schema_stmts() -> Stmts {
    model::SCHEMA.iter().map(|s| (s.to_string(), vec![])).collect()
}

fn missing_table(e: &str) -> bool {
    e.contains("no such table")
}

/// UZ: `db`, lekin jadvallar hali yo'q bo'lsa (birinchi ishga tushish) ularni yaratib bir marta qayta uriniladi. Natijadan sxema javoblari olib tashlanadi.
async fn dbs(env: &Env, stmts: &Stmts) -> std::result::Result<Value, String> {
    let resp = db(env, stmts).await?;
    let missing = (0..stmts.len()).any(|i| rows(&resp, i).err().is_some_and(|e| missing_table(&e)));
    if !missing {
        return Ok(resp);
    }
    let mut all = schema_stmts();
    all.extend(stmts.iter().cloned());
    let mut r = db(env, &all).await?;
    if let Some(a) = r["results"].as_array_mut() {
        a.drain(0..model::SCHEMA.len());
    }
    Ok(r)
}

/// UZ: kriptografik tasodifiy bayt -> hex (`crypto.getRandomValues`).
fn random_hex(n: usize) -> std::result::Result<String, String> {
    let arr = js_sys::Uint8Array::new_with_length(n as u32);
    let global = js_sys::global();
    let crypto = js_sys::Reflect::get(&global, &JsValue::from_str("crypto")).map_err(|_| "crypto yo'q".to_string())?;
    let f = js_sys::Reflect::get(&crypto, &JsValue::from_str("getRandomValues")).map_err(|_| "getRandomValues yo'q".to_string())?;
    let f: js_sys::Function = f.dyn_into().map_err(|_| "getRandomValues funksiya emas".to_string())?;
    f.call1(&crypto, &arr).map_err(|_| "tasodifiy son olinmadi".to_string())?;
    Ok(arr.to_vec().iter().map(|b| format!("{b:02x}")).collect())
}

fn is_admin(req: &Request, env: &Env) -> bool {
    let want = env.secret("ADMIN_KEY").map(|s| s.to_string()).unwrap_or_default();
    let got = req.headers().get("X-Admin-Key").ok().flatten().unwrap_or_default();
    !want.is_empty() && want.len() == got.len() && want.bytes().zip(got.bytes()).fold(0u8, |a, (x, y)| a | (x ^ y)) == 0
}

fn token_of(req: &Request) -> Option<String> {
    let h = req.headers().get("Authorization").ok().flatten()?;
    auth::bearer(&h).map(str::to_string)
}

/// UZ: Bearer token bo'yicha joriy foydalanuvchi: `(id, ism)`.
async fn session_user(req: &Request, env: &Env) -> std::result::Result<Option<(String, String)>, String> {
    let Some(token) = token_of(req) else { return Ok(None) };
    let stmts: Stmts = vec![(
        "SELECT u.id, u.name FROM am_sessions s JOIN am_users u ON u.id = s.user_id WHERE s.token_hash = ? AND s.expires_at > ?".into(),
        vec![hrana::arg_text(&auth::sha256_hex(&token)), hrana::arg_int(now_ms())],
    )];
    match db(env, &stmts).await.and_then(|r| rows(&r, 0)) {
        Ok(r) => Ok(r.first().map(|x| (x[0].as_str().unwrap_or("").to_string(), x[1].as_str().unwrap_or("").to_string()))),
        Err(e) if missing_table(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

macro_rules! user_or_401 {
    ($req:expr, $env:expr) => {
        match session_user(&$req, &$env).await {
            Ok(Some(u)) => u,
            Ok(None) => return fail("kirish kerak", 401),
            Err(e) => return fail(&e, 502),
        }
    };
}

async fn feed(req: &Request, env: &Env, url: &Url) -> Result<Response> {
    let _user = user_or_401!(req, env);
    let q = |k: &str| url.query_pairs().find(|(a, _)| a == k).map(|(_, v)| v.to_string()).unwrap_or_default();
    let (sql, args) = model::feed_sql(q("kind").parse().unwrap_or(0), &q("q"), q("limit").parse().unwrap_or(24), q("offset").parse().unwrap_or(0));
    match db(env, &vec![(sql, args)]).await {
        Ok(resp) => match rows(&resp, 0) {
            Ok(r) => reply(&json!({"items": r.iter().map(|x| model::video_json(x)).collect::<Vec<_>>()}), 200),
            Err(e) if missing_table(&e) => reply(&json!({"items": []}), 200),
            Err(e) => fail(&e, 502),
        },
        Err(e) => fail(&e, 502),
    }
}

async fn my_videos(req: &Request, env: &Env) -> Result<Response> {
    let (uid, _) = user_or_401!(req, env);
    let (sql, args) = model::my_sql(&uid);
    match db(env, &vec![(sql, args)]).await.and_then(|r| rows(&r, 0)) {
        Ok(r) => reply(&json!({"items": r.iter().map(|x| model::video_json(x)).collect::<Vec<_>>()}), 200),
        Err(e) if missing_table(&e) => reply(&json!({"items": []}), 200),
        Err(e) => fail(&e, 502),
    }
}

async fn write_videos(env: &Env, items: Vec<(String, Vec<Value>)>) -> Result<Response> {
    let mut stmts = schema_stmts();
    let n = items.len();
    stmts.extend(items);
    match db(env, &stmts).await {
        Ok(resp) => match rows(&resp, stmts.len() - 1) {
            Ok(_) => reply(&json!({"ok": true, "count": n}), 200),
            Err(e) => fail(&e, 502),
        },
        Err(e) => fail(&e, 502),
    }
}

async fn add_video(mut req: Request, env: &Env) -> Result<Response> {
    if !is_admin(&req, env) {
        return fail("ruxsat yo'q", 401);
    }
    let body: Value = req.json().await.unwrap_or(json!({}));
    match model::insert_sql(&body, now_ms(), "") {
        Ok(st) => write_videos(env, vec![st]).await,
        Err(e) => fail(&e, 400),
    }
}

/// UZ: Google ID tokenini Google'ning `tokeninfo` xizmati bilan tekshiradi (imzoni Google o'zi tekshiradi).
async fn google_user(id_token: &str) -> std::result::Result<auth::GoogleUser, String> {
    let t = id_token.trim();
    if !auth::token_shape_ok(t) {
        return Err("Google tokeni noto'g'ri".into());
    }
    let req = Request::new(&format!("https://oauth2.googleapis.com/tokeninfo?id_token={t}"), Method::Get).map_err(|e| e.to_string())?;
    let mut resp = Fetch::Request(req).send().await.map_err(|_| "Google bilan bog'lanib bo'lmadi".to_string())?;
    if resp.status_code() != 200 {
        return Err("Google tokeni yaroqsiz yoki muddati tugagan".into());
    }
    let c: Value = resp.json().await.map_err(|_| "Google javobi tushunarsiz".to_string())?;
    auth::claims_ok(&c, now_ms() / 1000)
}

async fn login_google(mut req: Request, env: &Env) -> Result<Response> {
    let body: Value = req.json().await.unwrap_or(json!({}));
    let g = match google_user(body["id_token"].as_str().unwrap_or("")).await {
        Ok(g) => g,
        Err(e) => return fail(&e, 401),
    };
    let token = match random_hex(32) {
        Ok(t) => t,
        Err(e) => return fail(&e, 500),
    };
    let (now, uid) = (now_ms(), auth::user_id(&g.sub));
    let stmts: Stmts = vec![
        (
            "INSERT INTO am_users (id, google_sub, email, name, picture, created_at, last_login_at) VALUES (?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(google_sub) DO UPDATE SET email=excluded.email, name=excluded.name, picture=excluded.picture, last_login_at=excluded.last_login_at"
                .into(),
            vec![hrana::arg_text(&uid), hrana::arg_text(&g.sub), hrana::arg_text(&g.email), hrana::arg_text(&g.name), hrana::arg_text(&g.picture), hrana::arg_int(now), hrana::arg_int(now)],
        ),
        ("SELECT id, email, name, picture FROM am_users WHERE google_sub = ?".into(), vec![hrana::arg_text(&g.sub)]),
        (
            "INSERT INTO am_sessions (token_hash, user_id, created_at, expires_at) VALUES (?, ?, ?, ?)".into(),
            vec![hrana::arg_text(&auth::sha256_hex(&token)), hrana::arg_text(&uid), hrana::arg_int(now), hrana::arg_int(now + auth::SESSION_TTL_MS)],
        ),
    ];
    let resp = dbs(env, &stmts).await;
    let resp = match resp {
        Ok(r) => r,
        Err(e) => return fail(&e, 502),
    };
    let user = match rows(&resp, 1) {
        Ok(r) => r.first().map(|x| auth::user_json(x[0].as_str().unwrap_or(""), x[1].as_str().unwrap_or(""), x[2].as_str().unwrap_or(""), x[3].as_str().unwrap_or(""))),
        Err(e) => return fail(&e, 502),
    };
    if let Err(e) = rows(&resp, 2) {
        return fail(&e, 502);
    }
    reply(&json!({"token": token, "user": user.unwrap_or(Value::Null)}), 200)
}

async fn me(req: Request, env: &Env) -> Result<Response> {
    let Some(token) = token_of(&req) else { return fail("kirish kerak", 401) };
    let stmts: Stmts = vec![(
        "SELECT u.id, u.email, u.name, u.picture FROM am_sessions s JOIN am_users u ON u.id = s.user_id WHERE s.token_hash = ? AND s.expires_at > ?".into(),
        vec![hrana::arg_text(&auth::sha256_hex(&token)), hrana::arg_int(now_ms())],
    )];
    match db(env, &stmts).await.and_then(|r| rows(&r, 0)) {
        Ok(r) => match r.first() {
            Some(x) => reply(&json!({"user": auth::user_json(x[0].as_str().unwrap_or(""), x[1].as_str().unwrap_or(""), x[2].as_str().unwrap_or(""), x[3].as_str().unwrap_or(""))}), 200),
            None => fail("sessiya tugagan", 401),
        },
        Err(e) if missing_table(&e) => fail("sessiya tugagan", 401),
        Err(e) => fail(&e, 502),
    }
}

async fn logout(req: Request, env: &Env) -> Result<Response> {
    let Some(token) = token_of(&req) else { return fail("kirish kerak", 401) };
    let stmts: Stmts = vec![("DELETE FROM am_sessions WHERE token_hash = ?".into(), vec![hrana::arg_text(&auth::sha256_hex(&token))])];
    match db(env, &stmts).await.and_then(|r| rows(&r, 0)) {
        Ok(_) => reply(&json!({"ok": true}), 200),
        Err(e) if missing_table(&e) => reply(&json!({"ok": true}), 200),
        Err(e) => fail(&e, 502),
    }
}

fn storage_channel(env: &Env) -> i64 {
    env.var("STORAGE_CHANNEL_ID").ok().and_then(|v| v.to_string().trim().parse().ok()).unwrap_or(0)
}

/// UZ: Telegram'ga hujjat yuboradi (multipart): `(file_id, message_id)`. Bot tokeni — Cloudflare secret `TELEGRAM_BOT_TOKEN`.
async fn tg_send_document(env: &Env, name: &str, data: &[u8]) -> std::result::Result<(String, i64), String> {
    let token = env.secret("TELEGRAM_BOT_TOKEN").map(|s| s.to_string()).unwrap_or_default();
    let channel = storage_channel(env);
    if token.is_empty() || channel == 0 {
        return Err("bot tokeni yoki Storage kanali sozlanmagan".into());
    }
    let boundary = format!("----am{}", now_ms());
    let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '.' { c } else { '_' }).collect();
    let mut last = String::new();
    for attempt in 0..2 {
        let mut body: Vec<u8> = Vec::with_capacity(data.len() + 512);
        for (k, v) in [("chat_id", channel.to_string()), ("disable_notification", "true".to_string())] {
            body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes());
        }
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"document\"; filename=\"{safe}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes());
        body.extend_from_slice(data);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let h = Headers::new();
        h.set("Content-Type", &format!("multipart/form-data; boundary={boundary}")).map_err(|e| e.to_string())?;
        let arr = js_sys::Uint8Array::from(&body[..]);
        drop(body);
        let treq = Request::new_with_init(
            &format!("https://api.telegram.org/bot{token}/sendDocument"),
            RequestInit::new().with_method(Method::Post).with_headers(h).with_body(Some(arr.into())),
        )
        .map_err(|e| e.to_string())?;
        let mut r = Fetch::Request(treq).send().await.map_err(|_| "Telegram bilan bog'lanib bo'lmadi".to_string())?;
        let d: Value = r.json().await.map_err(|_| "Telegram javobi tushunarsiz".to_string())?;
        if d["ok"] == json!(true) {
            let doc = &d["result"]["document"];
            let fid = doc["file_id"].as_str().unwrap_or("").to_string();
            if doc["file_size"].as_u64().unwrap_or(data.len() as u64) != data.len() as u64 || fid.is_empty() {
                return Err("Telegram javobi mos emas".into());
            }
            return Ok((fid, d["result"]["message_id"].as_i64().unwrap_or(0)));
        }
        last = d["description"].as_str().unwrap_or("noma'lum").to_string();
        let wait = d["parameters"]["retry_after"].as_u64().unwrap_or(0);
        if attempt == 0 && wait > 0 && wait <= 5 {
            Delay::from(core::time::Duration::from_secs(wait + 1)).await;
            continue;
        }
        break;
    }
    Err(format!("Telegram: {last}"))
}

async fn tg_delete(env: &Env, mid: i64) {
    let token = env.secret("TELEGRAM_BOT_TOKEN").map(|s| s.to_string()).unwrap_or_default();
    if token.is_empty() {
        return;
    }
    let h = Headers::new();
    let _ = h.set("Content-Type", "application/json");
    let body = json!({"chat_id": storage_channel(env), "message_id": mid}).to_string();
    if let Ok(req) = Request::new_with_init(
        &format!("https://api.telegram.org/bot{token}/deleteMessage"),
        RequestInit::new().with_method(Method::Post).with_headers(h).with_body(Some(JsValue::from_str(&body))),
    ) {
        let _ = Fetch::Request(req).send().await;
    }
}

fn qp(url: &Url, k: &str) -> String {
    url.query_pairs().find(|(a, _)| a == k).map(|(_, v)| v.to_string()).unwrap_or_default()
}

/// `POST /api/up/init {size, key, name?}` -> `{name, chunk, done}`. `name` berilsa va shu yuklash davom etayotgan bo'lsa — uzilgan joydan davom.
async fn up_init(mut req: Request, env: &Env) -> Result<Response> {
    let (uid, _) = user_or_401!(req, env);
    let body: Value = req.json().await.unwrap_or(json!({}));
    let size = body["size"].as_i64().unwrap_or(0);
    let key = body["key"].as_str().unwrap_or("").to_ascii_lowercase();
    if size <= 0 || size > upload::MAX_SIZE || !upload::valid_key(&key) {
        return fail("so'rov noto'g'ri (hajm 1 B..2 GiB, kalit 32 hex)", 400);
    }
    if let Some(name) = body["name"].as_str().filter(|n| upload::name_ok(n, &uid)) {
        let st: Stmts = vec![("SELECT size, vkey, chunk_ids, state FROM am_files WHERE name = ? AND owner = ?".into(), vec![hrana::arg_text(name), hrana::arg_text(&uid)])];
        if let Ok(r) = dbs(env, &st).await.and_then(|r| rows(&r, 0)) {
            if let Some(x) = r.first() {
                if x[0].as_i64() == Some(size) && x[1].as_str() == Some(key.as_str()) && x[3].as_str() == Some("cup") {
                    let done = upload::ids(x[2].as_str().unwrap_or("")).len();
                    return reply(&json!({"name": name, "chunk": upload::CHUNK, "done": done}), 200);
                }
            }
        }
    }
    let name = match random_hex(8) {
        Ok(r) => upload::new_name(&uid, &r),
        Err(e) => return fail(&e, 500),
    };
    let st: Stmts = vec![(
        "INSERT INTO am_files (name, owner, size, chunks, vkey, state, created_at) VALUES (?, ?, ?, ?, ?, 'cup', ?)".into(),
        vec![hrana::arg_text(&name), hrana::arg_text(&uid), hrana::arg_int(size), hrana::arg_int(upload::chunks_of(size)), hrana::arg_text(&key), hrana::arg_int(now_ms())],
    )];
    match dbs(env, &st).await.and_then(|r| rows(&r, 0)) {
        Ok(_) => reply(&json!({"name": name, "chunk": upload::CHUNK, "done": 0}), 200),
        Err(e) => fail(&e, 502),
    }
}

/// `PUT /api/up/chunk?name=&i=` (tana = shifrlangan bo'lak): Telegram Storage kanaliga hujjat bo'lib saqlanadi. Bo'laklar KETMA-KET (`i` = yuklanganlar soni).
async fn up_chunk(mut req: Request, env: &Env, url: &Url) -> Result<Response> {
    let (uid, _) = user_or_401!(req, env);
    let name = qp(url, "name");
    let i: i64 = qp(url, "i").parse().unwrap_or(-1);
    if !upload::name_ok(&name, &uid) || i < 0 {
        return fail("so'rov noto'g'ri", 400);
    }
    let st: Stmts = vec![("SELECT size, chunks, chunk_ids, msg_ids FROM am_files WHERE name = ? AND owner = ? AND state = 'cup'".into(), vec![hrana::arg_text(&name), hrana::arg_text(&uid)])];
    let row = match dbs(env, &st).await.and_then(|r| rows(&r, 0)) {
        Ok(r) => match r.into_iter().next() {
            Some(x) => x,
            None => return fail("yuklash topilmadi yoki yopilgan", 409),
        },
        Err(e) => return fail(&e, 502),
    };
    let (size, total) = (row[0].as_i64().unwrap_or(0), row[1].as_i64().unwrap_or(0));
    let (fids, mids) = (row[2].as_str().unwrap_or("").to_string(), row[3].as_str().unwrap_or("").to_string());
    let have = upload::ids(&fids).len() as i64;
    if i >= total {
        return fail("bo'lak raqami noto'g'ri", 400);
    }
    if i < have {
        return reply(&json!({"ok": true, "done": have, "existing": true}), 200);
    }
    if i > have {
        return reply(&json!({"error": "tartib", "done": have}), 409);
    }
    let want = upload::chunk_len(size, i);
    let bytes = req.bytes().await?;
    if bytes.len() as i64 != want {
        return fail(&format!("bo'lak hajmi mos emas ({} != {want})", bytes.len()), 422);
    }
    let (fid, mid) = match tg_send_document(env, &upload::doc_name(&name, i), &bytes).await {
        Ok(v) => v,
        Err(e) => return fail(&e, 502),
    };
    let (nf, nm) = if have == 0 { (fid, mid.to_string()) } else { (format!("{fids},{fid}"), format!("{mids},{mid}")) };
    // UZ: bir xil bo'lak ikki marta yuborilsa yozuv buzilmasin: faqat holat o'zgarmagan bo'lsa yoziladi.
    let upd: Stmts = vec![(
        "UPDATE am_files SET chunk_ids = ?, msg_ids = ? WHERE name = ? AND state = 'cup' AND chunk_ids = ? RETURNING name".into(),
        vec![hrana::arg_text(&nf), hrana::arg_text(&nm), hrana::arg_text(&name), hrana::arg_text(&fids)],
    )];
    match db(env, &upd).await.and_then(|r| rows(&r, 0)) {
        Ok(r) if !r.is_empty() => reply(&json!({"ok": true, "done": have + 1}), 200),
        Ok(_) => {
            tg_delete(env, mid).await;
            reply(&json!({"error": "tartib"}), 409)
        }
        Err(e) => fail(&e, 502),
    }
}

/// `POST /api/up/complete {name, title, kind, secs}`: hamma bo'lak yuklangan bo'lsa fayl `ready` bo'ladi va video lentaga qo'shiladi.
async fn up_complete(mut req: Request, env: &Env) -> Result<Response> {
    let (uid, uname) = user_or_401!(req, env);
    let body: Value = req.json().await.unwrap_or(json!({}));
    let name = body["name"].as_str().unwrap_or("").to_string();
    if !upload::name_ok(&name, &uid) {
        return fail("nom noto'g'ri", 400);
    }
    let channel = if uname.is_empty() { "ARUmedia".to_string() } else { uname };
    let meta = json!({"id": name, "title": body["title"], "channel": channel, "secs": body["secs"], "kind": body["kind"], "hue": upload::hue_of(&name)});
    let (ins_sql, ins_args) = match model::insert_sql(&meta, now_ms(), &name) {
        Ok(v) => v,
        Err(e) => return fail(&e, 400),
    };
    let sel: Stmts = vec![("SELECT chunks, chunk_ids FROM am_files WHERE name = ? AND owner = ? AND state = 'cup'".into(), vec![hrana::arg_text(&name), hrana::arg_text(&uid)])];
    let row = match dbs(env, &sel).await.and_then(|r| rows(&r, 0)) {
        Ok(r) => match r.into_iter().next() {
            Some(x) => x,
            None => return fail("yuklash topilmadi yoki yopilgan", 409),
        },
        Err(e) => return fail(&e, 502),
    };
    let (total, have) = (row[0].as_i64().unwrap_or(0), upload::ids(row[1].as_str().unwrap_or("")).len() as i64);
    if have != total {
        return fail(&format!("bo'laklar to'liq emas ({have}/{total})"), 422);
    }
    let fin: Stmts = vec![
        ("UPDATE am_files SET state = 'ready' WHERE name = ? AND owner = ? AND state = 'cup'".into(), vec![hrana::arg_text(&name), hrana::arg_text(&uid)]),
        (ins_sql, ins_args),
    ];
    match db(env, &fin).await.and_then(|r| rows(&r, 1)) {
        Ok(_) => reply(&json!({"ok": true, "video": {"id": name, "title": body["title"], "channel": channel, "kind": body["kind"]}}), 200),
        Err(e) => fail(&e, 502),
    }
}

/// UZ: Telegram faylini oqim bilan qaytaradi (baytlar worker xotirasiga to'liq yuklanmaydi). Bot tokeni — secret.
async fn tg_file(env: &Env, file_id: &str, expect: Option<i64>) -> Result<Response> {
    let token = env.secret("TELEGRAM_BOT_TOKEN").map(|s| s.to_string()).unwrap_or_default();
    if token.is_empty() {
        return fail("bot tokeni sozlanmagan", 500);
    }
    let h = Headers::new();
    h.set("Content-Type", "application/json")?;
    let body = json!({"file_id": file_id}).to_string();
    let greq = Request::new_with_init(
        &format!("https://api.telegram.org/bot{token}/getFile"),
        RequestInit::new().with_method(Method::Post).with_headers(h).with_body(Some(JsValue::from_str(&body))),
    )?;
    let mut g = Fetch::Request(greq).send().await?;
    let d: Value = g.json().await?;
    let path = d["result"]["file_path"].as_str().unwrap_or("").to_string();
    if path.is_empty() {
        return fail("Telegram fayl yo'lini bermadi", 502);
    }
    let fr = Fetch::Request(Request::new(&format!("https://api.telegram.org/file/bot{token}/{path}"), Method::Get)?).send().await?;
    if fr.status_code() != 200 {
        return fail(&format!("Telegram yuklash {}", fr.status_code()), 502);
    }
    let len = fr.headers().get("Content-Length").ok().flatten().and_then(|v| v.parse::<i64>().ok());
    if let (Some(e), Some(l)) = (expect, len) {
        if e != l {
            return fail("bo'lak hajmi mos emas", 502);
        }
    }
    let ResponseBody::Stream(rs) = fr.body() else { return fail("Telegram oqimi yo'q", 502) };
    let mut resp = Response::from_body(ResponseBody::Stream(rs.clone()))?;
    let hd = resp.headers_mut();
    hd.set("Content-Type", "application/octet-stream")?;
    hd.set("Cache-Control", "private, max-age=31536000, immutable")?;
    if let Some(l) = len {
        hd.set("Content-Length", &l.to_string())?;
    }
    cors(resp)
}

/// `PUT /api/up/cover?name=` (tana = shifrlangan JPEG, <= 256 KB): muqova Telegram Storage kanaliga saqlanadi (`complete` dan OLDIN).
async fn up_cover(mut req: Request, env: &Env, url: &Url) -> Result<Response> {
    let (uid, _) = user_or_401!(req, env);
    let name = qp(url, "name");
    if !upload::name_ok(&name, &uid) {
        return fail("so'rov noto'g'ri", 400);
    }
    let bytes = req.bytes().await?;
    if bytes.is_empty() || bytes.len() > upload::COVER_MAX {
        return fail("muqova hajmi 1 B..256 KB bo'lsin", 422);
    }
    let chk: Stmts = vec![("SELECT 1 FROM am_files WHERE name = ? AND owner = ? AND state = 'cup'".into(), vec![hrana::arg_text(&name), hrana::arg_text(&uid)])];
    match dbs(env, &chk).await.and_then(|r| rows(&r, 0)) {
        Ok(r) if !r.is_empty() => {}
        Ok(_) => return fail("yuklash topilmadi yoki yopilgan", 409),
        Err(e) => return fail(&e, 502),
    }
    let (fid, mid) = match tg_send_document(env, &upload::cover_doc_name(&name), &bytes).await {
        Ok(v) => v,
        Err(e) => return fail(&e, 502),
    };
    let upd: Stmts = vec![(
        "UPDATE am_files SET cover_id = ?, cover_msg = ? WHERE name = ? AND owner = ? AND state = 'cup' RETURNING name".into(),
        vec![hrana::arg_text(&fid), hrana::arg_text(&mid.to_string()), hrana::arg_text(&name), hrana::arg_text(&uid)],
    )];
    match db(env, &upd).await.and_then(|r| rows(&r, 0)) {
        Ok(r) if !r.is_empty() => reply(&json!({"ok": true}), 200),
        Ok(_) => {
            tg_delete(env, mid).await;
            fail("yuklash yopilgan", 409)
        }
        Err(e) => fail(&e, 502),
    }
}

/// `GET /api/thumb?name=` va `GET /api/chunk?name=&i=` (Bearer): tayyor video muqovasi / shifrlangan bo'lagi. Kalit ilovada (lentada), worker shifrni ochmaydi.
async fn media_get(req: &Request, env: &Env, url: &Url, chunk: bool) -> Result<Response> {
    let _user = user_or_401!(req, env);
    let name = qp(url, "name");
    if name.is_empty() || name.len() > 40 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return fail("so'rov noto'g'ri", 400);
    }
    let st: Stmts = vec![("SELECT size, chunks, chunk_ids, cover_id FROM am_files WHERE name = ? AND state = 'ready'".into(), vec![hrana::arg_text(&name)])];
    let row = match db(env, &st).await.and_then(|r| rows(&r, 0)) {
        Ok(r) => match r.into_iter().next() {
            Some(x) => x,
            None => return fail("topilmadi", 404),
        },
        Err(e) if missing_table(&e) => return fail("topilmadi", 404),
        Err(e) => return fail(&e, 502),
    };
    if !chunk {
        let cid = row[3].as_str().unwrap_or("");
        return if cid.is_empty() { fail("muqova yo'q", 404) } else { tg_file(env, cid, None).await };
    }
    let i: i64 = qp(url, "i").parse().unwrap_or(-1);
    let (size, total) = (row[0].as_i64().unwrap_or(0), row[1].as_i64().unwrap_or(0));
    let ids = upload::ids(row[2].as_str().unwrap_or(""));
    if i < 0 || i >= total || ids.len() as i64 != total {
        return fail("bo'lak raqami noto'g'ri", 400);
    }
    tg_file(env, ids[i as usize], Some(upload::chunk_len(size, i))).await
}

/// `POST /api/view {id}`: ko'rishlar soni +1 (pleyer boshlanganda).
async fn view(mut req: Request, env: &Env) -> Result<Response> {
    let _user = user_or_401!(req, env);
    let body: Value = req.json().await.unwrap_or(json!({}));
    let id = body["id"].as_str().unwrap_or("");
    if id.is_empty() || id.len() > 40 {
        return fail("so'rov noto'g'ri", 400);
    }
    let st: Stmts = vec![("UPDATE am_videos SET views = views + 1 WHERE id = ?".into(), vec![hrana::arg_text(id)])];
    match db(env, &st).await.and_then(|r| rows(&r, 0)) {
        Ok(_) => reply(&json!({"ok": true}), 200),
        Err(e) if missing_table(&e) => reply(&json!({"ok": true}), 200),
        Err(e) => fail(&e, 502),
    }
}

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    if req.method() == Method::Options {
        return cors(Response::empty()?.with_status(204));
    }
    let url = req.url()?;
    match (req.method(), url.path()) {
        (Method::Get, "/") => reply(&json!({"ok": true, "service": "arumedia-api"}), 200),
        (Method::Get, "/api/feed") => feed(&req, &env, &url).await,
        (Method::Get, "/api/my") => my_videos(&req, &env).await,
        (Method::Post, "/api/auth/google") => login_google(req, &env).await,
        (Method::Get, "/api/me") => me(req, &env).await,
        (Method::Post, "/api/logout") => logout(req, &env).await,
        (Method::Post, "/api/up/init") => up_init(req, &env).await,
        (Method::Put, "/api/up/chunk") => up_chunk(req, &env, &url).await,
        (Method::Post, "/api/up/complete") => up_complete(req, &env).await,
        (Method::Put, "/api/up/cover") => up_cover(req, &env, &url).await,
        (Method::Get, "/api/thumb") => media_get(&req, &env, &url, false).await,
        (Method::Get, "/api/chunk") => media_get(&req, &env, &url, true).await,
        (Method::Post, "/api/view") => view(req, &env).await,
        (Method::Post, "/api/video") => add_video(req, &env).await,
        _ => fail("topilmadi", 404),
    }
}
