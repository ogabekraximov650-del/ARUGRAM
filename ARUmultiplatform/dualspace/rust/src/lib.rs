//! UZ: ARU Space yadrosi. Kotlin bilan JNA orqali C ABI (`ds_*` funksiyalari) bo'yicha gaplashadi.
//! EN: ARU Space core. Talks to Kotlin over JNA through a C ABI (`ds_*` functions).
//!
//! UZ: Har bir funksiya JSON qaytaradi: `{"ok":true,"data":...}` yoki `{"ok":false,"error":"..."}`.
//! Panic ilovani o'ldirmasligi uchun `catch_unwind` bilan o'raladi. Qaytgan satrni `ds_free_string` bilan bo'shating.
//! EN: Every function returns JSON: `{"ok":true,"data":...}` or `{"ok":false,"error":"..."}`.
//! Panics are caught with `catch_unwind` so they never kill the app. Free returned strings with `ds_free_string`.

pub mod axml;
pub mod hash;
pub mod sig;
pub mod store;
pub mod zipfile;

use serde_json::{json, Value};
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn to_c(s: String) -> *mut c_char {
    // JSON ichida NUL bo'lmaydi; bo'lsa ham xavfsiz almashtiramiz.
    CString::new(s.replace('\0', " ")).unwrap_or_default().into_raw()
}

fn cstr(p: *const c_char) -> Result<String, String> {
    if p.is_null() {
        return Err("bo'sh ko'rsatkich".into());
    }
    // SAFETY: chaqiruvchi (JNA) NUL bilan tugaydigan satr beradi; null yuqorida tekshirildi.
    unsafe { CStr::from_ptr(p) }.to_str().map(|s| s.to_string()).map_err(|_| "UTF-8 emas".to_string())
}

fn respond(f: impl FnOnce() -> Result<Value, String>) -> *mut c_char {
    let v = match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(data)) => json!({ "ok": true, "data": data }),
        Ok(Err(e)) => json!({ "ok": false, "error": e }),
        Err(_) => json!({ "ok": false, "error": "ichki xato (panic)" }),
    };
    to_c(v.to_string())
}

/// Kutubxona versiyasi. / Library version.
#[no_mangle]
pub extern "C" fn ds_version() -> *mut c_char {
    respond(|| Ok(json!(VERSION)))
}

/// APK'ni tahlil qiladi (o'rnatmasdan). / Parses an APK (without installing).
#[no_mangle]
pub extern "C" fn ds_parse_apk(path: *const c_char) -> *mut c_char {
    respond(|| {
        let p = cstr(path)?;
        let info = store::parse_apk(Path::new(&p))?;
        serde_json::to_value(info).map_err(|e| e.to_string())
    })
}

/// APK'ni virtual omborga o'rnatadi. `abis_json` — qurilma ABI'lari (`["armeabi-v7a","armeabi"]`), afzallik tartibida.
#[no_mangle]
pub extern "C" fn ds_install(apk: *const c_char, root: *const c_char, abis_json: *const c_char) -> *mut c_char {
    respond(|| {
        let apk = cstr(apk)?;
        let root = cstr(root)?;
        let abis: Vec<String> =
            serde_json::from_str(&cstr(abis_json)?).map_err(|e| format!("ABI ro'yxati noto'g'ri: {e}"))?;
        let rec = store::install(Path::new(&apk), Path::new(&root), &abis)?;
        serde_json::to_value(rec).map_err(|e| e.to_string())
    })
}

/// O'rnatilgan paketlar ro'yxati. / Installed packages.
#[no_mangle]
pub extern "C" fn ds_list(root: *const c_char) -> *mut c_char {
    respond(|| {
        let root = cstr(root)?;
        serde_json::to_value(store::list(Path::new(&root))).map_err(|e| e.to_string())
    })
}

/// Paketni (va uning ma'lumotini) o'chiradi. / Removes a package (and its data).
#[no_mangle]
pub extern "C" fn ds_remove(root: *const c_char, pkg: *const c_char) -> *mut c_char {
    respond(|| {
        store::remove(Path::new(&cstr(root)?), &cstr(pkg)?)?;
        Ok(Value::Null)
    })
}

/// Paket ma'lumotlarini tozalaydi (o'zini qoldiradi). / Clears a package's data (keeps the package).
#[no_mangle]
pub extern "C" fn ds_clear_data(root: *const c_char, pkg: *const c_char) -> *mut c_char {
    respond(|| {
        store::clear_data(Path::new(&cstr(root)?), &cstr(pkg)?)?;
        Ok(Value::Null)
    })
}

/// `ds_*` qaytargan satrni bo'shatadi. / Frees a string returned by `ds_*`.
#[no_mangle]
pub extern "C" fn ds_free_string(p: *mut c_char) {
    if !p.is_null() {
        // SAFETY: `p` `to_c` (CString::into_raw) dan kelgan.
        unsafe { drop(CString::from_raw(p)) };
    }
}

#[cfg(test)]
mod ffi_tests {
    use super::*;

    fn call(p: *mut c_char) -> Value {
        let s = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_string();
        ds_free_string(p);
        serde_json::from_str(&s).unwrap()
    }
    fn c(s: &str) -> CString {
        CString::new(s).unwrap()
    }

    #[test]
    fn versiya_va_xato_javoblari() {
        let v = call(ds_version());
        assert_eq!(v["ok"], true);
        assert_eq!(v["data"], VERSION);
        let e = call(ds_parse_apk(std::ptr::null()));
        assert_eq!(e["ok"], false);
        let e = call(ds_parse_apk(c("/yoq/fayl.apk").as_ptr()));
        assert_eq!(e["ok"], false);
        assert!(e["error"].as_str().unwrap().len() > 3);
        let e = call(ds_install(c("/x").as_ptr(), c("/y").as_ptr(), c("emas json").as_ptr()));
        assert_eq!(e["ok"], false);
    }

    #[test]
    fn panic_ilovani_yiqitmaydi() {
        let p = respond(|| -> Result<Value, String> { panic!("sinov") });
        let v = call(p);
        assert_eq!(v["ok"], false);
    }

    #[test]
    fn royxat_bosh_papkada() {
        let d = std::env::temp_dir().join(format!("ds_ffi_{}", std::process::id()));
        let v = call(ds_list(c(d.to_str().unwrap()).as_ptr()));
        assert_eq!(v["ok"], true);
        assert_eq!(v["data"], json!([]));
    }
}
