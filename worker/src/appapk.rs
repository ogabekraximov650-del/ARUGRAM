//! UZ: OMMAVIY ANDROID APK (foydalanuvchi talabi, 2026-12). `android-public.yml` har yig'ishda User APK'ni AES-128-CTR bilan shifrlab 18 MiB
//! bo'laklarga bo'ladi (APK 18,5 MiB bo'lsa ham — 18 MiB + qolgani), bo'laklarni bot orqali `VD_CHANNEL_ID` kanaliga yuboradi va Telegram `file_id`
//! lari bilan birga `POST /api/app/apk/register` (ENCODE_TOKEN) ga beradi: ma'lumot `app_config` (`public_apk`) da saqlanadi. Foydalanuvchi
//! `GET /api/app/apk` ni ochganda worker bo'laklarni Telegram'dan olib, shifrni ochib BITTA fayl qilib (Content-Length bilan) beradi.
//! Shifr: butun fayl bo'yicha BITTA uzluksiz CTR oqimi (IV = 0), bo'lak `i` ning ofseti `i * CHUNK`.
//!
//! EN: public Android APK. CI encrypts the User APK (one continuous AES-128-CTR stream), splits it into 18 MiB parts, sends them to the VD channel with
//! the bot and registers the Telegram file ids; the worker stitches and decrypts the parts on download (`GET /api/app/apk`).
//! RU: publichnyj APK: CI shifruet i rezhet na chasti po 18 MiB, worker sklejvaet i rasshifrovyvaet pri skachivanii.

use super::*;
use crate::vd::{hex_decode_key, vd_channel, CHUNK};
use aes::{Aes128, Aes256};
use ctr::cipher::{KeyIvInit, StreamCipher, StreamCipherSeek};

const CFG_KEY: &str = "public_apk";
const FILE_NAME: &str = "arumediatv.apk";
const MAX_PARTS: usize = 64;

/// CTR (IV = 0) oqimini `offset` baytdan boshlab qo'llaydi (bo'lak butun fayl ichidagi o'rniga mos shifrlanadi/ochiladi).
fn ctr_apply_at(key: &[u8], buf: &mut [u8], offset: u64) -> bool {
    match key.len() {
        16 => {
            let mut k = [0u8; 16];
            k.copy_from_slice(key);
            let mut c = ctr::Ctr128BE::<Aes128>::new(&k.into(), &[0u8; 16].into());
            c.seek(offset);
            c.apply_keystream(buf);
            true
        }
        32 => {
            let mut k = [0u8; 32];
            k.copy_from_slice(key);
            let mut c = ctr::Ctr128BE::<Aes256>::new(&k.into(), &[0u8; 16].into());
            c.seek(offset);
            c.apply_keystream(buf);
            true
        }
        _ => false,
    }
}

/// Bo'laklar to'g'rimi: hammasi (oxirgisidan tashqari) AYNAN `chunk` bayt, oxirgisi 1..=chunk, jami `size`.
fn parts_ok(size: u64, parts: &[u64], chunk: u64) -> bool {
    if parts.is_empty() || parts.len() > MAX_PARTS || size == 0 {
        return false;
    }
    let last = parts.len() - 1;
    parts.iter().enumerate().all(|(i, p)| if i < last { *p == chunk } else { *p >= 1 && *p <= chunk }) && parts.iter().sum::<u64>() == size
}

fn safe_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 200 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

async fn load(env: &Env) -> Option<Value> {
    serde_json::from_str::<Value>(&config_get(env, CFG_KEY).await?).ok().filter(|m| m["parts"].is_array())
}

/// `POST /api/app/apk/register` (ENCODE_TOKEN): `{key, size, version, code, build, parts:[{id, size, msg}]}`. Eski nusxaning kanal xabarlari o'chiriladi.
pub(crate) async fn register(env: &Env, b: &Value) -> Result<Response> {
    let key = b["key"].as_str().unwrap_or("").to_ascii_lowercase();
    let size = b["size"].as_u64().unwrap_or(0);
    let arr = b["parts"].as_array().cloned().unwrap_or_default();
    let sizes: Vec<u64> = arr.iter().map(|p| p["size"].as_u64().unwrap_or(0)).collect();
    if hex_decode_key(&key).is_none() || !parts_ok(size, &sizes, CHUNK) || !arr.iter().all(|p| safe_id(p["id"].as_str().unwrap_or(""))) {
        return json_resp(&json!({"error": "so'rov noto'g'ri"}), 400);
    }
    let old = load(env).await;
    let parts: Vec<Value> = arr.iter().map(|p| json!({"id": p["id"], "size": p["size"], "msg": p["msg"].as_i64().unwrap_or(0)})).collect();
    let meta = json!({
        "name": FILE_NAME, "size": size, "key": key, "parts": parts,
        "version": b["version"].as_str().unwrap_or("").chars().take(32).collect::<String>(),
        "code": b["code"].as_i64().unwrap_or(0), "build": b["build"].as_i64().unwrap_or(0), "at": now_ms(),
    });
    config_put(env, CFG_KEY, &meta.to_string()).await;
    // Eski bo'laklarning kanaldagi xabarlari (joy tejash); xato e'tiborsiz.
    if let Some(o) = old {
        let ch = vd_channel(env);
        let msgs: Vec<i64> = o["parts"].as_array().cloned().unwrap_or_default().iter().filter_map(|p| p["msg"].as_i64()).filter(|m| *m > 0).collect();
        if ch != 0 && !msgs.is_empty() {
            let _ = tg_api(env, "deleteMessages", json!({"chat_id": ch, "message_ids": msgs})).await;
        }
    }
    json_resp(&json!({"ok": true, "parts": parts.len(), "size": size}), 200)
}

/// `GET /api/app/apk/info` (ochiq): sahifada ko'rsatish uchun versiya va hajm (kalit va `file_id` lar QAYTMAYDI).
pub(crate) async fn info(env: &Env) -> Result<Response> {
    let bot = crate::bot_username(env).await;
    let body = match load(env).await {
        Some(m) => json!({"version": m["version"], "code": m["code"], "size": m["size"], "build": m["build"], "at": m["at"], "bot": bot}),
        None => json!({"bot": bot}),
    };
    let mut r = json_resp(&body, 200)?;
    set_cors(&mut r);
    Ok(r)
}

/// `GET /api/app/apk` (ochiq): bo'laklar Telegram'dan olinadi, shifri ochiladi va bitta APK bo'lib uzatiladi. Birinchi bo'lak oldindan olinadi
/// (xato bo'lsa 502, buzuq oqim emas). Uzunlik oldindan e'lon qilinadi (`FixedLengthStream`), shuning uchun uzilish yuklovchiga ko'rinadi.
pub(crate) async fn download(env: &Env) -> Result<Response> {
    let Some(m) = load(env).await else { return json_resp(&json!({"error": "apk yo'q"}), 404) };
    let key = hex_decode_key(m["key"].as_str().unwrap_or("")).unwrap_or_default();
    let parts: Vec<(String, u64)> = m["parts"].as_array().cloned().unwrap_or_default().iter()
        .map(|p| (p["id"].as_str().unwrap_or("").to_string(), p["size"].as_u64().unwrap_or(0))).collect();
    let total: u64 = parts.iter().map(|p| p.1).sum();
    if key.is_empty() || parts.is_empty() || total == 0 {
        return json_resp(&json!({"error": "apk buzuq"}), 500);
    }
    let first = match fetch_part(env, &key, &parts, 0).await {
        Ok(b) => b,
        Err(e) => return json_resp(&json!({"error": format!("apk olinmadi: {e}")}), 502),
    };
    let env2 = env.clone();
    let stream = futures_util::stream::unfold((0usize, Some(first)), move |(i, first)| {
        let env = env2.clone();
        let key = key.clone();
        let parts = parts.clone();
        async move {
            if i >= parts.len() {
                return None;
            }
            let item = match first {
                Some(b) => Ok(b),
                None => fetch_part(&env, &key, &parts, i).await,
            };
            let next = if item.is_ok() { i + 1 } else { parts.len() };
            Some((item, (next, None)))
        }
    });
    let tmp = Response::from_stream(stream)?;
    let ResponseBody::Stream(rs) = tmp.body() else { return json_resp(&json!({"error": "oqim yo'q"}), 500) };
    let readable = fixed_length_stream(&rs.clone(), total)?;
    let mut resp = Response::from_body(ResponseBody::Stream(readable))?;
    set_cors(&mut resp);
    let h = resp.headers_mut();
    h.set("Content-Type", "application/vnd.android.package-archive")?;
    h.set("Content-Disposition", &format!("attachment; filename=\"{FILE_NAME}\""))?;
    h.set("Cache-Control", "no-store")?;
    h.set("Content-Length", &total.to_string())?;
    Ok(resp)
}

async fn fetch_part(env: &Env, key: &[u8], parts: &[(String, u64)], i: usize) -> Result<Vec<u8>> {
    let (id, size) = &parts[i];
    let mut b = crate::vd::chunk_bytes(env, id, *size).await?;
    if !ctr_apply_at(key, &mut b, i as u64 * CHUNK) {
        return Err(Error::RustError("kalit".into()));
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitting_rules() {
        let c = 18 * 1024 * 1024u64;
        assert!(parts_ok(10, &[10], c));
        assert!(parts_ok(c, &[c], c));
        assert!(parts_ok(c + 500_000, &[c, 500_000], c)); // 18,5 MiB -> 18 MiB + qolgani
        assert!(!parts_ok(c + 500_000, &[c / 2, c / 2 + 500_000], c)); // birinchi bo'lak to'liq emas
        assert!(!parts_ok(c + 1, &[c, 2], c)); // jami mos emas
        assert!(!parts_ok(0, &[], c));
        assert!(!parts_ok(2 * c + 1, &[c + 1, c], c)); // katta bo'lak
    }

    #[test]
    fn parts_decrypt_like_one_stream() {
        // Butun oqim bir marta shifrlansa, bo'laklar ofset bilan ochilganda aynan asl baytlar chiqadi.
        let key = [7u8; 16];
        let plain: Vec<u8> = (0..100u32).map(|i| (i * 31 % 251) as u8).collect();
        let mut enc = plain.clone();
        assert!(ctr_apply_at(&key, &mut enc, 0));
        let chunk = 48usize; // 16 ning karrali (haqiqiy bo'lak ham shunday)
        let mut out = Vec::new();
        for (i, p) in enc.chunks(chunk).enumerate() {
            let mut b = p.to_vec();
            assert!(ctr_apply_at(&key, &mut b, (i * chunk) as u64));
            out.extend(b);
        }
        assert_eq!(out, plain);
        assert!(!ctr_apply_at(&[1, 2, 3], &mut [0u8; 4], 0));
    }

    #[test]
    fn id_check() {
        assert!(safe_id("BQACAgIAAxkDAAI-abc_DEF-1"));
        assert!(!safe_id(""));
        assert!(!safe_id("a b"));
        assert!(!safe_id("../x"));
    }
}
