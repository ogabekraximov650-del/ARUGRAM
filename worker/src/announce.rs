// ══════════════════════════════════════════════════════════════
//  YANGI QISM E'LONI — kanalga post
// ══════════════════════════════════════════════════════════════
//
// TALAB (foydalanuvchi): kanalga bazaga qo'shilgan HAR BIR yangi qism, faqat BIRINCHI sifati
// joylangach, post bo'lib tushsin: bo'lim rasmi, bo'lim nomi, "N-bo'lim M-qism" (film bo'lsa
// "N ta Film"), tagida "Tomosha qilish" tugmasi — u asosiy botga /start yuboradigan havola.
//
// Kanal ID: `tool/announce/channel.enc` (ENCODE_TOKEN bilan shifrlangan JSON) -> deployda secret
// `ANNOUNCE_CHANNEL`. Post asosiy bot nomidan (u kanalda ADMIN bo'lishi shart); bo'lmasa kodlash boti.
//
// Qism faqat BIR MARTA e'lon qilinadi (`announced` jadvali). Chaqiriladigan joylar:
//   * `/api/encode/quality` — qismning BIRINCHI sifati yozilganda (avto-kodlash);
//   * `POST /api/epizods` — qism darhol fayl bilan qo'shilganda (admin).
//
// MUQOVA: bo'lim rasmi Telegram'da SHIFRLANGAN (AES-128-CTR), shu sabab uni ochish kerak. Bu
// "worker orqali fayl baytlari o'tmaydi" qoidasidan YAGONA ISTISNO: faqat kichik muqova rasmi, har bir
// bo'lim uchun BIR MARTA (keyin Telegram `file_id` si `announce_cover` da eslab qolinadi).

use super::*;
use aes::Aes128;
use ctr::cipher::{KeyIvInit, StreamCipher};

pub(crate) const DDL: [&str; 3] = [
    "CREATE TABLE IF NOT EXISTS announced (
        anime_id INTEGER, season_id INTEGER, epizod_id INTEGER, at INTEGER,
        PRIMARY KEY (anime_id, season_id, epizod_id)
    )",
    // photo_name — bo'lim rasmining fayl nomi (rasm almashsa yangidan tayyorlanadi).
    "CREATE TABLE IF NOT EXISTS announce_cover (
        photo_name TEXT PRIMARY KEY, file_id TEXT NOT NULL
    )",
    // Qismning qisqa (taxminan 8 soniyalik, ovozsiz) lavhasi: asosiy botning Telegram `animation` `file_id` si (anime kartasida rasm o'rniga).
    "CREATE TABLE IF NOT EXISTS ep_preview (
        anime_id INTEGER NOT NULL, season_id INTEGER NOT NULL, epizod_id INTEGER NOT NULL,
        file_id TEXT NOT NULL, at INTEGER,
        PRIMARY KEY (anime_id, season_id, epizod_id)
    )",
];

/// Lavha fayli hajmi chegarasi (kodlovchi ~1–3 MB qiladi).
const PREVIEW_MAX: usize = 8 * 1024 * 1024;

/// Qismning lavhasi (mp4, ovozsiz) asosiy bot orqali kanalga ANIMATSIYA qilib yuklanadi, `file_id` olinadi, xabar o'chiriladi.
/// `file_id` asosiy botga tegishli — anime kartasini ham shu bot yuboradi (`watch_card`). Fayl `tool/frames/frames.py` dan keladi.
pub(crate) async fn store_preview(env: &Env, a: i64, s: i64, e: i64, bytes: &[u8]) -> std::result::Result<(), String> {
    if bytes.len() < 1000 || bytes.len() > PREVIEW_MAX {
        return Err(format!("lavha hajmi noto'g'ri: {} bayt", bytes.len()));
    }
    let ch = channel(env);
    if ch == 0 {
        return Err("e'lon kanali sozlanmagan".into());
    }
    let sent = upload_animation(env, ch, bytes).await?;
    let r = &sent["result"];
    let fid = r["animation"]["file_id"].as_str()
        .or_else(|| r["video"]["file_id"].as_str())
        .or_else(|| r["document"]["file_id"].as_str())
        .ok_or("yuklangan lavhaning file_id si yo'q")?.to_string();
    if let Some(m) = r["message_id"].as_i64() {
        let _ = tg_api(env, "deleteMessage", json!({"chat_id": ch, "message_id": m})).await;
    }
    turso_exec(env,
        "INSERT INTO ep_preview (anime_id, season_id, epizod_id, file_id, at) VALUES (?,?,?,?,?)
         ON CONFLICT(anime_id, season_id, epizod_id) DO UPDATE SET file_id=excluded.file_id, at=excluded.at",
        vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e), TursoArg::text(&fid), TursoArg::int(now_ms())]).await
        .map_err(|e| e.to_string())?;
    Ok(())
}

async fn preview_file_id(env: &Env, a: i64, s: i64, e: i64) -> Option<String> {
    turso_exec(env, "SELECT file_id FROM ep_preview WHERE anime_id=? AND season_id=? AND epizod_id=?",
        vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e)]).await.ok()
        .and_then(|r| first_row(&r)).and_then(|r| r["file_id"].as_str().map(String::from)).filter(|f| !f.is_empty())
}

/// `sendAnimation` (multipart) — asosiy bot bilan.
async fn upload_animation(env: &Env, ch: i64, bytes: &[u8]) -> std::result::Result<Value, String> {
    let token = tg_secret(env, "TELEGRAM_BOT_TOKEN");
    let fd = web_sys::FormData::new().map_err(|_| "FormData".to_string())?;
    fd.append_with_str("chat_id", &ch.to_string()).map_err(|_| "FormData".to_string())?;
    fd.append_with_str("disable_notification", "true").map_err(|_| "FormData".to_string())?;
    let arr = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&arr);
    let blob = web_sys::Blob::new_with_u8_array_sequence(&parts).map_err(|_| "Blob".to_string())?;
    fd.append_with_blob_and_filename("animation", &blob, "preview.mp4").map_err(|_| "FormData".to_string())?;
    let req = Request::new_with_init(
        &format!("https://api.telegram.org/bot{token}/sendAnimation"),
        RequestInit::new().with_method(Method::Post).with_body(Some(fd.into())),
    ).map_err(|e| e.to_string())?;
    let mut r = Fetch::Request(req).send().await.map_err(|e| e.to_string())?;
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    if v["ok"] != json!(true) {
        return Err(format!("sendAnimation: {}", v["description"].as_str().unwrap_or("noma'lum")));
    }
    Ok(v)
}

/// Cho'ntakdagi muqova hajmi chegarasi (Bot API `getFile` — 20 MB, muqova esa kichik bo'ladi).
const COVER_MAX: usize = 8 * 1024 * 1024;
/// Kadrlar albomi (shifrlangan butun oqim) chegarasi: Bot API `getFile` 20 MB dan oshirmaydi.
const FRAMES_MAX: usize = 18 * 1024 * 1024;
/// Telegram albomi: 2..=10 ta rasm.
const FRAMES_MAX_N: usize = 10;

fn channel(env: &Env) -> i64 {
    serde_json::from_str::<Value>(&tg_secret(env, "ANNOUNCE_CHANNEL")).ok()
        .and_then(|v| v["channel_id"].as_i64().or_else(|| v["channel_id"].as_str().and_then(|s| s.trim().parse().ok())))
        .unwrap_or(0)
}

/// Avtomatik kanal e'loni yoqilganmi (foydalanuvchi talabi bilan o'chirilgan).
const AUTO_POST: bool = false;

/// Qism endi ko'rinadi (birinchi sifat joylandi) — kanalga e'lon. Xato bo'lsa admin'ga xabar.
pub(crate) async fn episode_ready(env: &Env, a: i64, s: i64, e: i64) {
    // Foydalanuvchi talabi (2026-11-22): avtomatik e'lon O'CHIRILGAN — postni admin qo'lda (ilova/veb) joylaydi (`repost`).
    if !AUTO_POST {
        return;
    }
    let ch = channel(env);
    if ch == 0 {
        return;
    }
    // Bir marta: atomik belgi.
    let claim = turso_exec(env,
        "INSERT INTO announced (anime_id, season_id, epizod_id, at) VALUES (?,?,?,?)
         ON CONFLICT DO NOTHING RETURNING at",
        vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e), TursoArg::int(now_ms())]).await;
    if !claim.ok().and_then(|r| first_row(&r)).is_some() {
        return;
    }
    if let Err(why) = post(env, ch, a, s, e).await {
        // Keyingi urinish uchun belgi olib tashlanadi; admin ogohlantiriladi.
        let _ = turso_exec(env, "DELETE FROM announced WHERE anime_id=? AND season_id=? AND epizod_id=?",
            vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e)]).await;
        tg_send(env, ADMIN_TELEGRAM_ID, &format!(
            "\u{26A0}\u{FE0F} Yangi qism e'lon qilinmadi ({a}/{s}/{e}): <code>{}</code>\n\
             Asosiy bot e'lon kanalida (<code>{ch}</code>) admin ekanini tekshiring.", html_escape(&why))).await;
    }
}

/// Admin tugmasi: qismni kanalga QO'LDA qayta joylash (avval e'lon qilingan bo'lsa ham).
pub(crate) async fn repost(env: &Env, a: i64, s: i64, e: i64) -> std::result::Result<(), String> {
    let ch = channel(env);
    if ch == 0 {
        return Err("e'lon kanali sozlanmagan".into());
    }
    post(env, ch, a, s, e).await?;
    let _ = turso_exec(env,
        "INSERT INTO announced (anime_id, season_id, epizod_id, at) VALUES (?,?,?,?)
         ON CONFLICT DO NOTHING",
        vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e), TursoArg::int(now_ms())]).await;
    Ok(())
}

/// Qismi: "N-bo'lim M-qism" yoki film bo'lsa "Film" ("N ta Film" — bo'limda bir nechta bo'lsa).
fn episode_text(season: &Value, ep_number: i64) -> String {
    if season["turi"].as_str().unwrap_or("").trim().eq_ignore_ascii_case("film") {
        let n = jint(season, "epizod_count");
        return if n > 1 { format!("{n} ta Film") } else { "Film".to_string() };
    }
    format!("{}-bo'lim {ep_number}-qism", jint(season, "bolim_id").max(1))
}

/// Kanal posti matni (foydalanuvchi namunasi):
///   <anime nomi>
///   <N-bo'lim M-qism> Joylandi  (film bo'lsa: Film Joylandi)
///   <tarjimon>
fn caption(season: &Value, ep_number: i64) -> String {
    caption_lines(season, ep_number).iter().map(|l| html_escape(l)).collect::<Vec<_>>().join("\n")
}

/// Post matni qatorlari (HTML'siz oddiy matn): rich message'da har qator alohida paragraf bo'ladi. `caption` bilan bir xil mazmun.
fn caption_lines(season: &Value, ep_number: i64) -> Vec<String> {
    let mut out = vec![
        season["nomi"].as_str().unwrap_or("").trim().to_string(),
        format!("{} Joylandi", episode_text(season, ep_number)),
    ];
    let tarjimon = season["tarjimon"].as_str().unwrap_or("").trim();
    if !tarjimon.is_empty() {
        out.push(tarjimon.to_string());
    }
    out
}

/// Post matni va "Tomosha qilish" tugmasi (muqovali ham, kadrlar kollajli ham bir xil).
async fn compose(env: &Env, a: i64, s: i64, e: i64) -> std::result::Result<(Value, String, Value), String> {
    let season = turso_exec(env,
        "SELECT s.nomi, s.photo_url, s.bolim_id, s.turi, s.epizod_count,
                COALESCE(NULLIF((SELECT t.name FROM translator_db t JOIN anime_db an ON an.translator_id = t.id WHERE an.id = s.anime_id), ''), s.tarjimon) AS tarjimon
           FROM season_db s WHERE s.anime_id=? AND s.season_id=?",
        vec![TursoArg::int(a), TursoArg::int(s)]).await.map_err(|e| e.to_string())?;
    let season = first_row(&season).ok_or("bo'lim topilmadi")?;
    let num = turso_exec(env, "SELECT epizod_number FROM epizod_db WHERE anime_id=? AND season_id=? AND epizod_id=?",
        vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e)]).await.ok()
        .and_then(|r| first_row(&r)).map(|r| jint(&r, "epizod_number")).unwrap_or(0);
    let text = caption(&season, num);
    let bot = bot_username(env).await;
    if bot.is_empty() {
        return Err("asosiy bot nomi olinmadi".into());
    }
    // "Tomosha qilish" — asosiy botga /start (Mini App tugmasi bilan javob beradi).
    let markup = json!({"inline_keyboard": [[{
        "text": "Tomosha qilish",
        "url": format!("https://t.me/{bot}?start={a}_{s}_{e}"),
        "style": "primary",
    }]]});
    Ok((season, text, markup))
}

/// Post matni qatorlari (qism raqami bazadan).
async fn lines_of(env: &Env, season: &Value, a: i64, s: i64, e: i64) -> Vec<String> {
    let num = turso_exec(env, "SELECT epizod_number FROM epizod_db WHERE anime_id=? AND season_id=? AND epizod_id=?",
        vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e)]).await.ok()
        .and_then(|r| first_row(&r)).map(|r| jint(&r, "epizod_number")).unwrap_or(0);
    caption_lines(season, num)
}

/// Ochilgan oqimdan kadrlarni ajratadi: har kadr oldidan 4 bayt (big-endian) uzunlik (`tool/encode/run.py::pack_frames`). Eski (kollaj) nusxalar — bitta
/// JPEG (to'g'ridan-to'g'ri `FF D8` bilan boshlanadi) — bitta kadr deb olinadi.
fn split_frames(plain: &[u8]) -> std::result::Result<Vec<Vec<u8>>, String> {
    if plain.len() >= 2 && plain[0] == 0xFF && plain[1] == 0xD8 {
        return Ok(vec![plain.to_vec()]);
    }
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut pos = 0usize;
    while pos < plain.len() {
        if pos + 4 > plain.len() {
            return Err("kadrlar oqimi buzuq".into());
        }
        let n = u32::from_be_bytes([plain[pos], plain[pos + 1], plain[pos + 2], plain[pos + 3]]) as usize;
        pos += 4;
        if n < 3 || pos + n > plain.len() || plain[pos] != 0xFF || plain[pos + 1] != 0xD8 {
            return Err("kadr JPEG emas yoki shifr ochilmadi (kalit mos emas)".into());
        }
        out.push(plain[pos..pos + n].to_vec());
        pos += n;
        if out.len() > FRAMES_MAX_N {
            return Err("kadrlar 10 tadan ko'p".into());
        }
    }
    if out.is_empty() {
        return Err("kadrlar yo'q".into());
    }
    Ok(out)
}

/// UZ: 1080p (eng yuqori sifat) kodlash tugagach Actions olgan KADRLAR (2..10 ta, to'liq o'lchamli 16:9 JPEG; videoning 20%..80% oralig'idan) ALBOM
///     qilib afisha O'RNIGA asosiy post bo'ladi. Kadrlar Actions'dan bitta SHIFRLANGAN oqim (AES-128-CTR, kalit alohida) bo'lib keladi: u saqlash
///     kanaliga shifrlangan hujjat sifatida joylanadi (`file_id` va kalit qism qatoriga yoziladi), post uchun worker xotirada ochib albom qilib
///     yuboradi, albom tagidan matn + "Tomosha qilish" tugmali alohida xabar (Telegram albomga tugma qo'yishga ruxsat bermaydi) chiqadi.
///     Post bir marta (`announced`); allaqachon e'lon qilingan bo'lsa `Ok(false)`.
///     EN: the frames arrive as one encrypted stream, are stored as one encrypted document, and are posted as an album + a caption message with the button.
pub(crate) async fn collage_post(env: &Env, a: i64, s: i64, e: i64, sealed: &[u8], key_hex: &str) -> std::result::Result<bool, String> {
    let ch = channel(env);
    if ch == 0 {
        return Err("e'lon kanali sozlanmagan".into());
    }
    if sealed.len() < 2000 || sealed.len() > FRAMES_MAX {
        return Err("kadrlar hajmi noto'g'ri".into());
    }
    let key = hex_key(key_hex.trim()).ok_or("kadrlar kaliti noto'g'ri")?;
    let frames = split_frames(&decrypt(sealed, &key))?;
    // Shifrlangan nusxa avval saqlash kanaliga; xato bo'lsa e'lon baribir chiqadi (keyingi safar afisha bilan).
    match store_collage(env, a, s, e, sealed, key_hex.trim()).await {
        Err(why) => console_log!("kadrlar saqlanmadi ({a}/{s}/{e}): {why}"),
        Ok(_) => {
            // Kodlash botiga xabar ("Kodlash tugadi" kabi): kadrlar tayyor.
            let num = turso_exec(env, "SELECT epizod_number FROM epizod_db WHERE anime_id=? AND season_id=? AND epizod_id=?",
                vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e)]).await.ok()
                .and_then(|r| first_row(&r)).map(|r| jint(&r, "epizod_number")).unwrap_or(0);
            let (an, sn) = encbot_titles(env, a, s).await.unwrap_or_else(|| (format!("anime #{a}"), format!("bo'lim #{s}")));
            encode_notify(env, &format!(
                "\u{1F5BC} Kadrlar tayyor: <b>{}</b>, {}, {num}-qism.\nKadrlar: {} ta ({} KB).",
                html_escape(&an), html_escape(&sn), frames.len(), frames.iter().map(|f| f.len()).sum::<usize>() / 1024)).await;
        }
    }
    if !AUTO_POST {
        return Ok(false); // kadrlar saqlandi; post qo'lda (`repost`) joylanadi
    }
    let claim = turso_exec(env,
        "INSERT INTO announced (anime_id, season_id, epizod_id, at) VALUES (?,?,?,?)
         ON CONFLICT DO NOTHING RETURNING at",
        vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e), TursoArg::int(now_ms())]).await;
    if !claim.ok().and_then(|r| first_row(&r)).is_some() {
        return Ok(false);
    }
    let sent = async {
        let (season, text, markup) = compose(env, a, s, e).await.map_err(|e| (false, e))?;
        post_frames(env, ch, &frames, &lines_of(env, &season, a, s, e).await, &text, &markup).await
    }.await;
    if let Err((album_sent, why)) = sent {
        // Albom allaqachon chiqqan bo'lsa belgi QOLADI (qayta urinishda albom ikki marta chiqmasin).
        if !album_sent {
            let _ = turso_exec(env, "DELETE FROM announced WHERE anime_id=? AND season_id=? AND epizod_id=?",
                vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e)]).await;
        }
        // Admin ko'rsin: kollaj posti chiqmadi (avval faqat kodlovchi logida ko'rinardi).
        tg_send(env, ADMIN_TELEGRAM_ID, &format!(
            "\u{26A0}\u{FE0F} Kadrlar posti chiqmadi ({a}/{s}/{e}): <code>{}</code>", html_escape(&why))).await;
        return Err(why);
    }
    Ok(true)
}

/// AES-128-CTR (hisoblagich 0): shifrlash va ochish bir xil amal.
fn decrypt(sealed: &[u8], key: &[u8; 16]) -> Vec<u8> {
    let mut out = sealed.to_vec();
    let mut c = ctr::Ctr128BE::<Aes128>::new(key.into(), &[0u8; 16].into());
    c.apply_keystream(&mut out);
    out
}

/// Kadrlarni kanalga joylaydi: 2..10 ta bo'lsa — albom (`sendMediaGroup`) va uning tagida matn + tugma xabari; bitta (eski kollaj) bo'lsa —
/// matn+tugmali bitta rasm. Xato: `(albom_chiqdimi, sabab)`.
async fn post_frames(env: &Env, ch: i64, frames: &[Vec<u8>], lines: &[String], text: &str, markup: &Value) -> std::result::Result<(), (bool, String)> {
    if frames.len() == 1 {
        return upload_photo_post(env, ch, &frames[0], text, markup).await.map(|_| ()).map_err(|e| (false, e));
    }
    // Eng yaxshisi: BITTA rich message — rasmlar (slideshow), matn, tugma (Bot API 10.x). Ishlamasa (eski API, xato) — albom + alohida xabar.
    let url = markup["inline_keyboard"][0][0]["url"].as_str().unwrap_or("").to_string();
    if !url.is_empty() {
        match upload_rich(env, ch, frames, lines, &url).await {
            Ok(_) => return Ok(()),
            Err(why) => console_log!("rich message chiqmadi, albomga o'tildi: {why}"),
        }
    }
    upload_album(env, ch, frames).await.map_err(|e| (false, e))?;
    send(env, "sendMessage", json!({"chat_id": ch, "text": text, "parse_mode": "HTML",
        "disable_web_page_preview": true, "reply_markup": markup})).await
        .map(|_| ()).map_err(|e| (true, format!("albom joylandi, lekin matn/tugma xabari yuborilmadi: {e}")))
}

/// `sendRichMessage` (Bot API 10.x, multipart): BITTA xabar — kadrlar slideshow (surib ko'riladi), ostida matn qatorlari, undan keyin tugma.
/// Rasmlar `attach://f<i>` bilan. Asosiy bot, bo'lmasa kodlash boti.
async fn upload_rich(env: &Env, ch: i64, frames: &[Vec<u8>], lines: &[String], url: &str) -> std::result::Result<Value, String> {
    let mut blocks: Vec<Value> = vec![json!({"type": "slideshow", "blocks": (0..frames.len()).map(|i|
        json!({"type": "photo", "photo": {"type": "photo", "media": format!("attach://f{i}")}})).collect::<Vec<_>>()})];
    for l in lines {
        blocks.push(json!({"type": "paragraph", "text": l}));
    }
    blocks.push(json!({"type": "buttons", "buttons": [{"text": "Tomosha qilish", "url": url, "style": "primary"}]}));
    let rich = json!({"blocks": blocks}).to_string();
    let mut last = String::new();
    for token in [tg_secret(env, "TELEGRAM_BOT_TOKEN"), encbot_token(env)] {
        if token.is_empty() {
            continue;
        }
        let fd = web_sys::FormData::new().map_err(|_| "FormData".to_string())?;
        fd.append_with_str("chat_id", &ch.to_string()).map_err(|_| "FormData".to_string())?;
        fd.append_with_str("rich_message", &rich).map_err(|_| "FormData".to_string())?;
        for (i, f) in frames.iter().enumerate() {
            let arr = js_sys::Uint8Array::from(f.as_slice());
            let parts = js_sys::Array::new();
            parts.push(&arr);
            let blob = web_sys::Blob::new_with_u8_array_sequence(&parts).map_err(|_| "Blob".to_string())?;
            fd.append_with_blob_and_filename(&format!("f{i}"), &blob, &format!("frame{i}.jpg")).map_err(|_| "FormData".to_string())?;
        }
        let req = Request::new_with_init(
            &format!("https://api.telegram.org/bot{token}/sendRichMessage"),
            RequestInit::new().with_method(Method::Post).with_body(Some(fd.into())),
        ).map_err(|e| e.to_string())?;
        let mut r = Fetch::Request(req).send().await.map_err(|e| e.to_string())?;
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        if v["ok"] == json!(true) {
            return Ok(v);
        }
        last = format!("sendRichMessage: {}", v["description"].as_str().unwrap_or("noma'lum"));
    }
    Err(if last.is_empty() { "bot tokeni yo'q".into() } else { last })
}

/// `sendMediaGroup` (multipart): kadrlar bitta albom (asosiy bot; bo'lmasa kodlash boti). Telegram albomni suriladigan post qilib ko'rsatadi.
async fn upload_album(env: &Env, ch: i64, frames: &[Vec<u8>]) -> std::result::Result<Value, String> {
    let mut last = String::new();
    for token in [tg_secret(env, "TELEGRAM_BOT_TOKEN"), encbot_token(env)] {
        if token.is_empty() {
            continue;
        }
        let fd = web_sys::FormData::new().map_err(|_| "FormData".to_string())?;
        fd.append_with_str("chat_id", &ch.to_string()).map_err(|_| "FormData".to_string())?;
        let media: Vec<Value> = (0..frames.len()).map(|i| json!({"type": "photo", "media": format!("attach://f{i}")})).collect();
        fd.append_with_str("media", &Value::Array(media).to_string()).map_err(|_| "FormData".to_string())?;
        for (i, f) in frames.iter().enumerate() {
            let arr = js_sys::Uint8Array::from(f.as_slice());
            let parts = js_sys::Array::new();
            parts.push(&arr);
            let blob = web_sys::Blob::new_with_u8_array_sequence(&parts).map_err(|_| "Blob".to_string())?;
            fd.append_with_blob_and_filename(&format!("f{i}"), &blob, &format!("frame{i}.jpg")).map_err(|_| "FormData".to_string())?;
        }
        let req = Request::new_with_init(
            &format!("https://api.telegram.org/bot{token}/sendMediaGroup"),
            RequestInit::new().with_method(Method::Post).with_body(Some(fd.into())),
        ).map_err(|e| e.to_string())?;
        let mut r = Fetch::Request(req).send().await.map_err(|e| e.to_string())?;
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        if v["ok"] == json!(true) {
            return Ok(v);
        }
        last = format!("sendMediaGroup: {}", v["description"].as_str().unwrap_or("noma'lum"));
    }
    Err(if last.is_empty() { "bot tokeni yo'q".into() } else { last })
}

/// Shifrlangan kadrlar oqimini saqlash kanaliga HUJJAT qilib joylaydi; `file_id`, xabar raqami va kalit qism qatoriga yoziladi.
async fn store_collage(env: &Env, a: i64, s: i64, e: i64, sealed: &[u8], key_hex: &str) -> std::result::Result<String, String> {
    let store = tg_channel_id(env);
    if store == 0 {
        return Err("saqlash kanali sozlanmagan".into());
    }
    let sent = upload_document(env, store, sealed, &format!("collage_{a}_{s}_{e}.bin")).await?;
    let fid = sent["result"]["document"]["file_id"].as_str().ok_or("yuklangan hujjat file_id si yo'q")?.to_string();
    let msg = sent["result"]["message_id"].as_i64().unwrap_or(0);
    // Eski nusxa xabari (qism qayta kodlangan bo'lsa) saqlash kanalidan o'chadi.
    if let Some(old) = turso_exec(env, "SELECT collage_msg FROM epizod_db WHERE anime_id=? AND season_id=? AND epizod_id=?",
        vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e)]).await.ok().and_then(|r| first_row(&r)) {
        let m = jint(&old, "collage_msg");
        if m > 0 && m != msg {
            let _ = tg_api(env, "deleteMessage", json!({"chat_id": store, "message_id": m})).await;
        }
    }
    // Qism o'chganda nusxa ham tozalansin: xabar `tg_files` da ham (`collage_<a>_<s>_<e>.bin`).
    let _ = turso_exec(env,
        "INSERT INTO tg_files (file_name, msg_id, file_key) VALUES (?, ?, '')
         ON CONFLICT(file_name) DO UPDATE SET msg_id=excluded.msg_id",
        vec![TursoArg::text(&format!("collage_{a}_{s}_{e}.bin")), TursoArg::int(msg)]).await;
    turso_exec(env, "UPDATE epizod_db SET collage_file_id=?, collage_msg=?, collage_key=? WHERE anime_id=? AND season_id=? AND epizod_id=?",
        vec![TursoArg::text(&fid), TursoArg::int(msg), TursoArg::text(key_hex), TursoArg::int(a), TursoArg::int(s), TursoArg::int(e)]).await
        .map_err(|e| e.to_string())?;
    Ok(fid)
}

/// Qism uchun saqlangan kadrlar: `file_id` bo'yicha shifrlangan hujjat yuklab olinadi va xotirada ochiladi. `None` — yo'q yoki olinmadi.
async fn stored_collage(env: &Env, a: i64, s: i64, e: i64) -> Option<Vec<Vec<u8>>> {
    let row = turso_exec(env, "SELECT collage_file_id, collage_key FROM epizod_db WHERE anime_id=? AND season_id=? AND epizod_id=?",
        vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e)]).await.ok().and_then(|r| first_row(&r))?;
    let fid = row["collage_file_id"].as_str().filter(|x| !x.is_empty())?.to_string();
    let key = hex_key(row["collage_key"].as_str().unwrap_or("").trim())?;
    let info = tg_api(env, "getFile", json!({"file_id": fid})).await.ok()?;
    let path = info["file_path"].as_str()?.to_string();
    let token = tg_secret(env, "TELEGRAM_BOT_TOKEN");
    let mut resp = Fetch::Url(format!("https://api.telegram.org/file/bot{token}/{path}").parse().ok()?).send().await.ok()?;
    let bytes = resp.bytes().await.ok()?;
    if bytes.len() < 2000 || bytes.len() > FRAMES_MAX {
        return None;
    }
    split_frames(&decrypt(&bytes, &key)).ok()
}

async fn post(env: &Env, ch: i64, a: i64, s: i64, e: i64) -> std::result::Result<(), String> {
    let (season, text, markup) = compose(env, a, s, e).await?;
    // Qism uchun kadrlar saqlangan bo'lsa (shifrlangan hujjat, `epizod_db.collage_file_id`) — worker shifrdan yechib, afisha O'RNIGA albom qiladi.
    if let Some(frames) = stored_collage(env, a, s, e).await {
        match post_frames(env, ch, &frames, &lines_of(env, &season, a, s, e).await, &text, &markup).await {
            Ok(()) => return Ok(()),
            // Albom chiqib, faqat matn yuborilmagan — afisha ikkinchi marta joylanmasin.
            Err((true, why)) => return Err(why),
            Err((false, _)) => {}
        }
    }
    let photo = bare_name(season["photo_url"].as_str().unwrap_or(""));
    let file_id = if photo.is_empty() { None } else { cover_file_id(env, &photo, ch).await.ok() };
    // Muqova bor — rasm bilan; yo'q yoki olinmasa — faqat matn (e'lon baribir chiqadi).
    let sent = match &file_id {
        Some(fid) => send(env, "sendPhoto", json!({"chat_id": ch, "photo": fid, "caption": text,
            "parse_mode": "HTML", "reply_markup": markup})).await,
        None => send(env, "sendMessage", json!({"chat_id": ch, "text": text, "parse_mode": "HTML",
            "disable_web_page_preview": true, "reply_markup": markup})).await,
    };
    sent.map(|_| ())
}

/// Asosiy bot, bo'lmasa kodlash boti.
async fn send(env: &Env, method: &str, body: Value) -> std::result::Result<Value, String> {
    match tg_api(env, method, body.clone()).await {
        Ok(v) => Ok(v),
        Err(first) => match encbot_api(env, method, body).await {
            Ok(v) => Ok(v),
            Err(_) => Err(first.to_string()),
        },
    }
}

fn hex_key(h: &str) -> Option<[u8; 16]> {
    if h.len() != 32 { return None; }
    let mut out = [0u8; 16];
    for i in 0..16 {
        out[i] = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Muqovaning OCHILGAN baytlari. Avval YANGI tizim (`vd_queue`: shifrlangan bitta bo'lak, Bot API `getFile`), topilmasa eski saqlash kanali
/// (`tg_files`: xabarni uzatib `file_id` olinadi). Yangi rasmlar (admin yuklagan, baza noldan boshlangach) faqat `vd` da — ilgari bu yerda
/// faqat eski yo'l bor edi, shu sabab e'lon rasmsiz (faqat matn) chiqardi.
async fn cover_bytes(env: &Env, photo: &str) -> std::result::Result<Vec<u8>, String> {
    if vd::ensure(env).await.is_ok() {
        if let Some(m) = vd::meta_one(env, photo).await {
            let size = jint(&m, "size").max(0) as u64;
            let first = m["chunk_ids"].as_str().unwrap_or("").split(',').next().unwrap_or("").trim().to_string();
            if m["state"].as_str() == Some("ready") && size > 0 && size as usize <= COVER_MAX && !first.is_empty() {
                let key = hex_key(m["key"].as_str().unwrap_or("").trim()).ok_or("rasm kaliti yo'q")?;
                let mut bytes = vd::chunk_bytes(env, &first, size).await.map_err(|e| e.to_string())?;
                // AES-128-CTR (hisoblagich 0) — `vd::store_small` bilan bir xil.
                let mut c = ctr::Ctr128BE::<Aes128>::new(&key.into(), &[0u8; 16].into());
                c.apply_keystream(&mut bytes);
                return Ok(bytes);
            }
            // Rasm yangi tizimda bor, lekin hali Telegram'ga saqlanmagan (1-2 daqiqa) — eski yo'l sinab ko'riladi.
        }
    }
    let row = turso_exec(env, "SELECT msg_id, file_key FROM tg_files WHERE file_name=?",
        vec![TursoArg::text(photo)]).await.map_err(|e| e.to_string())?;
    let row = first_row(&row).ok_or("rasm saqlash kanalida topilmadi")?;
    let msg_id = jint(&row, "msg_id");
    let key = hex_key(row["file_key"].as_str().unwrap_or("").trim()).ok_or("rasm kaliti yo'q")?;
    let store = tg_channel_id(env);
    if store == 0 || msg_id <= 0 {
        return Err("saqlash kanali sozlanmagan".into());
    }
    // Hujjatning `file_id` si: xabarni adminga uzatib (forward) olinadi va darhol o'chiriladi.
    let fwd = tg_api(env, "forwardMessage", json!({
        "chat_id": ADMIN_TELEGRAM_ID, "from_chat_id": store, "message_id": msg_id, "disable_notification": true,
    })).await.map_err(|e| e.to_string())?;
    if let Some(m) = fwd["message_id"].as_i64() {
        let _ = tg_api(env, "deleteMessage", json!({"chat_id": ADMIN_TELEGRAM_ID, "message_id": m})).await;
    }
    let fid = fwd["document"]["file_id"].as_str().ok_or("hujjat file_id si yo'q")?.to_string();
    let info = tg_api(env, "getFile", json!({"file_id": fid})).await.map_err(|e| e.to_string())?;
    let path = info["file_path"].as_str().ok_or("file_path yo'q")?.to_string();
    let token = tg_secret(env, "TELEGRAM_BOT_TOKEN");
    let mut resp = Fetch::Url(format!("https://api.telegram.org/file/bot{token}/{path}").parse()
        .map_err(|_| "manzil xato".to_string())?).send().await.map_err(|e| e.to_string())?;
    let mut bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    if bytes.is_empty() || bytes.len() > COVER_MAX {
        return Err("rasm hajmi noto'g'ri".into());
    }
    // AES-128-CTR (boshlang'ich hisoblagich 0) — yuklashdagi (`telegram.rs`) bilan bir xil.
    let mut c = ctr::Ctr128BE::<Aes128>::new(&key.into(), &[0u8; 16].into());
    c.apply_keystream(&mut bytes);
    Ok(bytes)
}

/// Bo'lim rasmi uchun Telegram `file_id` (ochilgan nusxa): keshdan, yo'q bo'lsa — saqlash kanalidan
/// olinadi, ochiladi va e'lon kanaliga yuklanib `file_id` eslab qolinadi (rasm shu bilan chiqadi).
async fn cover_file_id(env: &Env, photo: &str, ch: i64) -> std::result::Result<String, String> {
    if let Some(r) = turso_exec(env, "SELECT file_id FROM announce_cover WHERE photo_name=?",
        vec![TursoArg::text(photo)]).await.ok().and_then(|r| first_row(&r)) {
        if let Some(f) = r["file_id"].as_str().filter(|f| !f.is_empty()) {
            return Ok(f.to_string());
        }
    }
    let bytes = cover_bytes(env, photo).await?;

    // E'lon kanaliga rasm sifatida yuklaymiz, `file_id` ni olamiz, xabarni o'chiramiz.
    let sent = upload_photo(env, ch, &bytes).await?;
    let new_id = sent["result"]["photo"].as_array()
        .and_then(|a| a.last()).and_then(|p| p["file_id"].as_str())
        .ok_or("yuklangan rasm file_id si yo'q")?.to_string();
    if let Some(m) = sent["result"]["message_id"].as_i64() {
        let _ = tg_api(env, "deleteMessage", json!({"chat_id": ch, "message_id": m})).await;
    }
    let _ = turso_exec(env,
        "INSERT INTO announce_cover (photo_name, file_id) VALUES (?,?)
         ON CONFLICT(photo_name) DO UPDATE SET file_id=excluded.file_id",
        vec![TursoArg::text(photo), TursoArg::text(&new_id)]).await;
    Ok(new_id)
}

/// `sendPhoto` (multipart) — asosiy bot bilan.
async fn upload_photo(env: &Env, ch: i64, bytes: &[u8]) -> std::result::Result<Value, String> {
    let token = tg_secret(env, "TELEGRAM_BOT_TOKEN");
    let fd = web_sys::FormData::new().map_err(|_| "FormData".to_string())?;
    fd.append_with_str("chat_id", &ch.to_string()).map_err(|_| "FormData".to_string())?;
    fd.append_with_str("disable_notification", "true").map_err(|_| "FormData".to_string())?;
    let arr = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&arr);
    let blob = web_sys::Blob::new_with_u8_array_sequence(&parts).map_err(|_| "Blob".to_string())?;
    fd.append_with_blob_and_filename("photo", &blob, "cover.jpg").map_err(|_| "FormData".to_string())?;
    let req = Request::new_with_init(
        &format!("https://api.telegram.org/bot{token}/sendPhoto"),
        RequestInit::new().with_method(Method::Post).with_body(Some(fd.into())),
    ).map_err(|e| e.to_string())?;
    let mut r = Fetch::Request(req).send().await.map_err(|e| e.to_string())?;
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    if v["ok"] != json!(true) {
        return Err(format!("sendPhoto: {}", v["description"].as_str().unwrap_or("noma'lum")));
    }
    Ok(v)
}

/// SINOV (faqat `/api/encode/uptest`): `bytes` saqlash kanaliga HUJJAT qilib yuboriladi va darhol o'chiriladi; qaytadi: Telegram'ga yuborish millisekundlari.
pub(crate) async fn upload_speed_probe(env: &Env, bytes: &[u8]) -> std::result::Result<i64, String> {
    let store = tg_channel_id(env);
    if store == 0 {
        return Err("saqlash kanali sozlanmagan".into());
    }
    let t0 = now_ms();
    let sent = upload_document(env, store, bytes, "uptest.bin").await?;
    let ms = now_ms() - t0;
    if let Some(m) = sent["result"]["message_id"].as_i64() {
        let _ = tg_api(env, "deleteMessage", json!({"chat_id": store, "message_id": m})).await;
    }
    Ok(ms)
}

/// `sendDocument` (multipart) — asosiy bot bilan (shifrlangan kollaj saqlash kanaliga).
async fn upload_document(env: &Env, ch: i64, bytes: &[u8], name: &str) -> std::result::Result<Value, String> {
    let token = tg_secret(env, "TELEGRAM_BOT_TOKEN");
    let fd = web_sys::FormData::new().map_err(|_| "FormData".to_string())?;
    fd.append_with_str("chat_id", &ch.to_string()).map_err(|_| "FormData".to_string())?;
    fd.append_with_str("disable_notification", "true").map_err(|_| "FormData".to_string())?;
    let arr = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&arr);
    let blob = web_sys::Blob::new_with_u8_array_sequence(&parts).map_err(|_| "Blob".to_string())?;
    fd.append_with_blob_and_filename("document", &blob, name).map_err(|_| "FormData".to_string())?;
    let req = Request::new_with_init(
        &format!("https://api.telegram.org/bot{token}/sendDocument"),
        RequestInit::new().with_method(Method::Post).with_body(Some(fd.into())),
    ).map_err(|e| e.to_string())?;
    let mut r = Fetch::Request(req).send().await.map_err(|e| e.to_string())?;
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    if v["ok"] != json!(true) {
        return Err(format!("sendDocument: {}", v["description"].as_str().unwrap_or("noma'lum")));
    }
    Ok(v)
}

/// Matn + tugma bilan `sendPhoto` (multipart) — kollaj posti (asosiy bot; bo'lmasa kodlash boti).
async fn upload_photo_post(env: &Env, ch: i64, bytes: &[u8], caption: &str, markup: &Value) -> std::result::Result<Value, String> {
    let mut last = String::new();
    for token in [tg_secret(env, "TELEGRAM_BOT_TOKEN"), encbot_token(env)] {
        if token.is_empty() {
            continue;
        }
        let fd = web_sys::FormData::new().map_err(|_| "FormData".to_string())?;
        fd.append_with_str("chat_id", &ch.to_string()).map_err(|_| "FormData".to_string())?;
        fd.append_with_str("caption", caption).map_err(|_| "FormData".to_string())?;
        fd.append_with_str("parse_mode", "HTML").map_err(|_| "FormData".to_string())?;
        fd.append_with_str("reply_markup", &markup.to_string()).map_err(|_| "FormData".to_string())?;
        let arr = js_sys::Uint8Array::from(bytes);
        let parts = js_sys::Array::new();
        parts.push(&arr);
        let blob = web_sys::Blob::new_with_u8_array_sequence(&parts).map_err(|_| "Blob".to_string())?;
        fd.append_with_blob_and_filename("photo", &blob, "frames.jpg").map_err(|_| "FormData".to_string())?;
        let req = Request::new_with_init(
            &format!("https://api.telegram.org/bot{token}/sendPhoto"),
            RequestInit::new().with_method(Method::Post).with_body(Some(fd.into())),
        ).map_err(|e| e.to_string())?;
        let mut r = Fetch::Request(req).send().await.map_err(|e| e.to_string())?;
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        if v["ok"] == json!(true) {
            return Ok(v);
        }
        last = format!("sendPhoto: {}", v["description"].as_str().unwrap_or("noma'lum"));
    }
    Err(if last.is_empty() { "bot tokeni yo'q".into() } else { last })
}

/// `/start <anime>_<bo'lim>[_<qism>]` (e'londagi "Tomosha qilish"; faqat raqamlar) -> (anime, bo'lim, qism). Eski havolalar (`w<anime>_...`) ham ishlaydi.
/// UZ: `qism` — qismning bazadagi ID'si (`epizod_id`), qism RAQAMI emas. EN: the last number is the episode ID, not the episode number.
pub(crate) fn parse_watch(arg: &str) -> Option<(i64, i64, Option<i64>)> {
    let arg = arg.trim();
    let rest = arg.strip_prefix('w').unwrap_or(arg);
    let parts: Vec<&str> = rest.split('_').collect();
    if parts.len() < 2 || parts.len() > 3 || parts.iter().any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let n: Vec<i64> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    if n.len() != parts.len() { return None; }
    Some((n[0], n[1], n.get(2).copied()))
}

fn line(icon: &str, label: &str, value: &str) -> String {
    let v = value.trim();
    if v.is_empty() { String::new() } else { format!("{icon} <b>{label}:</b> {}\n", html_escape(v)) }
}

/// Botda ochiladigan karta: anime rasmi va TAVSIFDAN BOSHQA hamma ma'lumot (bo'lim nomi, nechta
/// bo'lim va qism, yili, janr, studiya, tarjimon, turi, holati, yosh, davlat), tagida Mini App
/// tugmasi — u aynan shu anime va qismni ochadi (`web/src/js/app.js`, `?w=`).
pub(crate) async fn watch_card(env: &Env, chat: i64, a: i64, s: i64, e: Option<i64>) {
    let Some(mut season) = turso_exec(env, "SELECT * FROM season_db WHERE anime_id=? AND season_id=?",
        vec![TursoArg::int(a), TursoArg::int(s)]).await.ok().and_then(|r| first_row(&r)) else {
        tg_send_help(env, chat).await;
        return;
    };
    // Tarjimon nomi — anime biriktirilgan tarjimondan (eski matn maydoni faqat zaxira).
    if let Some(n) = turso_exec(env, "SELECT t.name FROM translator_db t JOIN anime_db an ON an.translator_id = t.id WHERE an.id=?", vec![TursoArg::int(a)]).await
        .ok().and_then(|r| first_row(&r)).and_then(|r| r["name"].as_str().map(|x| x.trim().to_string())).filter(|x| !x.is_empty()) {
        season["tarjimon"] = json!(n);
    }
    let anime = turso_exec(env, "SELECT name, davlat FROM anime_db WHERE id=?", vec![TursoArg::int(a)]).await
        .ok().and_then(|r| first_row(&r)).unwrap_or(json!({}));
    let seasons = turso_exec(env, "SELECT COUNT(*) AS n FROM season_db WHERE anime_id=?", vec![TursoArg::int(a)]).await
        .ok().and_then(|r| first_row(&r)).map(|r| jint(&r, "n")).unwrap_or(0);
    let eps = turso_exec(env,
        "SELECT COUNT(*) AS n FROM epizod_db WHERE anime_id=? AND season_id=?
           AND (COALESCE(url_360p,'')<>'' OR COALESCE(url_480p,'')<>'' OR COALESCE(url_720p,'')<>'' OR COALESCE(url_1080p,'')<>'')",
        vec![TursoArg::int(a), TursoArg::int(s)]).await
        .ok().and_then(|r| first_row(&r)).map(|r| jint(&r, "n")).unwrap_or(0);
    let ep_number = match e {
        Some(e) => turso_exec(env, "SELECT epizod_number FROM epizod_db WHERE anime_id=? AND season_id=? AND epizod_id=?",
            vec![TursoArg::int(a), TursoArg::int(s), TursoArg::int(e)]).await.ok()
            .and_then(|r| first_row(&r)).map(|r| jint(&r, "epizod_number")),
        None => None,
    };
    let st = |k: &str| season[k].as_str().unwrap_or("").to_string();
    let is_film = st("turi").trim().eq_ignore_ascii_case("film");
    let mut t = format!("\u{1F3AC} <b>{}</b>\n", html_escape(st("nomi").trim()));
    let anime_name = anime["name"].as_str().unwrap_or("").trim().to_string();
    if !anime_name.is_empty() && anime_name != st("nomi").trim() {
        t.push_str(&format!("\u{1F4DA} {}\n", html_escape(&anime_name)));
    }
    t.push('\n');
    if let Some(n) = ep_number {
        t.push_str(&line("\u{25B6}\u{FE0F}", "Qism", &episode_text(&season, n)));
    }
    t.push_str(&line("\u{1F522}", "Bo'limlar", &if seasons > 0 { format!("{seasons} ta") } else { String::new() }));
    t.push_str(&line("\u{1F39E}", if is_film { "Filmlar" } else { "Qismlar" },
        &if eps > 0 { format!("{eps} ta") } else { String::new() }));
    t.push_str(&line("\u{1F4C5}", "Yili", &st("yili")));
    t.push_str(&line("\u{1F3AD}", "Janr", &st("janri")));
    t.push_str(&line("\u{1F3E2}", "Studiya", &st("studio")));
    t.push_str(&line("\u{1F399}", "Tarjimon", &st("tarjimon")));
    let tur = [st("turi"), st("holati")].iter().filter(|x| !x.trim().is_empty()).cloned().collect::<Vec<_>>().join(" \u{00B7} ");
    t.push_str(&line("\u{1F4FA}", "Turi", &tur));
    t.push_str(&line("\u{1F51E}", "Yosh chegarasi", &if jint(&season, "yosh") > 0 { format!("{}+", jint(&season, "yosh")) } else { String::new() }));
    let davlat = st("davlat");
    t.push_str(&line("\u{1F30D}", "Davlat", if davlat.trim().is_empty() { anime["davlat"].as_str().unwrap_or("") } else { &davlat }));
    t.push_str(&line("\u{1F3AC}", "Rejissyor", &st("rejissyor")));

    let url = match e {
        Some(e) => format!("{}/?w={a}_{s}_{e}", tma::WEB_URL),
        None => format!("{}/?w={a}_{s}", tma::WEB_URL),
    };
    let markup = json!({"inline_keyboard": [[{"text": "Tomosha qilish", "web_app": {"url": url}}]]});
    // Bot menyu tugmasi ham (eski odatdagidek).
    let _ = tg_api(env, "setChatMenuButton", json!({
        "chat_id": chat,
        "menu_button": {"type": "web_app", "text": "ARUmediaTV", "web_app": {"url": tma::WEB_URL}},
    })).await;

    // Qismning qisqa lavhasi (animatsiya) bo'lsa — rasm o'rniga shu; bo'lmasa bo'lim muqovasi, u ham bo'lmasa matn.
    if let Some(e) = e {
        if let Some(fid) = preview_file_id(env, a, s, e).await {
            let r = tg_api(env, "sendAnimation", json!({"chat_id": chat, "animation": fid, "caption": t,
                "parse_mode": "HTML", "reply_markup": markup})).await;
            if r.is_ok() {
                return;
            }
        }
    }
    let photo = bare_name(season["photo_url"].as_str().unwrap_or(""));
    let ch = channel(env);
    let file_id = if photo.is_empty() || ch == 0 { None } else { cover_file_id(env, &photo, ch).await.ok() };
    let r = match &file_id {
        Some(fid) => tg_api(env, "sendPhoto", json!({"chat_id": chat, "photo": fid, "caption": t,
            "parse_mode": "HTML", "reply_markup": markup})).await,
        None => tg_api(env, "sendMessage", json!({"chat_id": chat, "text": t, "parse_mode": "HTML",
            "disable_web_page_preview": true, "reply_markup": markup})).await,
    };
    if r.is_err() {
        // Rasm yoki matn rad etilsa — hech bo'lmasa tugmali oddiy xabar.
        let _ = tg_api(env, "sendMessage", json!({"chat_id": chat, "text": t, "parse_mode": "HTML",
            "reply_markup": markup})).await;
    }
}

#[cfg(test)]
mod watch_link_tests {
    use super::parse_watch;

    #[test]
    fn parses_numeric_and_legacy_links() {
        assert_eq!(parse_watch("3_1_30"), Some((3, 1, Some(30))));
        assert_eq!(parse_watch("3_1"), Some((3, 1, None)));
        // Eski havolalar (`w` bilan) ishlashda davom etadi.
        assert_eq!(parse_watch("w3_1_30"), Some((3, 1, Some(30))));
        assert_eq!(parse_watch(" 12_4_900 "), Some((12, 4, Some(900))));
    }

    #[test]
    fn rejects_login_tokens_and_garbage() {
        assert_eq!(parse_watch("0123456789abcdef0123456789abcdef"), None); // kirish tokeni (underscore yo'q)
        assert_eq!(parse_watch("1234567890123456"), None); // bitta raqam — havola emas
        assert_eq!(parse_watch("3_1_x"), None);
        assert_eq!(parse_watch("3__1"), None);
        assert_eq!(parse_watch("3_1_2_3"), None);
        assert_eq!(parse_watch("w"), None);
        assert_eq!(parse_watch(""), None);
    }
}

#[cfg(test)]
mod frames_tests {
    use super::split_frames;

    fn jpeg(n: usize) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8];
        v.extend(std::iter::repeat(7u8).take(n));
        v
    }
    fn pack(frames: &[Vec<u8>]) -> Vec<u8> {
        frames.iter().flat_map(|f| (f.len() as u32).to_be_bytes().into_iter().chain(f.iter().copied())).collect()
    }

    #[test]
    fn splits_packed_frames() {
        let fr: Vec<Vec<u8>> = (1..=10).map(|i| jpeg(i * 10)).collect();
        assert_eq!(split_frames(&pack(&fr)).unwrap(), fr);
    }

    #[test]
    fn old_single_jpeg_collage_is_one_frame() {
        let one = jpeg(500);
        assert_eq!(split_frames(&one).unwrap(), vec![one]);
    }

    #[test]
    fn rejects_garbage_wrong_key_and_too_many() {
        assert!(split_frames(&[]).is_err());
        assert!(split_frames(&[1, 2, 3]).is_err());
        assert!(split_frames(&[0, 0, 0, 9, 1, 2, 3, 4, 5, 6, 7, 8, 9]).is_err()); // JPEG belgisi yo'q (kalit mos emas)
        let fr: Vec<Vec<u8>> = (0..11).map(|_| jpeg(20)).collect();
        assert!(split_frames(&pack(&fr)).is_err());
        let mut cut = pack(&[jpeg(50)]);
        cut.truncate(cut.len() - 3);
        assert!(split_frames(&cut).is_err()); // uzilgan oqim
    }
}

#[cfg(test)]
mod caption_tests {
    use super::{caption, caption_lines};
    use serde_json::json;

    #[test]
    fn caption_has_name_episode_translator() {
        let season = json!({"nomi": "Solo <Leveling>", "bolim_id": 1, "turi": "serial", "tarjimon": "Aru Studio"});
        assert_eq!(caption_lines(&season, 5), vec!["Solo <Leveling>", "1-bo'lim 5-qism Joylandi", "Aru Studio"]);
        assert_eq!(caption(&season, 5), "Solo &lt;Leveling&gt;\n1-bo'lim 5-qism Joylandi\nAru Studio");
    }

    #[test]
    fn film_and_no_translator() {
        let season = json!({"nomi": "Film nomi", "turi": "film", "epizod_count": 1, "tarjimon": ""});
        assert_eq!(caption_lines(&season, 1), vec!["Film nomi", "Film Joylandi"]);
    }
}
