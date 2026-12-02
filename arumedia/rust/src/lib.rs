//! UZ: ARUmedia Rust yadrosi (`libarumedia_core.so`): matn formatlash. Kotlin JNA orqali chaqiradi.
//!     Hamma funksiya JSON/matn qaytaradi; qaytgan satr `arumedia_free` bilan bo'shatiladi.
//! EN: ARUmedia Rust core. Called from Kotlin via JNA; returned strings are freed with `arumedia_free`.
//! RU: Rust-yadro ARUmedia. Vyzyvaetsya iz Kotlin cherez JNA; stroki osvobozhdayutsya `arumedia_free`.

pub mod feed;
pub mod fmt;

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

/// UZ: worker lentasiga (`{"items":[...]}`) o'zbekcha matnlar qo'shadi. `now_ms` — hozirgi vaqt (ms).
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

    #[test]
    fn c_abi_ishlaydi() {
        assert_eq!(take(arumedia_version()), "0.1.0");
        assert_eq!(take(arumedia_count(1_200_000)), "1,2 mln");
        assert_eq!(take(arumedia_duration(754)), "12:34");
        let raw = CString::new(r#"{"items":[{"id":"a","views":48000,"secs":65,"created_at":0}]}"#).unwrap_or_default();
        let feed = take(arumedia_decorate(raw.as_ptr(), 2 * 3_600_000));
        assert!(feed.contains("\"views_text\":\"48 ming\"") && feed.contains("1:05") && feed.contains("2 soat oldin"));
        // bo'sh (NULL) kirish — bo'sh ro'yxat
        assert_eq!(take(arumedia_decorate(std::ptr::null(), 0)), r#"{"items":[]}"#);
    }
}
