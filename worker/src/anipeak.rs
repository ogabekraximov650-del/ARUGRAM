// ══════════════════════════════════════════════════════════════════
//  ANIPEAK YUKLASH — kodlash botining navbatdagi bo'limi
// ══════════════════════════════════════════════════════════════════
//
// TALAB (foydalanuvchi): "Botga anipeak yuklash degan tugma qo'sh va bu
// huddi anibla yuklashdek ishlasin va qism tanlaganda yani qismni ustiga
// bosganda SUB DUB tanlash va sifat tanlash bo'lsin".
//
// ANIPEAK ilovasi (`com.ezaowsla.anipeak`) API'si — APK dex tahlilidan
// (Retrofit annotationlari) va jonli so'rovlardan aniqlangan (2026-12):
//   * baza: `https://rust.ohya.men` (shifrlangan config'dan ochildi);
//   * kirish: `POST /api/auth/sync {provider:"google", token:<Google JWT>}`
//     -> `data.access_token` (Bearer, HS256, 1 YIL amal qiladi);
//   * qidiruv: `GET /api/series?search=&page=` (LOGINSIZ), javob
//     `{data: [...], meta: {current_page, last_page, total}}`;
//   * oxirgi yuklanganlar: `GET /api/v2/home/series?page=` (LOGINSIZ);
//   * tafsilotlar: `GET /api/series/show/{uuid}` (BEARER);
//   * fasllar: `GET /api/series/seasons/{series_uuid}` (BEARER) ->
//     `[{order, label, uuid, title, episode_count, thumbnail}]`;
//   * qismlar: `GET /api/series/episode/{season_uuid}` (BEARER) ->
//     `[{uuid, episode_number, title, sources: {SUB, DUB, HSUB, RAW}}]`;
//   * qism videolari: `GET /api/episode/show/{episode_uuid}` (BEARER) ->
//     `videos: [{quality: "720P", url, group: "HSUB"|"DUB"|..., size: {byte, format}}]`
//     — TO'G'RIDAN-TO'G'RI MP4 (`cdn-vid.win`, loginsiz yuklanadi).
//
// OQIM: anime → fasl → qism → SUB/DUB guruh → sifat → navbat. Video
// `anibla_jobs` NAVBATIGA yoziladi (`anibla.rs` bilan bitta navbat, bitta
// workflow): GitHub Actions (`tool/anibla/download.py`) to'g'ridan-to'g'ri
// MP4'ni ffmpeg bilan (qayta kodlamasdan) yig'ib, yopiq kanalga yuklaydi.
//
// TOKEN: AniPeak Bearer tokenni foydalanuvchi botga yozadi (ilovadan
// olingan, "eyJ" bilan boshlanadi) — worker `GET /api/profile/me` bilan
// tekshiradi va `app_config.anipeak_token` ga SHIFRLAB saqlaydi
// (AES-128-CTR, kalit `ENCODE_TOKEN` dan; kalit bazada yo'q).
// 1 yillik token — qayta kirish shart emas, eskirsa bot xabar beradi.
//
// HOLAT: `encbot_mode='anipeak'` (shu rejimda yozilgan matn — qidiruv yoki
// token), `anipeak_nav` — oxirgi qidiruv natijalari va ochiq ro'yxat holati.

use super::*;

pub(crate) const BTN: &str = "\u{1F3AC} AniPeak yuklash";
const BTN_SEARCH: &str = "\u{1F50D} Izlash";
const BTN_QUEUE: &str = "\u{1F4CB} Yuklash navbati";
const BTN_NEW: &str = "\u{1F195} Oxirgi yuklanganlar";
const BTN_PREV: &str = "\u{25C0}\u{FE0F} Oldingi";
const BTN_NEXT: &str = "Keyingi \u{25B6}\u{FE0F}";
const BTN_BACK: &str = "\u{2B05}\u{FE0F} Orqaga";
const BTN_YEARS: &str = "\u{1F4C5} Yil bo'yicha";

const BASE: &str = "https://rust.ohya.men";
/// Qismlar sahifasi (pastki panel, 3 tadan qatorda) — `anibla.rs` bilan bir xil cheklov.
const EP_PAGE: usize = 50;
const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36";
const HTTP_TIMEOUT_MS: u32 = 20_000;

// ─── Token: shifrlash va saqlash ─────────────────────────────────
//
// `anibla.rs` dagi bilan bir xil pattern (AES-128-CTR, `iv:ct` hex),
// lekin alohida prefiks va alohida `app_config` kaliti.

fn cfg_key(env: &Env) -> [u8; 16] {
    let mut h = <sha2::Sha256 as sha2::Digest>::new();
    sha2::Digest::update(&mut h, b"anipeak-token|");
    sha2::Digest::update(&mut h, tg_secret(env, "ENCODE_TOKEN").as_bytes());
    let d: [u8; 32] = sha2::Digest::finalize(h).into();
    let mut k = [0u8; 16];
    k.copy_from_slice(&d[..16]);
    k
}

fn hex_of(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 { return None; }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

fn xor_ctr(env: &Env, iv: &[u8], data: &mut [u8]) -> bool {
    use ctr::cipher::{KeyIvInit, StreamCipher};
    let Ok(iv) = <[u8; 16]>::try_from(iv) else { return false };
    let mut c = ctr::Ctr128BE::<aes::Aes128>::new(&cfg_key(env).into(), &iv.into());
    c.apply_keystream(data);
    true
}

thread_local! {
    /// Token izolyat xotirasida — har so'rovda bazadan o'qilmasin.
    static TOKEN: std::cell::RefCell<String> = std::cell::RefCell::new(String::new());
}

/// Saqlangan token (bo'lsa).
async fn token(env: &Env) -> Option<String> {
    let mem = TOKEN.with(|t| t.borrow().clone());
    if !mem.is_empty() {
        return Some(mem);
    }
    let raw = config_get(env, "anipeak_token").await.filter(|v| !v.is_empty())?;
    let (iv, ct) = raw.split_once(':')?;
    let iv = unhex(iv)?;
    let mut buf = unhex(ct)?;
    if !xor_ctr(env, &iv, &mut buf) { return None; }
    let t = String::from_utf8(buf).ok()?.trim().to_string();
    if t.is_empty() { return None; }
    TOKEN.with(|m| *m.borrow_mut() = t.clone());
    Some(t)
}

async fn has_token(env: &Env) -> bool {
    token(env).await.is_some()
}

/// Tokenning to'g'riligi `GET /api/profile/me` bilan tekshiriladi.
async fn verify(tok: &str) -> std::result::Result<String, String> {
    let (code, text) = http(&format!("{BASE}/api/profile/me"), Method::Get, None, Some(tok)).await?;
    let v: Value = serde_json::from_str(&text).unwrap_or(json!({}));
    let name = v["data"]["name"].as_str().unwrap_or("").trim().to_string();
    if code == 200 && !name.is_empty() {
        return Ok(name);
    }
    Err(format!("token qabul qilinmadi (HTTP {code})"))
}

/// Yangi token: tekshiriladi, shifrlanib saqlanadi.
pub(crate) async fn connect_token(env: &Env, tok: &str) -> std::result::Result<String, String> {
    let tok = tok.trim().to_string();
    let name = verify(&tok).await?;
    let iv_hex = random_hex(32);
    let iv = unhex(&iv_hex).ok_or("tasodifiy son olinmadi")?;
    let mut buf = tok.as_bytes().to_vec();
    if !xor_ctr(env, &iv, &mut buf) { return Err("shifrlab bo'lmadi".into()); }
    config_put(env, "anipeak_token", &format!("{iv_hex}:{}", hex_of(&buf))).await;
    TOKEN.with(|m| *m.borrow_mut() = tok);
    Ok(name)
}

// ─── Ilova bilan aloqa ───────────────────────────────────────────

async fn http(url: &str, method: Method, body: Option<Value>, bearer: Option<&str>)
    -> std::result::Result<(u16, String), String> {
    let h = Headers::new();
    let _ = h.set("User-Agent", UA);
    let _ = h.set("Accept", "application/json");
    if body.is_some() {
        let _ = h.set("Content-Type", "application/json");
    }
    if let Some(b) = bearer {
        let _ = h.set("Authorization", &format!("Bearer {b}"));
    }
    let mut init = RequestInit::new();
    init.with_method(method).with_headers(h);
    if let Some(b) = body {
        init.with_body(Some(b.to_string().into()));
    }
    let req = Request::new_with_init(url, &init).map_err(|e| e.to_string())?;
    // Ilova javob bermasa so'rov cheksiz osilib qolmasin: 20 s dan keyin bekor qilinadi.
    let signal = AbortSignal::from(worker::web_sys::AbortSignal::timeout_with_u32(HTTP_TIMEOUT_MS));
    let mut r = Fetch::Request(req).send_with_signal(&signal).await
        .map_err(|e| if signal.aborted() { format!("sayt {0} s ichida javob bermadi", HTTP_TIMEOUT_MS / 1000) } else { format!("tarmoq: {e}") })?;
    let code = r.status_code();
    let text = r.text().await.unwrap_or_default();
    Ok((code, text))
}

thread_local! {
    /// Javoblar xotirada 3 daqiqa: bir xil ro'yxat qayta bosilsa darhol chiqadi.
    static GET_CACHE: std::cell::RefCell<std::collections::HashMap<String, (i64, Value)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}
const GET_CACHE_MS: i64 = 3 * 60 * 1000;

/// API'dan JSON. `auth` — token kerak.
async fn get(env: &Env, path: &str, auth: bool) -> std::result::Result<Value, String> {
    if !auth {
        let now = now_ms();
        if let Some(v) = GET_CACHE.with(|c| c.borrow().get(path).filter(|(t, _)| now - *t < GET_CACHE_MS).map(|(_, v)| v.clone())) {
            return Ok(v);
        }
        let v = get_raw(env, path, auth).await?;
        GET_CACHE.with(|c| {
            let mut m = c.borrow_mut();
            if m.len() >= 40 {
                m.retain(|_, (t, _)| now - *t < GET_CACHE_MS);
                if m.len() >= 40 { m.clear(); }
            }
            m.insert(path.to_string(), (now, v.clone()));
        });
        return Ok(v);
    }
    get_raw(env, path, auth).await
}

async fn get_raw(env: &Env, path: &str, auth: bool) -> std::result::Result<Value, String> {
    let url = format!("{}/{}", BASE, path.trim_start_matches('/'));
    let bearer = if auth {
        match token(env).await {
            Some(t) => Some(t),
            None => return Err("AniPeak tokeni ulanmagan \u{2014} ilovadan olingan tokenni (eyJ... bilan boshlanadi) shu chatga yozing.".into()),
        }
    } else { None };
    let (code, text) = http(&url, Method::Get, None, bearer.as_deref()).await?;
    if code == 401 {
        // Token eskirgan yoki o'chirilgan — eski tokeni xotiradan olib tashlaymiz.
        TOKEN.with(|m| *m.borrow_mut() = String::new());
        return Err("AniPeak tokeni eskirgan yoki noto'g'ri \u{2014} yangi tokenni yozing (eyJ... bilan boshlanadi).".into());
    }
    let v: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => return Err(format!("javob tushunarsiz (HTTP {code})")),
    };
    if code >= 400 || v["success"].as_bool() == Some(false) {
        return Err(format!("sayt: {} (HTTP {code})", v["message"].as_str().unwrap_or("xato")));
    }
    Ok(v)
}

fn data_list(v: &Value) -> Vec<Value> {
    v["data"].as_array().cloned().unwrap_or_default()
}

/// URL qismi uchun foiz-kodlash (qidiruv so'zi).
fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

// ─── Navigatsiya holati ──────────────────────────────────────────
//
// Ro'yxatlar PASTKI PANELDAN (`anibla.rs` dagidek): anime — qatorga bitta,
// qismlar — qatorga uchta, guruh va sifat — qatorga bitta. Tugma bosilganda
// uning MATNI keladi; qaysi ro'yxat ochiqligi `v` da.

#[derive(Default, Serialize, Deserialize, Clone)]
struct Item {
    /// Series UUID.
    s: String,
    t: String,
    /// Boshqa nomi (inglizcha).
    #[serde(default)]
    te: String,
    #[serde(default)]
    y: String,
    #[serde(default)]
    img: String,
    #[serde(default)]
    score: String,
}

impl Item {
    /// Ro'yxatdagi tugma matni (shu matn qaytib kelganda aynan shu element).
    fn label(&self) -> String {
        let mut l = format!("\u{1F4FA} {}", self.t);
        if !self.y.is_empty() && self.y != "0" {
            l.push_str(&format!(" \u{00B7} {}", self.y));
        }
        l
    }
}

#[derive(Default, Serialize, Deserialize, Clone)]
struct Season {
    u: String,
    label: String,
    cnt: i64,
}

fn season_label(s: &Season) -> String {
    let l = s.label.trim();
    let rest = l.strip_prefix("Season ").unwrap_or(l).trim();
    if rest.chars().all(|c| c.is_ascii_digit()) {
        format!("{rest}-fasl")
    } else {
        l.to_string()
    }
}

#[derive(Default, Serialize, Deserialize, Clone)]
struct Episode {
    u: String,
    num: i64,
    t: String,
}

#[derive(Default, Serialize, Deserialize, Clone)]
struct Vid {
    /// Sifat ("720P").
    q: String,
    /// To'g'ridan-to'g'ri MP4 manzil.
    u: String,
    /// Guruh: HSUB | DUB | SUB | RAW.
    g: String,
    /// Hajm ("127.35 MB").
    sz: String,
    b: i64,
    h: i64,
}

impl Vid {
    fn label(&self) -> String {
        let mut l = format!("\u{2B07}\u{FE0F} {}", quality_name(self.h));
        if !self.sz.is_empty() {
            l.push_str(&format!(" \u{00B7} {}", self.sz));
        }
        l
    }
}

fn quality_name(h: i64) -> String {
    if h > 0 { format!("{h}p") } else { "asl sifat".into() }
}

fn quality_height(q: &str) -> i64 {
    q.trim().trim_end_matches('P').trim_end_matches('p').parse().unwrap_or(0)
}

/// Guruh tugmasi nomi (foydalanuvchi: SUB — yaponcha, DUB — inglizcha).
fn group_label(g: &str) -> String {
    match g {
        "HSUB" => "\u{1F1EF}\u{1F5F5} Yaponcha (hardsub)".into(),
        "DUB" => "\u{1F1FA}\u{1F1F8} Inglizcha (dublyaj)".into(),
        "SUB" => "\u{1F4AC} Subtitr (SUB)".into(),
        "RAW" => "\u{1F39E}\u{FE0F} Raw (subtitr'siz)".into(),
        other => format!("\u{1F39E}\u{FE0F} {other}"),
    }
}

#[derive(Default, Serialize, Deserialize, Clone)]
struct Nav {
    n: String,
    q: String,
    /// Ro'yxat nomi (sarlavha uchun).
    #[serde(default)]
    lt: String,
    p: i64,
    pages: i64,
    total: i64,
    items: Vec<Item>,
    /// Ochiq ro'yxat: `list` | `seasons` | `eps` | `g` | `q`.
    #[serde(default)]
    v: String,
    /// Tanlangan anime (items ichida), fasl, qism, sahifa, guruh.
    #[serde(default)]
    i: i64,
    #[serde(default)]
    j: i64,
    #[serde(default)]
    k: i64,
    #[serde(default)]
    ep: i64,
    #[serde(default)]
    g: String,
    /// Tanlangan qismning videolari (guruh va sifat tanlashda ishlatiladi).
    #[serde(default)]
    vids: Vec<Vid>,
}

async fn nav_get(env: &Env) -> Nav {
    config_get(env, "anipeak_nav").await
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default()
}

/// Hozirgi UTC yil (tashqi kutubxonasiz, civil-from-days).
fn cur_year() -> i64 {
    let z = now_ms() / 86_400_000 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    y + if mp < 10 { 1 } else { 0 }
}

/// Yillar 10 TADAN sahifalanadi: har sahifada FAQAT shu 10 yil so'raladi
/// (`per_page=1`, har javob ~100 bayt, max 10 subrequest) — Cloudflare'ning
/// 50-subrequest chegarasiga aniq sig'adi. Sonlar `app_config.anipeak_years`da
/// 24 soat keshlanadi; sahifa joyi `anipeak_ypage`da saqlanadi.
const YEARS_KEY: &str = "anipeak_years";
const YPAGE_KEY: &str = "anipeak_ypage";
const YEAR_PAGE: i64 = 10;
const YEAR_FLOOR: i64 = 1940;
const BTN_YEARS_UP: &str = "\u{2B06}\u{FE0F} Yangi yillar";
const BTN_YEARS_DOWN: &str = "\u{2B07}\u{FE0F} Eski yillar";

/// Kesh: {"at": ts, "m": {"2026": 276, ...}} -> (yil->soni, saqlangan vaqt).
fn year_map_of(raw: Option<String>) -> (std::collections::BTreeMap<i64, i64>, i64) {
    let Some(j) = raw.and_then(|v| serde_json::from_str::<Value>(&v).ok()) else {
        return (std::collections::BTreeMap::new(), 0);
    };
    let m: std::collections::BTreeMap<i64, i64> = j["m"].as_object().map(|o| o.iter()
        .filter_map(|(k, x)| Some((k.parse::<i64>().ok()?, x.as_i64()?)))
        .collect()).unwrap_or_default();
    (m, j["at"].as_i64().unwrap_or(0))
}

/// "📅 Yil bo'yicha": 10 tadan sahifa (yangi yil TEPADA). Faqat shu sahifaning
/// yillari so'raladi (max 10 subrequest); "⬆️ Yangi yillar / ⬇️ Eski yillar"
/// bilan sahifa almashinadi.
async fn years_panel(env: &Env, chat: i64, from: i64) {
    let cy = cur_year();
    let top = from.clamp(YEAR_FLOOR, cy);
    let years: Vec<i64> = (0..YEAR_PAGE).map(|i| top - i).filter(|y| *y >= YEAR_FLOOR).collect();
    // DARHOL "⏳" xabar — keyin SHU xabar natijaga almashtiriladi (bot jim qolmasin).
    let status = encbot_api(env, "sendMessage", json!({
        "chat_id": chat, "text": "\u{23F3} Yillar tekshirilmoqda..."
    })).await.ok().and_then(|v| v["message_id"].as_i64()).unwrap_or(0);
    let edit = |t: &str, kb: Option<Value>| {
        let mut b = json!({"chat_id": chat, "message_id": status, "parse_mode": "HTML",
                           "disable_web_page_preview": true, "text": t});
        if let Some(k) = kb { b["reply_markup"] = k; }
        async move { encbot_api(env, "editMessageText", b).await.is_err() }
    };
    let (mut m, at) = year_map_of(config_get(env, YEARS_KEY).await);
    let stale = now_ms() - at > 24 * 3600 * 1000;
    let mut err = String::new();
    for y in &years {
        if !stale && m.contains_key(y) { continue; }
        match get(env, &format!("api/series?search=&page=1&per_page=1&year={y}"), true).await {
            Ok(v) => { m.insert(*y, jint(&v["meta"], "total")); }
            Err(e) => { err = e; break; }
        }
    }
    if m.is_empty() {
        let t = if err.is_empty() { "\u{1F937} Yillar topilmadi.".to_string() } else {
            format!("\u{274C} Yillar ro'yxatini olib bo'lmadi, birozdan keyin qayta urinib ko'ring.\n<code>{}</code>", html_escape(&err))
        };
        if status == 0 || edit(&t, None).await { encbot_send(env, chat, &t, None).await; }
        return;
    }
    if err.is_empty() {
        let map_json: std::collections::BTreeMap<String, i64> = m.iter()
            .map(|(k, v)| (k.to_string(), *v)).collect();
        config_put(env, YEARS_KEY, &json!({"at": now_ms(), "m": map_json}).to_string()).await;
    }
    config_put(env, YPAGE_KEY, &top.to_string()).await;
    // Bo'sh (0 ta anime) yillar ko'rsatilmaydi.
    let shown: Vec<i64> = years.iter().copied().filter(|y| m.get(y).copied().unwrap_or(0) > 0).collect();
    let rows: Vec<Vec<String>> = shown.iter()
        .map(|y| vec![format!("\u{1F4C5} {y}-yil \u{00B7} {} ta anime", m[y])]).collect();
    let mut nav_rows: Vec<Vec<String>> = Vec::new();
    let mut nr: Vec<String> = Vec::new();
    if top < cy { nr.push(BTN_YEARS_UP.to_string()); }
    if top - YEAR_PAGE >= YEAR_FLOOR { nr.push(BTN_YEARS_DOWN.to_string()); }
    if !nr.is_empty() { nav_rows.push(nr); }
    let total: i64 = shown.iter().map(|y| m[y]).sum();
    let note = if err.is_empty() { String::new() } else {
        "\n\n\u{26A0}\u{FE0F} Ba'zi yillar hali olinmadi \u{2014} sahifani yana ochib ko'ring.".to_string()
    };
    let text = format!("\u{1F4C5} <b>Yil bo'yicha</b> \u{2014} shu sahifada {total} ta anime.\n\n\
                        \u{2B07}\u{FE0F} Yilni tanlang:{note}");
    let mut all_rows = rows;
    all_rows.extend(nav_rows);
    let pnl = panel(all_rows, false);
    if status == 0 || edit(&text, Some(pnl.clone())).await { encbot_send(env, chat, &text, Some(pnl)).await; }
}

async fn nav_put(env: &Env, nav: &Nav) {
    config_put(env, "anipeak_nav", &serde_json::to_string(nav).unwrap_or_default()).await;
}

fn kb(rows: Vec<Vec<Value>>) -> Value {
    json!({"inline_keyboard": rows})
}

fn btn(text: &str, data: String) -> Value {
    json!({"text": text, "callback_data": data})
}

/// Pastki panel: doimiy boshqaruv tugmalari TEPADA, keyin berilgan qatorlar.
fn panel(rows: Vec<Vec<String>>, back: bool) -> Value {
    let mut all = if back {
        vec![
            vec![BTN_BACK.to_string(), postbot::BTN_HOME.to_string()],
            vec![BTN_QUEUE.to_string(), ENCBOT_BTN_STATUS.to_string()],
        ]
    } else {
        vec![
            vec![BTN_NEW.to_string(), BTN_SEARCH.to_string()],
            vec![BTN_YEARS.to_string()],
            vec![BTN_QUEUE.to_string(), ENCBOT_BTN_STATUS.to_string(), postbot::BTN_HOME.to_string()],
        ]
    };
    all.extend(rows);
    encbot_keyboard(all)
}

fn menu_keyboard() -> Value {
    panel(vec![], false)
}

// ─── Bot: menyu va qidiruv ───────────────────────────────────────

pub(crate) async fn menu(env: &Env, chat: i64) {
    config_put(env, "anipeak_nav", "").await;
    config_put(env, "encbot_mode", "anipeak").await;
    let warn = if !has_token(env).await {
        "\n\n\u{26A0}\u{FE0F} <b>Token ulanmagan:</b> AniPeak ilovasidan olingan tokenni (boshlanishi <code>eyJ...</code>) shu chatga yozing \u{2014} tekshirilib, shifrlab saqlanadi."
    } else { "" };
    let pnl = panel(vec![], false);
    encbot_send(env, chat, &format!(
        "\u{1F3AC} <b>AniPeak yuklash</b>\n\n\
         \u{1F50D} Anime nomini yozing yoki pastdan tanlang.\n\
         Anime \u{2192} fasl \u{2192} qism \u{2192} <b>SUB/DUB</b> \u{2192} <b>sifat</b>. Video navbatga tushadi, \
         GitHub Actions orqali ketma-ket yuklanib, shu chatga yuboriladi.{warn}"),
        Some(pnl)).await;
}

/// Foydalanuvchi yozgan matn (qidiruv, tugma yoki token).
pub(crate) async fn on_message(env: &Env, msg: &Value, chat: i64) {
    let text = msg["text"].as_str().unwrap_or("").trim().to_string();

    // TOKEN: "eyJ" bilan boshlanadigan matn — AniPeak Bearer tokeni.
    if text.starts_with("eyJ") && text.len() > 40 {
        let status = encbot_api(env, "sendMessage", json!({
            "chat_id": chat, "text": "\u{23F3} Token tekshirilmoqda...",
        })).await.ok().and_then(|v| v["message_id"].as_i64()).unwrap_or(0);
        let res = match connect_token(env, &text).await {
            Ok(name) => format!("\u{2705} <b>AniPeak akkaunt ulandi:</b> {}", html_escape(&name)),
            Err(e) => format!("\u{274C} Token ulanmadi: {}", html_escape(&e)),
        };
        let body = json!({"chat_id": chat, "message_id": status, "parse_mode": "HTML", "text": res});
        if status == 0 || encbot_api(env, "editMessageText", body).await.is_err() {
            encbot_send(env, chat, &res, None).await;
        }
        return;
    }

    if text == BTN_QUEUE {
        queue_list(env, chat).await;
        return;
    }
    if text.is_empty() || text == BTN_SEARCH {
        encbot_send(env, chat, "\u{270D}\u{FE0F} Anime nomini yozing:", None).await;
        return;
    }
    if text == BTN_NEW {
        listing(env, chat, "", "Oxirgi yuklanganlar", 1).await;
        return;
    }
    if text == BTN_YEARS {
        years_panel(env, chat, cur_year()).await;
        return;
    }
    if text == BTN_YEARS_UP || text == BTN_YEARS_DOWN {
        let cur = config_get(env, YPAGE_KEY).await
            .and_then(|v| v.parse::<i64>().ok()).unwrap_or_else(cur_year);
        let d = if text == BTN_YEARS_UP { YEAR_PAGE } else { -YEAR_PAGE };
        years_panel(env, chat, cur + d).await;
        return;
    }
    // Yil tugmasi: "\u{1F4C5} 2026-yil \u{00B7} 53 ta anime" yoki yozilgan yil: "2002".
    if let Some(rest) = text.strip_prefix("\u{1F4C5} ") {
        let num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(y) = num.parse::<i64>() {
            if (1900..=2100).contains(&y) && rest.contains("-yil") {
                listing(env, chat, "", &format!("{y}-yil"), 1).await;
                return;
            }
        }
    }
    if let Ok(y) = text.parse::<i64>() {
        if (1900..=2100).contains(&y) {
            listing(env, chat, "", &format!("{y}-yil"), 1).await;
            return;
        }
    }
    let mut nav = nav_get(env).await;
    if text == BTN_BACK {
        match nav.v.as_str() {
            "q" | "g" => {
                let pg = nav.ep;
                show_eps(env, chat, nav, pg).await;
            }
            "eps" => {
                // Fasllarga: bitta fasl bo'lsa — ro'yxatga.
                let many = match cur_item(&nav) {
                    Some(it) => seasons(env, &it.s).await.map(|s| s.len() > 1).unwrap_or(false),
                    None => false,
                };
                if many { show_seasons(env, chat, nav).await } else { list_view(env, chat, nav).await }
            }
            "seasons" | "list" => list_view(env, chat, nav).await,
            _ => {
                let pnl = menu_keyboard();
                encbot_send(env, chat, "\u{1F50D} Anime nomini yozing yoki pastdan tanlang:", Some(pnl)).await;
            }
        }
        return;
    }
    if text == BTN_PREV || text == BTN_NEXT {
        let d = if text == BTN_NEXT { 1 } else { -1 };
        if nav.v == "eps" {
            let pg = (nav.ep + d).max(0);
            show_eps(env, chat, nav, pg).await;
        } else if !nav.n.is_empty() {
            let page = (nav.p + d).clamp(1, nav.pages.max(1));
            let q = nav.q.clone();
            let lt = nav.lt.clone();
            listing(env, chat, &q, &lt, page).await;
        }
        return;
    }
    // Ro'yxatdagi anime.
    if let Some(i) = nav.items.iter().position(|it| it.label() == text) {
        nav.i = i as i64;
        show_item(env, chat, nav).await;
        return;
    }
    // Fasl: "\U+1F5C2 2-fasl".
    if let Some(name) = text.strip_prefix("\u{1F5C2} ") {
        if let Some(it) = cur_item(&nav) {
            if let Ok(ss) = seasons(env, &it.s).await {
                if let Some(j) = ss.iter().position(|s| season_label(s) == name.trim()) {
                    nav.j = j as i64;
                    show_eps(env, chat, nav, 0).await;
                    return;
                }
            }
        }
    }
    // Qism: "▶ 12-qism".
    if let Some(rest) = text.strip_prefix("\u{25B6}\u{FE0F} ") {
        if let Some(num) = rest.strip_suffix("-qism").and_then(|n| n.trim().parse::<i64>().ok()) {
            show_groups(env, chat, nav, num).await;
            return;
        }
    }
    // SUB/DUB guruh: guruh tugmasi matni bilan topiladi.
    if nav.v == "g" {
        if let Some(g) = nav.vids.iter().find(|v| group_label(&v.g) == text).map(|v| v.g.clone()) {
            show_qualities(env, chat, &nav, &g).await;
            return;
        }
    }
    // Sifat: "⬇ 720p · 127.35 MB".
    if let Some(rest) = text.strip_prefix("\u{2B07}\u{FE0F} ") {
        let h: i64 = rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0);
        pick_quality(env, chat, &nav, h).await;
        return;
    }
    if text.chars().count() < 3 {
        encbot_send(env, chat, "Kamida 3 ta harf yozing.", None).await;
        return;
    }
    let q: String = text.chars().take(80).collect();
    listing(env, chat, &q, "", 1).await;
}

// ─── Ro'yxat: qidiruv va oxirgi yuklanganlar ─────────────────────

async fn listing(env: &Env, chat: i64, q: &str, label: &str, page: i64) {
    // Yil bo'yicha: label "2026-yil" bo'lsa — `year=` parametri bilan so'raladi.
    let y: i64 = label.strip_suffix("-yil").and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    // /api/series endi bearer talab qiladi; /api/v2/home/series ochiq qoldi.
    let (path, auth) = if y > 0 {
        (format!("api/series?search=&page={page}&year={y}"), true)
    } else if q.is_empty() {
        (format!("api/v2/home/series?page={page}"), false)
    } else {
        (format!("api/series?search={}&page={page}", enc(q)), true)
    };
    let v = match get(env, &path, auth).await {
        Ok(v) => v,
        Err(e) => {
            encbot_send(env, chat, &format!("\u{274C} Ro'yxatni olib bo'lmadi: {}", html_escape(&e)), None).await;
            return;
        }
    };
    let items: Vec<Item> = data_list(&v).iter().map(|x| Item {
        s: x["uuid"].as_str().unwrap_or("").to_string(),
        t: x["title"].as_str().unwrap_or("").trim().to_string(),
        te: x["title_en"].as_str().unwrap_or("").trim().to_string(),
        y: x["start_date"].as_str().unwrap_or("").trim().to_string(),
        img: x["url_thumbnail"].as_str().unwrap_or("").trim().to_string(),
        score: x["mal_score"].as_str().unwrap_or("").trim().to_string(),
    }).filter(|i| !i.s.is_empty() && !i.t.is_empty()).collect();
    if items.is_empty() {
        let t = if q.is_empty() {
            "\u{1F937} Hozircha hech narsa yo'q.".to_string()
        } else {
            format!("\u{1F937} <b>\u{00AB}{}\u{00BB}</b> bo'yicha hech narsa topilmadi.\n\
                     Boshqacha yozib ko'ring (lotin harflarida).", html_escape(q))
        };
        encbot_send(env, chat, &t, None).await;
        return;
    }
    let pages = jint(&v["meta"], "last_page").max(1);
    let total = jint(&v["meta"], "total").max(items.len() as i64);
    let nav = Nav {
        n: (now_ms() % 1_000_000).to_string(),
        q: q.to_string(),
        lt: label.to_string(),
        p: page, pages, total, items,
        ..Default::default()
    };
    list_view(env, chat, nav).await;
}

/// Saqlangan ro'yxatni (qayta so'ramasdan) pastki panelga chiqaradi.
async fn list_view(env: &Env, chat: i64, mut nav: Nav) {
    nav.v = "list".into();
    let mut top: Vec<Vec<String>> = Vec::new();
    let mut nr = Vec::new();
    if nav.p > 1 { nr.push(BTN_PREV.to_string()); }
    if nav.p < nav.pages { nr.push(BTN_NEXT.to_string()); }
    if !nr.is_empty() { top.push(nr); }
    let items: Vec<Vec<String>> = nav.items.iter().map(|it| vec![it.label()]).collect();
    let head = if nav.q.is_empty() {
        let icon = if nav.lt.ends_with("-yil") { "\u{1F4C5}" } else { "\u{1F195}" };
        format!("{icon} <b>{}</b> \u{2014} {} ta", html_escape(&nav.lt), nav.total)
    } else {
        format!("\u{1F50D} <b>\u{00AB}{}\u{00BB}</b> \u{2014} {} ta natija", html_escape(&nav.q), nav.total)
    };
    let page = if nav.pages > 1 { format!(" \u{00B7} {}/{}-sahifa", nav.p, nav.pages) } else { String::new() };
    let text = format!("{head}{page}\n\n\u{2B07}\u{FE0F} Pastdan tanlang:");
    nav_put(env, &nav).await;
    send_list(env, chat, &text, top, items, false).await;
}

// ─── Anime / fasl / qism ─────────────────────────────────────────

// ─── BRIDGE YORDAMCHILARI (bridge.rs) ─────────────────────────────
// Agent panel bot o'rniga to'g'ridan-to'g'ri so'rov yuborishi uchun.
// Qidiruvga bearer KERAK (api/series), shuning uchun hammasi auth bilan.
pub(crate) async fn search_items(env: &Env, q: &str, page: i64) -> std::result::Result<Vec<Value>, String> {
    let (path, auth) = if q.trim().is_empty() {
        (format!("api/v2/home/series?page={}", page.max(1)), false)
    } else {
        (format!("api/series?search={}&page={}", enc(q), page.max(1)), true)
    };
    let v = get(env, &path, auth).await?;
    Ok(data_list(&v).iter().map(|x| json!({
        "uuid": x["uuid"].as_str().unwrap_or(""),
        "name": x["title"].as_str().unwrap_or(""),
        "name_en": x["title_en"].as_str().unwrap_or(""),
        "year": x["start_date"].as_str().unwrap_or(""),
        "img": x["url_thumbnail"].as_str().unwrap_or(""),
        "score": x["mal_score"].as_str().unwrap_or(""),
    })).filter(|x| !x["uuid"].as_str().unwrap_or("").is_empty()).collect())
}

/// Fasllar (bridge): uuid, nomi, qismlar soni.
pub(crate) async fn seasons_pub(env: &Env, uuid: &str) -> std::result::Result<Vec<Value>, String> {
    Ok(seasons(env, uuid).await?.iter().map(|s| json!({
        "uuid": s.u, "label": season_label(s), "count": s.cnt,
    })).collect())
}

/// Qismlar (bridge): uuid, raqam, nomi.
pub(crate) async fn episodes_pub(env: &Env, season_uuid: &str) -> std::result::Result<Vec<Value>, String> {
    Ok(episodes(env, season_uuid).await?.iter().map(|e| json!({
        "uuid": e.u, "num": e.num, "title": e.t,
    })).collect())
}

async fn seasons(env: &Env, uuid: &str) -> std::result::Result<Vec<Season>, String> {
    let v = get(env, &format!("api/series/seasons/{}", enc(uuid)), true).await?;
    // API tartibi (`order` bo'yicha) saqlanadi.
    let ss: Vec<Season> = data_list(&v).iter().map(|s| Season {
        u: s["uuid"].as_str().unwrap_or("").to_string(),
        label: s["label"].as_str().or_else(|| s["title"].as_str()).unwrap_or("").trim().to_string(),
        cnt: jint(s, "episode_count"),
    }).filter(|s| !s.u.is_empty()).collect();
    if !ss.is_empty() { return Ok(ss); }
    // Fasllarsiz animelar (yangi chiqqanlar, masalan Psyren 2026): qismlar
    // to'g'ridan-to'g'ri series uuid bilan bor — bitta virtual "1-fasl" qilib
    // qaytaramiz, pastdagi oqim (qism/SUB-DUB/sifat) o'zgarmas ishlaydi.
    let ev = get(env, &format!("api/series/episode/{}", enc(uuid)), true).await?;
    let eps = data_list(&ev);
    if eps.is_empty() { return Ok(vec![]); }
    Ok(vec![Season {
        u: uuid.to_string(),
        label: "Season 1".to_string(),
        cnt: eps.len() as i64,
    }])
}

async fn episodes(env: &Env, season_uuid: &str) -> std::result::Result<Vec<Episode>, String> {
    let v = get(env, &format!("api/series/episode/{}", enc(season_uuid)), true).await?;
    let mut eps: Vec<Episode> = data_list(&v).iter().enumerate().map(|(i, e)| Episode {
        u: e["uuid"].as_str().unwrap_or("").to_string(),
        num: Some(jint_str(e, "episode_number")).filter(|n| *n > 0).unwrap_or(i as i64 + 1),
        t: e["title"].as_str().unwrap_or("").trim().to_string(),
    }).filter(|e| !e.u.is_empty()).collect();
    eps.sort_by_key(|e| e.num);
    Ok(eps)
}

fn cur_item(nav: &Nav) -> Option<Item> {
    usize::try_from(nav.i).ok().and_then(|i| nav.items.get(i)).cloned()
}

fn item_head(it: &Item, info: &str) -> String {
    let mut head = format!("\u{1F4FA} <b>{}</b>", html_escape(&it.t));
    if !it.te.is_empty() && it.te != it.t {
        head.push_str(&format!("\n\u{1F524} {}", html_escape(&it.te)));
    }
    if !it.score.is_empty() {
        head.push_str(&format!("\n\u{2B50} MAL: {}", html_escape(&it.score)));
    }
    if !it.y.is_empty() && it.y != "0" {
        head.push_str(&format!("\n\u{1F4C5} {}", html_escape(&it.y)));
    }
    if !info.is_empty() {
        head.push_str(&format!("\n\n{info}"));
    }
    head
}

/// Anime tanlanganda to'liq ma'lumot (`/api/series/show`).
async fn describe(env: &Env, it: &Item) -> String {
    let Ok(v) = get(env, &format!("api/series/show/{}", enc(&it.s)), true).await else {
        return String::new();
    };
    let d = &v["data"];
    let mut lines: Vec<String> = Vec::new();
    let mut add = |icon: &str, key: &str, val: String| {
        if !val.trim().is_empty() {
            lines.push(format!("{icon} <b>{key}:</b> {}", html_escape(val.trim())));
        }
    };
    add("\u{1F3AD}", "Janrlar", d["genres"].as_array().map(|a| a.iter()
        .filter_map(|g| g["name"].as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default());
    add("\u{1F3E2}", "Studiya", d["studios"].as_array().map(|a| a.iter()
        .filter_map(|g| g["name"].as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default());
    add("\u{1F3AC}", "Turi", d["type"]["name"].as_str().unwrap_or("").to_string());
    let desc = d["synopsis"].as_str().unwrap_or("").trim();
    if !desc.is_empty() {
        let t: String = desc.chars().take(700).collect();
        lines.push(format!("\u{1F4DD} {}", html_escape(&t)));
    }
    lines.join("\n")
}

async fn show_item(env: &Env, chat: i64, mut nav: Nav) {
    let Some(it) = cur_item(&nav) else { return };
    let info = describe(env, &it).await;
    match seasons(env, &it.s).await {
        Ok(ss) if ss.len() > 1 => show_seasons(env, chat, nav).await,
        Ok(ss) if ss.len() == 1 => {
            nav.j = 0;
            show_eps(env, chat, nav, 0).await;
        }
        Ok(_) => encbot_send(env, chat, &format!("{}\n\n\u{1F937} Bu anime AniPeak'da hali qismlarsiz (fasllar qo'shilmagan) \u{2014} boshqa anime tanlab ko'ring.", item_head(&it, &info)), None).await,
        Err(e) => encbot_send(env, chat, &format!("{}\n\n\u{274C} {}", item_head(&it, &info), html_escape(&e)), None).await,
    }
}

async fn show_seasons(env: &Env, chat: i64, mut nav: Nav) {
    let Some(it) = cur_item(&nav) else { return };
    let ss = seasons(env, &it.s).await.unwrap_or_default();
    nav.v = "seasons".into();
    nav_put(env, &nav).await;
    let rows: Vec<Vec<String>> = ss.chunks(2)
        .map(|ch| ch.iter().map(|s| format!("\u{1F5C2} {}", season_label(s))).collect()).collect();
    let text = format!("{}\n\n{} ta fasl \u{2014} pastdan tanlang:", item_head(&it, ""), ss.len());
    send_card(env, chat, &it, &text, panel(rows, true)).await;
}

/// Qismlar pastki panelda: qatorga 3 tadan, `EP_PAGE` tadan sahifa, muqova bilan.
async fn show_eps(env: &Env, chat: i64, mut nav: Nav, page: i64) {
    let Some(it) = cur_item(&nav) else { return };
    let ss = match seasons(env, &it.s).await {
        Ok(ss) => ss,
        Err(e) => { encbot_send(env, chat, &format!("\u{274C} {}", html_escape(&e)), None).await; return; }
    };
    let Some(season) = usize::try_from(nav.j).ok().and_then(|j| ss.get(j)).cloned() else {
        encbot_send(env, chat, "\u{274C} Faslni qaytadan tanlang.", None).await;
        return;
    };
    let eps = match episodes(env, &season.u).await {
        Ok(e) => e,
        Err(e) => { encbot_send(env, chat, &format!("\u{274C} {}", html_escape(&e)), None).await; return; }
    };
    if eps.is_empty() {
        encbot_send(env, chat, &format!("{}\n\n\u{1F937} Bu faslda qismlar topilmadi.", item_head(&it, "")), None).await;
        return;
    }
    let pages = eps.len().div_ceil(EP_PAGE).max(1) as i64;
    nav.ep = page.clamp(0, pages - 1);
    nav.v = "eps".into();
    nav_put(env, &nav).await;
    // Teskari tartib (foydalanuvchi talabi): eng yangi qism birinchi.
    let shown: Vec<&Episode> = eps.iter().rev()
        .skip(nav.ep as usize * EP_PAGE).take(EP_PAGE).collect();
    let mut top: Vec<Vec<String>> = Vec::new();
    let mut nr = Vec::new();
    if nav.ep > 0 { nr.push(BTN_PREV.to_string()); }
    if nav.ep + 1 < pages { nr.push(BTN_NEXT.to_string()); }
    if !nr.is_empty() { top.push(nr); }
    let rows: Vec<Vec<String>> = shown.chunks(3)
        .map(|ch| ch.iter().map(|e| format!("\u{25B6}\u{FE0F} {}-qism", e.num)).collect::<Vec<_>>()).collect();
    let text = format!("{}\n{} \u{00B7} {} ta qism{}\n\n\u{2B07}\u{FE0F} Qismni pastdagi paneldan tanlang (eng yangisi birinchi):",
        item_head(&it, ""), html_escape(&season_label(&season)), eps.len(),
        if pages > 1 { format!(" \u{00B7} {}\u{2013}{}-qismlar", shown[0].num, shown[shown.len() - 1].num) } else { String::new() });
    send_card(env, chat, &it, &text, panel(rows, true)).await;
}

// ─── Qism → SUB/DUB → sifat ──────────────────────────────────────

/// Qism tanlandi: videolar olinadi va SUB/DUB guruhlari chiqadi.
async fn show_groups(env: &Env, chat: i64, mut nav: Nav, num: i64) {
    let Some(it) = cur_item(&nav) else { return };
    let ss = match seasons(env, &it.s).await {
        Ok(ss) => ss,
        Err(e) => { encbot_send(env, chat, &format!("\u{274C} {}", html_escape(&e)), None).await; return; }
    };
    let Some(season) = usize::try_from(nav.j).ok().and_then(|j| ss.get(j)).cloned() else {
        encbot_send(env, chat, "\u{274C} Faslni qaytadan tanlang.", None).await;
        return;
    };
    let eps = episodes(env, &season.u).await.unwrap_or_default();
    let Some(k) = eps.iter().position(|e| e.num == num) else {
        encbot_send(env, chat, &format!("\u{1F937} {num}-qism topilmadi."), None).await;
        return;
    };
    let e = &eps[k];
    let status = encbot_api(env, "sendMessage", json!({
        "chat_id": chat, "text": format!("\u{23F3} {num}-qism videolari olinmoqda..."),
    })).await.ok().and_then(|v| v["message_id"].as_i64()).unwrap_or(0);
    let vids = match episode_videos(env, &e.u).await {
        Ok(v) => v,
        Err(err) => {
            let body = json!({"chat_id": chat, "message_id": status,
                "text": format!("\u{274C} {}", html_escape(&err))});
            if status == 0 || encbot_api(env, "editMessageText", body).await.is_err() {
                encbot_send(env, chat, &format!("\u{274C} {}", html_escape(&err)), None).await;
            }
            return;
        }
    };
    if status > 0 {
        let _ = encbot_api(env, "deleteMessage", json!({"chat_id": chat, "message_id": status})).await;
    }
    if vids.is_empty() {
        encbot_send(env, chat, &format!("\u{1F937} {num}-qismda video topilmadi."), None).await;
        return;
    }
    // Guruhlar: javobdagi birinchi ko'rinish tartibida (HSUB, DUB, ...).
    let mut groups: Vec<String> = Vec::new();
    for v in &vids {
        if !groups.contains(&v.g) { groups.push(v.g.clone()); }
    }
    nav.k = k as i64;
    nav.vids = vids;
    nav.g = String::new();
    nav.v = "g".into();
    nav_put(env, &nav).await;
    let rows: Vec<Vec<String>> = groups.iter().map(|g| vec![group_label(g)]).collect();
    let head = format!("\u{1F4FA} <b>{}</b>\n{} \u{00B7} {}-qism{}", html_escape(&it.t),
        html_escape(&season_label(&season)), e.num,
        if e.t.is_empty() || e.t == e.num.to_string() { String::new() } else { format!(": {}", html_escape(&e.t)) });
    let text = format!("{head}\n\n\u{1F50A} Ovoz formatini tanlang:");
    send_card(env, chat, &it, &text, panel(rows, true)).await;
}

/// Guruh tanlandi: sifatlar (qatorga bitta).
async fn show_qualities(env: &Env, chat: i64, nav: &Nav, g: &str) {
    let Some(it) = cur_item(nav) else { return };
    let mut vids: Vec<Vid> = nav.vids.iter().filter(|v| v.g == g).cloned().collect();
    vids.sort_by(|a, b| b.h.cmp(&a.h).then(b.b.cmp(&a.b)));
    vids.dedup_by_key(|v| v.h);
    let rows: Vec<Vec<String>> = vids.iter().map(|v| vec![v.label()]).collect();
    let mut nav2: Nav = nav.clone();
    nav2.v = "q".into();
    nav2.g = g.to_string();
    nav_put(env, &nav2).await;
    let head = format!("\u{1F4FA} <b>{}</b> \u{00B7} {}\n\n\u{2B07}\u{FE0F} Sifatni tanlang:",
        html_escape(&it.t), group_label(g));
    encbot_send(env, chat, &head, Some(panel(rows, true))).await;
}

/// Qism videolari: `GET /api/episode/show/{uuid}` -> guruh va sifatlar.
/// Bridge uchun (`bridge.rs`): qism videosini guruh/sifat bo'yicha tanlaydi va YANGI
/// to'g'ridan-to'g'ri manzilini oladi (manzillar vaqtinchalik bo'lishi mumkin — har chaqiruvda yangiligi muhim).
/// Qaytadi: (manzil, sifat nomi). EN: resolve a fresh direct video URL for a bridge queue request.
pub(crate) async fn pick_video(env: &Env, uuid: &str, group: &str, h: i64) -> std::result::Result<(String, String), String> {
    let vids = episode_videos(env, uuid).await?;
    let g = group.trim().to_uppercase();
    let usable = |v: &&Vid| !v.u.is_empty() && v.u.starts_with("http");
    let cands: Vec<&Vid> = vids.iter().filter(|v| usable(v) && (g.is_empty() || v.g == g)).collect();
    if cands.is_empty() {
        // Guruh so'ralgan bo'lsa, boshqa tildagi videoga O'TMAYMIZ: aks holda sub dub deb
        // qayta yuklanib, qism ikki marta qo'shilardi.
        let have: Vec<String> = vids.iter().map(|v| v.g.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        return Err(if g.is_empty() {
            "bu qismda video yo'q (hali yuklanmagan)".to_string()
        } else {
            format!("bu qismda {g} video yo'q (mavjud: {})", have.join(", "))
        });
    }
    let v = cands.iter().find(|v| h > 0 && v.h == h)
        .or_else(|| cands.iter().max_by_key(|v| v.h))
        .ok_or("bu qismda video yo'q (hali yuklanmagan)")?;
    Ok((v.u.clone(), format!("{} · {}", group_label(&v.g), quality_name(v.h))))
}

/// Bridge uchun: qism videosining XOM ro'yxati (barcha maydonlar bilan —
/// masalan obunadagi `fast` belgisini ko'rish uchun). Faqat o'qiydi.
pub(crate) async fn videos_raw(env: &Env, ep_uuid: &str) -> std::result::Result<Value, String> {
    let v = get(env, &format!("api/episode/show/{}", enc(ep_uuid)), true).await?;
    Ok(v["data"]["videos"].clone())
}

/// Bridge uchun: serialning XOM `data` obyekti (janrlar, studiya, turi, synopsis).
pub(crate) async fn series_raw(env: &Env, uuid: &str) -> std::result::Result<Value, String> {
    let v = get(env, &format!("api/series/show/{}", enc(uuid)), true).await?;
    Ok(v["data"].clone())
}

/// Bridge uchun: qismning XOM `data` obyekti (intro/opening vaqtlari shu yerda).
pub(crate) async fn episode_raw(env: &Env, ep_uuid: &str) -> std::result::Result<Value, String> {
    let v = get(env, &format!("api/episode/show/{}", enc(ep_uuid)), true).await?;
    Ok(v["data"].clone())
}

async fn episode_videos(env: &Env, ep_uuid: &str) -> std::result::Result<Vec<Vid>, String> {
    let v = get(env, &format!("api/episode/show/{}", enc(ep_uuid)), true).await?;
    let vids: Vec<Vid> = v["data"]["videos"].as_array().cloned().unwrap_or_default().iter().map(|x| {
        let q = x["quality"].as_str().unwrap_or("").trim().to_string();
        let b = jint(x, "size").max(x["size"]["byte"].as_i64().unwrap_or(0));
        Vid {
            h: quality_height(&q),
            q: q.clone(),
            u: x["url"].as_str().unwrap_or("").trim().to_string(),
            g: x["group"].as_str().unwrap_or("").trim().to_uppercase(),
            sz: x["size"]["format"].as_str().unwrap_or("").trim().to_string(),
            b,
        }
    }).filter(|v| !v.u.is_empty() && v.u.starts_with("http")).collect();
    if vids.is_empty() {
        return Err("bu qismda video yo'q (hali yuklanmagan)".into());
    }
    Ok(vids)
}

/// Sifat tanlandi \u{2014} navbatga (`anibla_jobs`, `anibla::kick`).
///
/// TALAB (foydalanuvchi): sifat bosilganda bot DARHOL javob bersin \u{2014} navbatga
/// qo'shildimi yoki nima xato bo'ldi.
async fn pick_quality(env: &Env, chat: i64, nav: &Nav, h: i64) {
    let status = encbot_api(env, "sendMessage", json!({
        "chat_id": chat,
        "text": format!("\u{23F3} {} qabul qilindi \u{2014} navbatga qo'shilmoqda...", quality_name(h)),
    })).await.ok().and_then(|v| v["message_id"].as_i64()).unwrap_or(0);
    let edit = |line: String| json!({"chat_id": chat, "message_id": status, "parse_mode": "HTML", "text": line});
    let fail = |why: String| {
        let body = json!({"chat_id": chat, "message_id": status, "parse_mode": "HTML",
            "text": format!("\u{274C} Navbatga qo'shilmadi: {why}")});
        async move {
            if status == 0 || encbot_api(env, "editMessageText", body).await.is_err() {
                encbot_send(env, chat, &format!("\u{274C} Navbatga qo'shilmadi: {why}"), None).await;
            }
        }
    };
    if nav.v != "q" {
        fail("avval anime, qism va guruhni tanlang.".into()).await;
        return;
    }
    let Some(it) = cur_item(nav) else {
        fail("tanlangan anime topilmadi \u{2014} ro'yxatdan qaytadan tanlang.".into()).await;
        return;
    };
    let Some(v) = nav.vids.iter().filter(|v| v.g == nav.g).find(|v| v.h == h)
        .or_else(|| nav.vids.iter().filter(|v| v.g == nav.g).max_by_key(|v| v.h)).cloned() else {
        fail("sifat topilmadi \u{2014} qaytadan tanlang.".into()).await;
        return;
    };
    // Qism ma'lumoti (sarlavha uchun).
    let ss = seasons(env, &it.s).await.unwrap_or_default();
    let season = usize::try_from(nav.j).ok().and_then(|j| ss.get(j)).cloned();
    let eps = match &season {
        Some(s) => episodes(env, &s.u).await.unwrap_or_default(),
        None => vec![],
    };
    let e = usize::try_from(nav.k).ok().and_then(|k| eps.get(k)).cloned();
    let mut caption = it.t.clone();
    if let Some(s) = &season {
        caption.push_str(&format!("\n{}", season_label(s)));
    }
    if let Some(e) = &e {
        caption.push_str(&format!(" \u{00B7} {}-qism", e.num));
    }
    caption.push_str(&format!("\n{} \u{00B7} {}", group_label(&v.g), quality_name(v.h)));
    let fname: String = caption.lines().take(2).collect::<Vec<_>>().join(" ")
        .chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).take(90).collect();
    let fname = format!("{} {}", fname.trim(), quality_name(v.h));

    // Bir xil video ikki marta navbatga tushmasin (tugma ikki bosilsa).
    let dup = turso_exec(env, "SELECT id FROM anibla_jobs WHERE url=? AND state IN ('queued','running') LIMIT 1",
        vec![TursoArg::text(&v.u)]).await.ok().and_then(|r| first_row(&r));
    if let Some(d) = dup {
        let _ = encbot_api(env, "editMessageText", edit(format!(
            "\u{2139}\u{FE0F} Bu video allaqachon navbatda (#{}).", jint(&d, "id")))).await;
        return;
    }
    let ins = turso_exec(env,
        "INSERT INTO anibla_jobs (url, caption, file_name, chat, status_msg, queued_at, target) VALUES (?,?,?,?,?,?,?) RETURNING id",
        vec![TursoArg::text(&v.u), TursoArg::text(&caption), TursoArg::text(&fname),
             TursoArg::int(chat), TursoArg::int(status), TursoArg::int(now_ms()), TursoArg::text("")]).await;
    let Some(id) = ins.ok().and_then(|r| first_row(&r)).map(|r| jint(&r, "id")) else {
        let _ = encbot_api(env, "editMessageText", edit("\u{274C} Navbatga qo'yib bo'lmadi (baza xatosi).".into())).await;
        return;
    };
    let ahead = turso_exec(env, "SELECT COUNT(*) AS n FROM anibla_jobs WHERE state IN ('queued','running') AND id<?",
        vec![TursoArg::int(id)]).await.ok().and_then(|r| first_row(&r)).map(|r| jint(&r, "n")).unwrap_or(0);
    let kick = anibla::kick(env).await;
    let place = if ahead > 0 { format!("oldinda {ahead} ta video bor") } else { "birinchi bo'lib yuklanadi".to_string() };
    let _ = encbot_api(env, "editMessageText", json!({"chat_id": chat, "message_id": status, "parse_mode": "HTML",
        "text": format!("\u{2705} <b>Navbatga qo'shildi</b> (#{id}, {place})\n{}\n\n{kick}\n\
                         Yuklash boshlanganda jonli holat alohida xabarda chiqadi.",
                        html_escape(&caption))})).await;
}

// ─── Yuklash navbati ─────────────────────────────────────────────
//
// Navbat `anibla.rs` bilan UMUMIY (`anibla_jobs`): o'chirish/qayta urinish
// tugmalari (`zx`, `zr`) `anibla::on_callback` da ishlaydi; shu yerda faqat
// ro'yxat ko'rsatiladi. `Holat` ham umumiy (`lib.rs` da `anibla::status`).

async fn queue_list(env: &Env, chat: i64) {
    let rows = turso_exec(env,
        "SELECT id, caption, state, lease_until, error FROM anibla_jobs ORDER BY queued_at ASC LIMIT 30", vec![]).await
        .map(|r| rows_of(&r)).unwrap_or_default();
    if rows.is_empty() {
        encbot_send(env, chat, "\u{1F4CB} Yuklash navbati bo'sh.", Some(menu_keyboard())).await;
        return;
    }
    let mut text = format!("\u{1F4CB} <b>Yuklash navbati</b> \u{2014} {} ta\n", rows.len());
    let mut kb_rows = Vec::new();
    let mut idle = 0usize;
    for r in &rows {
        let id = jint(r, "id");
        let cap = r["caption"].as_str().unwrap_or("").replace('\n', " \u{00B7} ");
        let st = match r["state"].as_str().unwrap_or("") {
            "running" if jint(r, "lease_until") > now_ms() => "\u{2699}\u{FE0F} yuklanmoqda",
            "error" => "\u{274C} xato",
            _ => "\u{23F3} navbatda",
        };
        if st != "\u{2699}\u{FE0F} yuklanmoqda" { idle += 1; }
        text.push_str(&format!("\n#{id} {} \u{2014} {st}", html_escape(&cap)));
        if r["state"].as_str() == Some("error") {
            text.push_str(&format!("\n   <i>{}</i>", html_escape(r["error"].as_str().unwrap_or(""))));
            kb_rows.push(vec![btn(&format!("\u{1F501} #{id} qayta"), format!("zr:{id}")),
                              btn(&format!("\u{1F5D1} #{id}"), format!("zx:{id}"))]);
        } else if st != "\u{2699}\u{FE0F} yuklanmoqda" {
            kb_rows.push(vec![btn(&format!("\u{1F5D1} #{id} ni olib tashlash"), format!("zx:{id}"))]);
        }
    }
    if idle > 1 {
        kb_rows.push(vec![btn("\u{1F9F9} Navbatdagilarning hammasini o'chirish", "zxa".into())]);
    }
    encbot_send(env, chat, &text, Some(kb(kb_rows))).await;
}

// ─── Yordamchi: xabar yuborish ───────────────────────────────────

fn strip_html(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if tag => {}
            _ => out.push(c),
        }
    }
    out.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// Telegram HTML'idan hisoblanadigan uzunlik (teglar va `&amp;` hisobga kirmaydi).
fn visible_len(html: &str) -> usize {
    let mut n = 0;
    let mut tag = false;
    let mut ent = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if tag => {}
            '&' => { ent = true; n += 1; }
            ';' if ent => ent = false,
            _ if ent => {}
            _ => n += 1,
        }
    }
    n
}

/// Butun son yoki satr ko'rinishidagi butun son (`episode_number`: "12").
fn jint_str(b: &Value, k: &str) -> i64 {
    b[k].as_i64().or_else(|| b[k].as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(0)
}

/// Rasm izohiga sig'masa: (izoh \u{2014} bosh qismi, qolgan matn). Sig'sa \u{2014} `None`.
fn card_split(text: &str) -> Option<(String, String)> {
    if visible_len(text) <= 1024 {
        return None;
    }
    let mut cap: String = text.lines().take(4).collect::<Vec<_>>().join("\n");
    if visible_len(&cap) > 1000 {
        cap = text.lines().next().unwrap_or("").to_string();
    }
    let rest = text.strip_prefix(cap.as_str()).unwrap_or(text).trim_start().to_string();
    Some((cap, rest))
}

/// Muqovali xabar \u{2014} haqiqiy rasm (`sendPhoto`). Muvaffaqiyatini qaytaradi.
async fn send_photo_card(env: &Env, chat: i64, it: &Item, text: &str, markup: Option<&Value>) -> bool {
    if it.img.is_empty() || !it.img.starts_with("http") {
        return false;
    }
    let Some((cap, rest)) = card_split(text) else {
        let mut body = json!({"chat_id": chat, "photo": it.img, "caption": text, "parse_mode": "HTML"});
        if let Some(m) = markup {
            body["reply_markup"] = m.clone();
        }
        return encbot_api(env, "sendPhoto", body).await.is_ok();
    };
    if encbot_api(env, "sendPhoto", json!({"chat_id": chat, "photo": it.img, "caption": cap, "parse_mode": "HTML"})).await.is_err() {
        return false;
    }
    let mut body = json!({"chat_id": chat, "text": rest, "parse_mode": "HTML", "disable_web_page_preview": true});
    if let Some(m) = markup {
        body["reply_markup"] = m.clone();
    }
    // Rasm ketdi \u{2014} ikkinchi xabar o'tmasa ham `true` (xato JIM qolmaydi: oddiy matn bilan qayta uriniladi).
    if let Err(e) = encbot_api(env, "sendMessage", body.clone()).await {
        if e.to_string().contains("parse entities") {
            let mut plain = body.clone();
            plain["text"] = json!(strip_html(&rest));
            plain.as_object_mut().map(|o| o.remove("parse_mode"));
            if let Err(e2) = encbot_api(env, "sendMessage", plain).await {
                encbot_send(env, chat, &format!(
                    "\u{274C} Yuborib bo'lmadi: {} / {}", html_escape(&e.to_string()), html_escape(&e2.to_string())), None).await;
            }
        }
    }
    true
}

/// Karta (rasm bilan, bo'lmasa oddiy matn).
async fn send_card(env: &Env, chat: i64, it: &Item, text: &str, markup: Value) {
    let markup = if markup["remove_keyboard"].is_boolean() { None } else { Some(markup) };
    if send_photo_card(env, chat, it, text, markup.as_ref()).await {
        return;
    }
    encbot_send(env, chat, text, markup).await;
}

/// Uzun ro'yxatni pastki panelga chiqaradi (rad etsa kamroq tugma bilan qayta urinadi).
async fn send_list(env: &Env, chat: i64, text: &str, top: Vec<Vec<String>>, items: Vec<Vec<String>>, back: bool) {
    let total: usize = items.iter().map(|r| r.len()).sum();
    let mut last_err = String::new();
    for cap in [usize::MAX, 40] {
        let mut rows = top.clone();
        let mut shown = 0usize;
        for r in &items {
            if shown + r.len() > cap { break; }
            shown += r.len();
            rows.push(r.clone());
        }
        let t = if shown < total {
            format!("{text}\n\n\u{26A0}\u{FE0F} Telegram paneli cheklovi: {total} tadan faqat birinchi {shown} tasi ko'rsatildi. Qolganini nom yozib qidiring.")
        } else { text.to_string() };
        let markup = panel(rows, back);
        match encbot_api(env, "sendMessage", json!({
            "chat_id": chat, "text": t, "parse_mode": "HTML",
            "disable_web_page_preview": true, "reply_markup": markup.clone(),
        })).await {
            Ok(_) => return,
            Err(e) => {
                let msg = e.to_string();
                if msg.contains("parse entities") {
                    if encbot_api(env, "sendMessage", json!({
                        "chat_id": chat, "text": strip_html(&t),
                        "disable_web_page_preview": true, "reply_markup": markup,
                    })).await.is_ok() { return; }
                }
                last_err = msg;
                if last_err.contains("Too Many Requests") { break; }
            }
        }
    }
    encbot_send(env, chat, &format!(
        "\u{274C} Ro'yxatni yuborib bo'lmadi: {}\nNom yozib qidiring.", html_escape(&last_err)), None).await;
}
