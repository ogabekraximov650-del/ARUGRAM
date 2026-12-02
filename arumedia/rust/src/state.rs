//! UZ: Yadro holati: server manzili, papkalar va sessiya (token + foydalanuvchi). Sessiya `data_dir/session.json` da saqlanadi.
//! EN: core state: API base, directories and the session (token + user), persisted in `data_dir/session.json`.
//! RU: sostoyanie yadra: adres servera, papki i sessiya.
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

#[derive(Default, Clone)]
pub struct Session {
    pub token: String,
    pub user: Value,
}

pub struct Core {
    api: Mutex<String>,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub session: Mutex<Session>,
}

static CORE: OnceLock<Core> = OnceLock::new();

/// UZ: Mutex zaharlangan bo'lsa ham ichidagini oladi (panic yo'q — ilova qulamasin).
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn core() -> Option<&'static Core> {
    CORE.get()
}

/// UZ: bir marta ishga tushiriladi (papkalar o'zgarmaydi); keyingi chaqiruvlar mavjud holatni qaytaradi va server manzilini yangilaydi.
pub fn init(api: &str, data_dir: &str, cache_dir: &str) -> &'static Core {
    let c = CORE.get_or_init(|| {
        let (data_dir, cache_dir) = (PathBuf::from(data_dir), PathBuf::from(cache_dir));
        let _ = std::fs::create_dir_all(&data_dir);
        let _ = std::fs::create_dir_all(&cache_dir);
        let session = load_session(&data_dir);
        Core { api: Mutex::new(api.trim_end_matches('/').to_string()), data_dir, cache_dir, session: Mutex::new(session) }
    });
    *lock(&c.api) = api.trim_end_matches('/').to_string();
    c
}

fn load_session(dir: &std::path::Path) -> Session {
    let v: Value = std::fs::read_to_string(dir.join("session.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    Session { token: v["token"].as_str().unwrap_or("").to_string(), user: v["user"].clone() }
}

impl Core {
    pub fn token(&self) -> String {
        lock(&self.session).token.clone()
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{}", lock(&self.api), path)
    }

    pub fn set_session(&self, token: &str, user: Value) {
        let _ = std::fs::write(self.data_dir.join("session.json"), json!({"token": token, "user": user}).to_string());
        *lock(&self.session) = Session { token: token.to_string(), user };
    }

    pub fn clear_session(&self) {
        let _ = std::fs::remove_file(self.data_dir.join("session.json"));
        *lock(&self.session) = Session::default();
    }

    /// UZ: ilovaga beriladigan holat: `{"user": {...}|null}`.
    pub fn session_json(&self) -> Value {
        let s = lock(&self.session);
        if s.token.is_empty() || s.user.is_null() { json!({"user": null}) } else { json!({"user": s.user}) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessiya_saqlanadi_va_oqiladi() {
        let d = std::env::temp_dir().join(format!("am-state-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        std::fs::write(d.join("session.json"), r#"{"token":"abc","user":{"id":"u1","name":"Ali"}}"#).ok();
        let s = load_session(&d);
        assert_eq!(s.token, "abc");
        assert_eq!(s.user["name"], "Ali");
        let _ = std::fs::remove_dir_all(&d);
        // fayl yo'q — bo'sh sessiya
        assert!(load_session(&d).token.is_empty());
    }
}
