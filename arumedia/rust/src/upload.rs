//! UZ: Video yuklash mexanizmi (ARUMEDIATV support-chatidagidek): fayl 18 MiB bo'laklarga bo'linadi, har bo'lak bitta kalit bilan AES-128-CTR
//!     shifrlanadi va ketma-ket yuboriladi; worker har bo'lakni Telegram "Storage" kanaliga saqlaydi. Uzilsa shu joydan davom etadi.
//!     Hammasi Rust'da, alohida oqimda; Kotlin faqat holatni so'raydi (`state_json`).
//! EN: upload engine: split into 18 MiB chunks, AES-128-CTR per file key, sent sequentially; resumable; runs on its own thread, the UI only polls state.
//! RU: dvizhok zagruzki: delenie na chasti po 18 MiB, shifrovanie, otpravka po ocheredi, vozobnovlenie; Kotlin tolko oprashivaet sostoyanie.
use crate::chunks::{self, CHUNK, COVER_MAX, COVER_OFFSET, MAX_FILE};
use crate::crypto;
use crate::net;
use crate::state::{core, lock};
use serde_json::{json, Value};
use std::fs::File;
use std::io::Read;
use std::os::unix::fs::FileExt;
use std::os::unix::io::FromRawFd;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[derive(Clone, Default)]
struct UpState {
    phase: &'static str, // "" = bo'sh, "running", "done", "failed"
    done: u64,
    total: u64,
    title: String,
    error: String,
}

fn st() -> &'static Mutex<UpState> {
    static S: OnceLock<Mutex<UpState>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(UpState::default()))
}

fn set(f: impl FnOnce(&mut UpState)) {
    f(&mut lock(st()));
}

/// UZ: ilova uchun holat: `{"phase":"idle|running|done|failed","done":..,"total":..,"title":..,"error":..}`.
pub fn state_json() -> Value {
    let s = lock(st()).clone();
    json!({"phase": if s.phase.is_empty() { "idle" } else { s.phase }, "done": s.done, "total": s.total, "title": s.title, "error": s.error})
}

/// UZ: tugagan (done/failed) holatni bo'shatadi; ishlayotganiga tegmaydi.
pub fn reset() {
    let mut s = lock(st());
    if s.phase != "running" {
        *s = UpState::default();
    }
}

fn random_hex(n: usize) -> Result<String, String> {
    let mut b = vec![0u8; n];
    File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).map_err(|e| format!("tasodifiy son olinmadi: {e}"))?;
    Ok(crypto::hex(&b))
}

pub struct Job {
    pub file: File,
    pub source: String,
    pub size: u64,
    pub title: String,
    pub kind: i64,
    pub secs: i64,
    pub cover: Vec<u8>,
}

/// UZ: yuklashni boshlaydi. `fd` — Kotlin bergan ochiq fayl deskriptori (egaligi Rust'ga o'tadi). `0` — boshlandi, aks holda xato kodi.
pub fn start(fd: i32, source: &str, size: i64, title: &str, kind: i32, secs: i32, cover: &[u8]) -> i32 {
    if fd < 0 || size <= 0 || size as u64 > MAX_FILE {
        return 2;
    }
    {
        let mut s = lock(st());
        if s.phase == "running" {
            return 1;
        }
        *s = UpState { phase: "running", done: 0, total: size as u64, title: title.to_string(), error: String::new() };
    }
    // SAFETY: fd — Kotlin `detachFd()` bergan, faqat bizga tegishli ochiq deskriptor.
    let file = unsafe { File::from_raw_fd(fd) };
    let job = Job { file, source: source.to_string(), size: size as u64, title: title.to_string(), kind: kind as i64, secs: secs as i64, cover: cover.to_vec() };
    std::thread::spawn(move || match run(job) {
        Ok(()) => set(|s| {
            s.phase = "done";
            s.done = s.total;
        }),
        Err(e) => set(|s| {
            s.phase = "failed";
            s.error = e;
        }),
    });
    0
}

fn pending_path() -> Option<std::path::PathBuf> {
    core().map(|c| c.data_dir.join("pending_upload.json"))
}

/// UZ: bo'lakni yuboradi (4 urinish). `Ok(true)` — yuborildi, `Ok(false)` — server allaqachon qabul qilgan (409), `Err` — to'xtatuvchi xato.
fn send_chunk(url: &str, token: &str, buf: &[u8], i: u64) -> Result<bool, String> {
    let mut last = String::new();
    for attempt in 0..4u64 {
        match net::call("PUT", url, token, Some(buf), "application/octet-stream") {
            Ok(r) if r.ok() => return Ok(true),
            Ok(r) => {
                last = r.error();
                if matches!(r.code, 400 | 401 | 422) {
                    return Err(last);
                }
                if r.code == 409 && r.json()["done"].as_u64().unwrap_or(0) > i {
                    return Ok(false);
                }
            }
            Err(e) => last = e,
        }
        std::thread::sleep(Duration::from_millis(1500 * (attempt + 1)));
    }
    Err(if last.is_empty() { "Bo'lak yuborilmadi".into() } else { last })
}

fn run(job: Job) -> Result<(), String> {
    let c = core().ok_or("yadro ishga tushmagan")?;
    let token = c.token();
    if token.is_empty() {
        return Err("Avval tizimga kiring".into());
    }
    // Uzilgan yuklash shu fayl bo'lsa — o'sha kalit va nom bilan davom etadi.
    let pend: Value = pending_path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    let resume = pend["source"].as_str() == Some(job.source.as_str()) && pend["size"].as_u64() == Some(job.size);
    let key_hex = if resume { pend["key"].as_str().unwrap_or("").to_string() } else { random_hex(16)? };
    let key = crypto::key_from_hex(&key_hex).ok_or("kalit noto'g'ri")?;
    let mut init = json!({"size": job.size, "key": key_hex});
    if resume {
        init["name"] = pend["name"].clone();
    }
    let ir = net::json_post(&c.url("/api/up/init"), &token, &init)?;
    if !ir.ok() {
        return Err(ir.error());
    }
    let j = ir.json();
    let name = j["name"].as_str().unwrap_or("").to_string();
    let mut done = j["done"].as_u64().unwrap_or(0);
    if name.is_empty() || j["chunk"].as_u64() != Some(CHUNK) {
        return Err("Server javobi noto'g'ri".into());
    }
    if let Some(p) = pending_path() {
        let _ = std::fs::write(p, json!({"source": job.source, "size": job.size, "key": key_hex, "name": name}).to_string());
    }

    // Muqova (bo'laklardan oldin, faqat yangi yuklashda); xato bo'lsa video muqovasiz yuklanaveradi.
    if done == 0 && !job.cover.is_empty() && job.cover.len() <= COVER_MAX {
        let mut cv = job.cover.clone();
        crypto::apply(&key, COVER_OFFSET, &mut cv);
        let _ = net::call("PUT", &c.url(&format!("/api/up/cover?name={name}")), &token, Some(&cv), "application/octet-stream");
    }

    let total = chunks::count(job.size);
    while done < total {
        set(|s| s.done = done * CHUNK);
        let len = chunks::length(job.size, done) as usize;
        let mut buf = vec![0u8; len];
        job.file.read_exact_at(&mut buf, done * CHUNK).map_err(|e| format!("fayl o'qilmadi: {e}"))?;
        crypto::apply(&key, done * CHUNK, &mut buf);
        let url = c.url(&format!("/api/up/chunk?name={name}&i={done}"));
        let _ = send_chunk(&url, &token, &buf, done)?;
        done += 1;
    }

    let body = json!({"name": name, "title": job.title.trim(), "kind": job.kind, "secs": job.secs});
    let cr = net::json_post(&c.url("/api/up/complete"), &token, &body)?;
    if !cr.ok() {
        return Err(cr.error());
    }
    if let Some(p) = pending_path() {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holat_json_va_reset() {
        reset();
        assert_eq!(state_json()["phase"], "idle");
        set(|s| {
            s.phase = "failed";
            s.error = "x".into();
        });
        assert_eq!(state_json()["phase"], "failed");
        reset();
        assert_eq!(state_json()["phase"], "idle");
        set(|s| s.phase = "running");
        reset(); // ishlayotganiga tegmaydi
        assert_eq!(state_json()["phase"], "running");
        set(|s| *s = UpState::default());
    }

    #[test]
    fn tasodifiy_kalit_32_hex() {
        let k = random_hex(16).unwrap_or_default();
        assert_eq!(k.len(), 32);
        assert!(crypto::key_from_hex(&k).is_some());
        assert_ne!(k, random_hex(16).unwrap_or_default());
    }

    #[test]
    fn yuborish_409_va_400() {
        let a = crate::net::test_server::start(|p, _| if p.contains("conflict") { (409, br#"{"error":"tartib","done":5}"#.to_vec()) } else { (400, br#"{"error":"noto'g'ri"}"#.to_vec()) });
        // server allaqachon qabul qilgan (done > i) — xato emas
        assert_eq!(send_chunk(&format!("{a}/conflict"), "t", b"x", 2), Ok(false));
        // 400 — darhol to'xtaydi
        assert_eq!(send_chunk(&format!("{a}/bad"), "t", b"x", 0), Err("noto'g'ri".to_string()));
    }
}
