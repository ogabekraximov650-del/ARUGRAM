//! UZ: ARUmedia Rust yadrosi (`libarumedia_core.so`): barcha og'ir ish shu yerda — tarmoq, sessiya, yuklash, bo'laklar keshi, shifr ochish,
//!     lenta va muqova. Kotlin faqat ko'rsatadi va bu funksiyalarni JNA orqali chaqiradi. Matn natijalar JSON (`arumedia_free` bilan bo'shatiladi).
//!     Hamma chaqiruv BLOKLAYDI — Kotlin faqat fon oqimidan chaqiradi (yuklash o'zi alohida oqimda).
//! EN: ARUmedia Rust core: networking, session, upload, chunk cache, decryption, feed and thumbnails live here; Kotlin only renders.
//! RU: Rust-yadro ARUmedia: set, sessiya, zagruzka, kesh, rasshifrovka, lenta i oblozhki; Kotlin tolko risuet.

pub mod chunks;
pub mod crypto;
pub mod feed;
pub mod fmt;
pub mod media;
pub mod net;
pub mod state;
pub mod upload;

use serde_json::{json, Value};
use state::core;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;

fn cstr(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: Kotlin NUL bilan tugaydigan satr beradi. EN: Kotlin passes a NUL-terminated string.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn out(s: String) -> *mut c_char {
    CString::new(s.replace('\0', " ")).unwrap_or_default().into_raw()
}

fn out_json(v: Value) -> *mut c_char {
    out(v.to_string())
}

fn err(m: &str) -> Value {
    json!({ "error": m })
}

#[no_mangle]
pub extern "C" fn arumedia_version() -> *mut c_char {
    out(env!("CARGO_PKG_VERSION").to_string())
}

/// UZ: `arumedia_*` qaytargan satrni bo'shatadi. EN: frees a string returned by `arumedia_*`.
#[no_mangle]
pub extern "C" fn arumedia_free(p: *mut c_char) {
    if !p.is_null() {
        // SAFETY: faqat `out` yaratgan ko'rsatkich. EN: only pointers made by `out`.
        drop(unsafe { CString::from_raw(p) });
    }
}

/// UZ: bir marta (ilova boshida). Qaytadi: `{"user": {...}|null}` — saqlangan sessiya.
#[no_mangle]
pub extern "C" fn arumedia_init(api: *const c_char, data_dir: *const c_char, cache_dir: *const c_char) -> *mut c_char {
    let c = state::init(&cstr(api), &cstr(data_dir), &cstr(cache_dir));
    out_json(c.session_json())
}

#[no_mangle]
pub extern "C" fn arumedia_session() -> *mut c_char {
    out_json(core().map(|c| c.session_json()).unwrap_or_else(|| err("yadro ishga tushmagan")))
}

/// UZ: Google ID token -> worker sessiya beradi va saqlanadi. `{"ok":true,"user":{..}}` yoki `{"error":".."}`.
#[no_mangle]
pub extern "C" fn arumedia_login_google(id_token: *const c_char) -> *mut c_char {
    let Some(c) = core() else { return out_json(err("yadro ishga tushmagan")) };
    let r = match net::json_post(&c.url("/api/auth/google"), "", &json!({"id_token": cstr(id_token)})) {
        Ok(r) => r,
        Err(_) => return out_json(err("Server bilan bog'lanib bo'lmadi")),
    };
    let j = r.json();
    match (r.ok(), j["token"].as_str(), j["user"].is_object()) {
        (true, Some(t), true) if !t.is_empty() => {
            c.set_session(t, j["user"].clone());
            out_json(json!({"ok": true, "user": j["user"]}))
        }
        _ => out_json(err(&r.error())),
    }
}

/// UZ: saqlangan sessiyani serverda tekshiradi; muddati tugagan bo'lsa chiqariladi (tarmoq xatosida tegilmaydi). Qaytadi: joriy holat.
#[no_mangle]
pub extern "C" fn arumedia_refresh() -> *mut c_char {
    let Some(c) = core() else { return out_json(err("yadro ishga tushmagan")) };
    let t = c.token();
    if !t.is_empty() {
        if let Ok(r) = net::call("GET", &c.url("/api/me"), &t, None, "") {
            if r.code == 401 {
                c.clear_session();
            } else if r.ok() && r.json()["user"].is_object() {
                c.set_session(&t, r.json()["user"].clone());
            }
        }
    }
    out_json(c.session_json())
}

#[no_mangle]
pub extern "C" fn arumedia_logout() {
    let Some(c) = core() else { return };
    let t = c.token();
    let url = c.url("/api/logout");
    c.clear_session();
    if !t.is_empty() {
        std::thread::spawn(move || {
            let _ = net::call("POST", &url, &t, Some(b""), "application/json");
        });
    }
}

fn items(path: &str, now_ms: u64) -> Value {
    let Some(c) = core() else { return err("yadro ishga tushmagan") };
    match net::call("GET", &c.url(path), &c.token(), None, "") {
        Err(e) => err(&e),
        Ok(r) if !r.ok() => json!({"error": r.error(), "code": r.code}),
        Ok(r) => serde_json::from_str(&feed::decorate(&String::from_utf8_lossy(&r.body), now_ms)).unwrap_or_else(|_| err("javob tushunarsiz")),
    }
}

/// UZ: lenta (`kind`: 0 oddiy, 1 qisqa) — o'zbekcha matnlar bilan. `{"items":[..]}` yoki `{"error":..}`.
#[no_mangle]
pub extern "C" fn arumedia_feed(kind: i32, now_ms: u64) -> *mut c_char {
    out_json(items(&format!("/api/feed?kind={}&limit=30", if kind == 1 { 1 } else { 0 }), now_ms))
}

/// UZ: foydalanuvchining o'z videolari.
#[no_mangle]
pub extern "C" fn arumedia_my(now_ms: u64) -> *mut c_char {
    out_json(items("/api/my", now_ms))
}

/// UZ: ko'rishlar soni +1 (fonda, javob kutilmaydi).
#[no_mangle]
pub extern "C" fn arumedia_view(id: *const c_char) {
    let Some(c) = core() else { return };
    let (url, t, id) = (c.url("/api/view"), c.token(), cstr(id));
    std::thread::spawn(move || {
        let _ = net::json_post(&url, &t, &json!({"id": id}));
    });
}

/// UZ: muqova (ochilgan JPEG baytlari). Uzunlik `out_len` ga yoziladi; xatoda NULL. `arumedia_free_bytes` bilan bo'shatiladi.
#[no_mangle]
pub extern "C" fn arumedia_thumb(name: *const c_char, key: *const c_char, out_len: *mut i32) -> *mut u8 {
    let set_len = |n: i32| {
        if !out_len.is_null() {
            // SAFETY: Kotlin IntByReference beradi. EN: Kotlin passes an IntByReference.
            unsafe { *out_len = n };
        }
    };
    match media::thumb(&cstr(name), &cstr(key)) {
        Ok(v) if !v.is_empty() => {
            let mut b = v.into_boxed_slice();
            set_len(b.len() as i32);
            let p = b.as_mut_ptr();
            std::mem::forget(b);
            p
        }
        _ => {
            set_len(0);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "C" fn arumedia_free_bytes(p: *mut u8, len: i32) {
    if !p.is_null() && len > 0 {
        // SAFETY: `arumedia_thumb` yaratgan aynan shu uzunlikdagi bo'lak. EN: the exact boxed slice made by `arumedia_thumb`.
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, len as usize)) });
    }
}

/// UZ: videoni ochadi (`key` — 32 hex, `size` — hajm). Tutqich > 0, xato < 0.
#[no_mangle]
pub extern "C" fn arumedia_media_open(name: *const c_char, key: *const c_char, size: i64) -> i64 {
    media::open(&cstr(name), &cstr(key), size.max(0) as u64)
}

/// UZ: `pos` dan `buf` ga shifri ochilgan baytlarni yozadi. Qaytadi: baytlar soni, `0` — fayl tugadi, `< 0` — xato.
#[no_mangle]
pub extern "C" fn arumedia_media_read(h: i64, pos: i64, buf: *mut u8, len: i32) -> i32 {
    if buf.is_null() || len <= 0 || pos < 0 {
        return -1;
    }
    // SAFETY: Kotlin `Memory` ajratgan `len` baytli bufer. EN: a `len`-byte buffer from a JNA Memory block.
    let b = unsafe { std::slice::from_raw_parts_mut(buf, len as usize) };
    match media::read(h, pos as u64, b) {
        Ok(n) => n as i32,
        Err(_) => -1,
    }
}

#[no_mangle]
pub extern "C" fn arumedia_media_close(h: i64) {
    media::close(h);
}

/// UZ: yuklashni boshlaydi (alohida oqimda). `fd` — ochiq fayl deskriptori (egaligi Rust'ga o'tadi). `0` — boshlandi, `1` — allaqachon ishlayapti, `2` — noto'g'ri so'rov.
#[no_mangle]
pub extern "C" fn arumedia_upload_start(fd: i32, source: *const c_char, size: i64, title: *const c_char, kind: i32, secs: i32, cover: *const u8, cover_len: i32) -> i32 {
    let cv: &[u8] = if cover.is_null() || cover_len <= 0 {
        &[]
    } else {
        // SAFETY: Kotlin `cover_len` baytli massiv beradi. EN: a `cover_len`-byte array from Kotlin.
        unsafe { std::slice::from_raw_parts(cover, cover_len as usize) }
    };
    upload::start(fd, &cstr(source), size, &cstr(title), kind, secs, cv)
}

#[no_mangle]
pub extern "C" fn arumedia_upload_state() -> *mut c_char {
    out_json(upload::state_json())
}

#[no_mangle]
pub extern "C" fn arumedia_upload_reset() {
    upload::reset();
}

/// UZ: worker lentasiga o'zbekcha matnlar qo'shadi (yadro o'zi ham ishlatadi). `now_ms` — hozirgi vaqt (ms).
#[no_mangle]
pub extern "C" fn arumedia_decorate(raw: *const c_char, now_ms: u64) -> *mut c_char {
    out(feed::decorate(&cstr(raw), now_ms))
}

#[no_mangle]
pub extern "C" fn arumedia_count(n: u64) -> *mut c_char {
    out(fmt::count(n))
}

#[no_mangle]
pub extern "C" fn arumedia_duration(secs: u64) -> *mut c_char {
    out(fmt::duration(secs))
}

#[no_mangle]
pub extern "C" fn arumedia_ago(secs: u64) -> *mut c_char {
    out(fmt::ago(secs))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(p: *mut c_char) -> String {
        let s = cstr(p);
        arumedia_free(p);
        s
    }

    fn c(s: &str) -> CString {
        CString::new(s).unwrap_or_default()
    }

    #[test]
    fn c_abi_ishlaydi() {
        assert_eq!(take(arumedia_version()), "0.2.0");
        assert_eq!(take(arumedia_count(1_200_000)), "1,2 mln");
        assert_eq!(take(arumedia_duration(754)), "12:34");
        let raw = c(r#"{"items":[{"id":"a","views":48000,"secs":65,"created_at":0}]}"#);
        let feed = take(arumedia_decorate(raw.as_ptr(), 2 * 3_600_000));
        assert!(feed.contains("\"views_text\":\"48 ming\"") && feed.contains("1:05") && feed.contains("2 soat oldin"));
        assert_eq!(take(arumedia_decorate(std::ptr::null(), 0)), r#"{"items":[]}"#);
    }

    /// UZ: serverga ulanib, Google kirish -> lenta -> mening videolarim -> chiqish oqimi (soxta server bilan).
    #[test]
    fn sessiya_va_lenta_soxta_server_bilan() {
        let a = net::test_server::start(|p, req| {
            let auth = req.to_lowercase().contains("authorization: bearer sess123");
            match p {
                "/api/auth/google" => (200, br#"{"token":"sess123","user":{"id":"u1","name":"Ali","email":"a@b.c","picture":""}}"#.to_vec()),
                "/api/me" if auth => (200, br#"{"user":{"id":"u1","name":"Ali Yangi","email":"a@b.c","picture":""}}"#.to_vec()),
                "/api/me" => (401, br#"{"error":"sessiya tugagan"}"#.to_vec()),
                "/api/feed?kind=0&limit=30" if auth => (200, br#"{"items":[{"id":"v1","title":"T","channel":"K","views":1200,"secs":61,"created_at":0,"hue":3,"kind":0,"media":"m","size":10,"key":"k","cover":0}]}"#.to_vec()),
                "/api/my" => (401, br#"{"error":"kirish kerak"}"#.to_vec()),
                _ => (404, br#"{"error":"topilmadi"}"#.to_vec()),
            }
        });
        let d = std::env::temp_dir().join(format!("am-test-{}", std::process::id()));
        let (api, ds) = (c(&a), c(d.to_str().unwrap_or(".")));
        let s: Value = serde_json::from_str(&take(arumedia_init(api.as_ptr(), ds.as_ptr(), ds.as_ptr()))).unwrap_or(Value::Null);
        assert!(s["user"].is_null(), "boshida sessiya yo'q");
        // kirish
        let tok = c("google-id-token");
        let r: Value = serde_json::from_str(&take(arumedia_login_google(tok.as_ptr()))).unwrap_or(Value::Null);
        assert_eq!(r["ok"], true);
        assert_eq!(r["user"]["name"], "Ali");
        // sessiya yangilanadi
        let r: Value = serde_json::from_str(&take(arumedia_refresh())).unwrap_or(Value::Null);
        assert_eq!(r["user"]["name"], "Ali Yangi");
        // lenta (matnlar bilan)
        let f: Value = serde_json::from_str(&take(arumedia_feed(0, 3_700_000))).unwrap_or(Value::Null);
        assert_eq!(f["items"][0]["views_text"], "1,2 ming");
        assert_eq!(f["items"][0]["duration_text"], "1:01");
        assert_eq!(f["items"][0]["age_text"], "1 soat oldin");
        // xato (kod bilan)
        let m: Value = serde_json::from_str(&take(arumedia_my(0))).unwrap_or(Value::Null);
        assert_eq!(m["code"], 401);
        // chiqish
        arumedia_logout();
        assert!(serde_json::from_str::<Value>(&take(arumedia_session())).map(|v| v["user"].is_null()).unwrap_or(false));
    }
}
