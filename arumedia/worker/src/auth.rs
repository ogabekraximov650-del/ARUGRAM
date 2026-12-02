//! UZ: Google bilan kirish: ID token tekshiruvi (Google `tokeninfo` javobi), sessiya tokeni va uning xeshi. Sof mantiq — xostda sinaladi.
//! EN: Google sign-in: ID-token checks (Google `tokeninfo` reply), session tokens and their hashes. Pure logic, unit-tested on host.
//! RU: Vkhod cherez Google: proverka ID-tokena (otvet `tokeninfo`), sessionnye tokeny i ikh kheshi.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// UZ: Google Cloud'dagi Web Client ID (loyihadagi barcha ilovalar bilan umumiy). Token `aud` shu bo'lishi shart.
pub const WEB_CLIENT_ID: &str = "818006812529-99ospcjp0u3jqhak0ka5m5mogl3lcl38.apps.googleusercontent.com";

/// UZ: sessiya 90 kun yashaydi.
pub const SESSION_TTL_MS: i64 = 90 * 24 * 3600 * 1000;

pub struct GoogleUser {
    pub sub: String,
    pub email: String,
    pub name: String,
    pub picture: String,
}

pub fn sha256_hex(s: &str) -> String {
    Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// UZ: foydalanuvchi ID'si Google `sub` dan olinadi (o'zgarmas va sirni oshkor qilmaydi).
pub fn user_id(sub: &str) -> String {
    format!("u{}", &sha256_hex(&format!("arumedia-user|{sub}"))[..16])
}

/// UZ: `tokeninfo` javobini tekshiradi: `aud`, `iss`, `exp`, `email_verified`, `sub`.
pub fn claims_ok(c: &Value, now_s: i64) -> Result<GoogleUser, String> {
    if c["aud"].as_str() != Some(WEB_CLIENT_ID) {
        return Err("Token bu ilova uchun berilmagan".into());
    }
    if !matches!(c["iss"].as_str(), Some("accounts.google.com") | Some("https://accounts.google.com")) {
        return Err("Token Google'dan emas".into());
    }
    let exp: i64 = c["exp"].as_str().and_then(|x| x.parse().ok()).or_else(|| c["exp"].as_i64()).unwrap_or(0);
    if exp <= now_s {
        return Err("Token muddati tugagan".into());
    }
    if !(c["email_verified"].as_str() == Some("true") || c["email_verified"].as_bool() == Some(true)) {
        return Err("Google email tasdiqlanmagan".into());
    }
    let sub = c["sub"].as_str().unwrap_or("").to_string();
    if sub.is_empty() {
        return Err("Google ID yo'q".into());
    }
    let take = |k: &str, max: usize| c[k].as_str().unwrap_or("").chars().take(max).collect::<String>();
    Ok(GoogleUser { sub, email: take("email", 120).to_lowercase(), name: take("name", 80), picture: take("picture", 300) })
}

/// UZ: ID token shakli (JWT): faqat harf, raqam, '-', '_', '.'; uzunligi mantiqiy.
pub fn token_shape_ok(t: &str) -> bool {
    t.len() >= 100 && t.len() <= 4096 && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

/// UZ: `Authorization: Bearer <token>` dan tokenni oladi.
pub fn bearer(h: &str) -> Option<&str> {
    let t = h.strip_prefix("Bearer ").or_else(|| h.strip_prefix("bearer "))?.trim();
    if t.len() >= 32 && t.len() <= 128 && t.chars().all(|c| c.is_ascii_alphanumeric()) { Some(t) } else { None }
}

pub fn user_json(id: &str, email: &str, name: &str, picture: &str) -> Value {
    json!({"id": id, "email": email, "name": name, "picture": picture})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claims(aud: &str, iss: &str, exp: i64, verified: &str) -> Value {
        json!({"aud": aud, "iss": iss, "exp": exp.to_string(), "email_verified": verified, "sub": "123456", "email": "Ali@Gmail.com", "name": "Ali Valiyev", "picture": "https://x/p.jpg"})
    }

    #[test]
    fn togri_token_qabul_qilinadi() {
        let u = claims_ok(&claims(WEB_CLIENT_ID, "https://accounts.google.com", 2000, "true"), 1000).ok();
        let u = u.map(|u| (u.sub, u.email, u.name));
        assert_eq!(u, Some(("123456".to_string(), "ali@gmail.com".to_string(), "Ali Valiyev".to_string())));
    }

    #[test]
    fn notogri_tokenlar_rad_etiladi() {
        assert!(claims_ok(&claims("boshqa", "accounts.google.com", 2000, "true"), 1000).is_err(), "aud");
        assert!(claims_ok(&claims(WEB_CLIENT_ID, "evil.com", 2000, "true"), 1000).is_err(), "iss");
        assert!(claims_ok(&claims(WEB_CLIENT_ID, "accounts.google.com", 900, "true"), 1000).is_err(), "exp");
        assert!(claims_ok(&claims(WEB_CLIENT_ID, "accounts.google.com", 2000, "false"), 1000).is_err(), "email");
    }

    #[test]
    fn xesh_va_id() {
        assert_eq!(sha256_hex("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(user_id("1"), user_id("1"));
        assert_ne!(user_id("1"), user_id("2"));
        assert_eq!(user_id("1").len(), 17);
    }

    #[test]
    fn sarlavhalar() {
        let t = "a".repeat(64);
        assert_eq!(bearer(&format!("Bearer {t}")), Some(t.as_str()));
        assert_eq!(bearer("Bearer qisqa"), None);
        assert_eq!(bearer("Basic xxx"), None);
        assert!(!token_shape_ok("qisqa"));
        assert!(token_shape_ok(&format!("{}.{}.{}", "a".repeat(40), "b".repeat(40), "c".repeat(40))));
        assert!(!token_shape_ok(&format!("{}&x=1", "a".repeat(120))));
    }
}
