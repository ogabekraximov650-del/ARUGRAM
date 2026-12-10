//! Worker `vd` tizimidan rasm olish (Telegram'ga to'g'ridan-to'g'ri ulanishsiz): `imginfo` (hajm, kalit) + `img/<nom>` (shifrlangan baytlar).
//! UZ: baytlar AES-CTR bilan shifrlangan (IV = 0): ESKI rasmlar — 32 hex kalit (AES-128), YANGI rasmlar (`vdsmall`,
//! worker `random_hex(64)`) — 64 hex kalit (AES-256). Ikkalasi ham ochiladi (web `crypto.subtle` va Kotlin `VdCtr`
//! kalit uzunligini o'zi aniqlaydi — shu sabab poster web'da ko'rinib, ilovada ko'rinmas qolgandi).

use aes::Aes128;
use aes::Aes256;
use ctr::cipher::{KeyIvInit, StreamCipher};
use serde_json::Value;
use std::collections::HashMap;

type Ctr128 = ctr::Ctr128BE<Aes128>;
type Ctr256 = ctr::Ctr128BE<Aes256>;

/// Kalit hex -> baytlar: 32 hex = AES-128, 64 hex = AES-256.
fn hex_key(h: &str) -> Option<Vec<u8>> {
    if h.len() != 32 && h.len() != 64 {
        return None;
    }
    let mut out = Vec::with_capacity(h.len() / 2);
    for i in 0..h.len() / 2 {
        out.push(u8::from_str_radix(&h[2 * i..2 * i + 2], 16).ok()?);
    }
    Some(out)
}

/// `offset` dan boshlab AES-CTR (IV = 0) — o'z-o'zini teskari qiladi (shifrlash = ochish).
pub fn apply(key_hex: &str, offset: u64, data: &mut [u8]) -> bool {
    let Some(key) = hex_key(key_hex) else { return false };
    match key.len() {
        16 => {
            let mut k = [0u8; 16];
            k.copy_from_slice(&key);
            let mut c = Ctr128::new(&k.into(), &[0u8; 16].into());
            c.seek(offset);
            c.apply_keystream(data);
            true
        }
        32 => {
            let mut k = [0u8; 32];
            k.copy_from_slice(&key);
            let mut c = Ctr256::new(&k.into(), &[0u8; 16].into());
            c.seek(offset);
            c.apply_keystream(data);
            true
        }
        _ => false,
    }
}

use ctr::cipher::StreamCipherSeek;

/// Rasm nomlari uchun ochilgan baytlar. Tayyor bo'lmagan / topilmagan nomlar natijada yo'q. Bloklaydi.
/// UZ: ommaviy rasmlar sessiyasiz (`imginfo`), yozishma va to'plam fayllari (`chat_`, `pki_`) — sessiya bilan (`info`), Kotlin `VdImages` kabi.
pub fn fetch_images(names: &[String], session: &str) -> HashMap<String, Vec<u8>> {
    let mut out = HashMap::new();
    if names.is_empty() {
        return out;
    }
    let (private, public): (Vec<&String>, Vec<&String>) = names.iter().partition(|n| n.starts_with("chat_") || n.starts_with("pki_"));
    let mut files = serde_json::Map::new();
    let mut ask = |path: &str, list: &[&String], bearer: Option<&str>| {
        if list.is_empty() {
            return;
        }
        let body = serde_json::json!({ "names": list });
        if let Ok((200, text)) = crate::api::request("POST", path, "", Some(&body), bearer) {
            if let Some(f) = serde_json::from_str::<Value>(&text).ok().and_then(|j| j["files"].as_object().cloned()) {
                files.extend(f);
            }
        }
    };
    ask("/api/vd/imginfo", &public, None);
    ask("/api/vd/info", &private, Some(session));
    for n in names {
        let Some(f) = files.get(n) else { continue };
        let (size, key, state) = (f["size"].as_u64().unwrap_or(0), f["key"].as_str().unwrap_or(""), f["state"].as_str().unwrap_or(""));
        if state != "ready" || size == 0 || (key.len() != 32 && key.len() != 64) {
            continue;
        }
        let Ok(mut enc) = crate::api::get_bytes(&format!("/api/vd/img/{n}"), "", None) else { continue };
        if enc.len() as u64 != size {
            continue;
        }
        if apply(key, 0, &mut enc) {
            out.insert(n.clone(), enc);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctr_ikki_marta_asl_baytni_qaytaradi() {
        let key = "00112233445566778899aabbccddeeff";
        let mut d = b"salom dunyo, bu sinov matni".to_vec();
        let orig = d.clone();
        assert!(apply(key, 0, &mut d));
        assert_ne!(d, orig);
        assert!(apply(key, 0, &mut d));
        assert_eq!(d, orig);
    }

    #[test]
    fn aes256_kalit_64_hex_ishlaydi() {
        // Yangi `vdsmall` rasmlari 64 hex (AES-256) kalit bilan shifrlanadi (worker `random_hex(64)`).
        let key = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let mut d = b"AES-256 poster baytlari".to_vec();
        let orig = d.clone();
        assert!(apply(key, 0, &mut d));
        assert_ne!(d, orig);
        assert!(apply(key, 0, &mut d));
        assert_eq!(d, orig);
    }

    #[test]
    fn notogri_uzunlik_rad_etiladi() {
        assert!(!apply("short", 0, &mut Vec::new()));
        assert!(!apply(&"0".repeat(48), 0, &mut Vec::new()));
    }

    #[test]
    fn bo_lak_siljishi_mos() {
        let key = "ffeeddccbbaa99887766554433221100";
        let mut whole = vec![7u8; 100];
        apply(key, 0, &mut whole);
        let mut part = vec![7u8; 40];
        apply(key, 60, &mut part);
        assert_eq!(&whole[60..], &part[..]);
    }
}
