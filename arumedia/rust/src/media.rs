//! UZ: Ko'rish: shifrlangan 18 MiB bo'laklarni serverdan BIR marta yuklab diskka saqlash (2 GiB gacha), keyingisini oldindan yuklash va
//!     istalgan joydan (seek) AES-128-CTR bilan ochib berish. Pleyer faqat tayyor baytni oladi. Muqova ham shu yerda.
//! EN: Playback: fetch encrypted 18 MiB chunks once, keep them on disk (<= 2 GiB), prefetch the next one and decrypt on demand at any offset.
//! RU: Prosmotr: zagruzka zashifrovannykh chastei, kesh na diske, predzagruzka i rasshifrovka s lyubogo smeshcheniya.
use crate::chunks::{self, CACHE_LIMIT, CHUNK, COVER_MAX, COVER_OFFSET};
use crate::crypto::{self, Key};
use crate::net;
use crate::state::{core, lock};
use std::collections::HashMap;
use std::os::unix::fs::FileExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub struct Media {
    name: String,
    key: Key,
    size: u64,
}

static HANDLES: OnceLock<Mutex<HashMap<i64, Arc<Media>>>> = OnceLock::new();
static NEXT: AtomicI64 = AtomicI64::new(1);
static LOCKS: OnceLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = OnceLock::new();

fn handles() -> &'static Mutex<HashMap<i64, Arc<Media>>> {
    HANDLES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn chunk_path(name: &str, i: u64) -> Option<PathBuf> {
    core().map(|c| c.cache_dir.join("chunks").join(format!("{name}_{i}.bin")))
}

/// UZ: xavfsiz nom (harf, raqam, '_').
fn name_ok(n: &str) -> bool {
    !n.is_empty() && n.len() <= 40 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// UZ: ochiq (kalit, hajm, nom) uchun tutqich. `< 0` — xato.
pub fn open(name: &str, key_hex: &str, size: u64) -> i64 {
    let Some(key) = crypto::key_from_hex(key_hex) else { return -1 };
    if !name_ok(name) || size == 0 || size > chunks::MAX_FILE {
        return -2;
    }
    let h = NEXT.fetch_add(1, Ordering::Relaxed);
    lock(handles()).insert(h, Arc::new(Media { name: name.to_string(), key, size }));
    h
}

pub fn close(h: i64) {
    lock(handles()).remove(&h);
}

/// UZ: bo'lak diskda bo'lmasa yuklaydi (bir bo'lak — bitta yuklash, boshqalar kutadi). Yo'lni qaytaradi.
fn ensure(name: &str, size: u64, i: u64) -> Result<PathBuf, String> {
    let path = chunk_path(name, i).ok_or("yadro ishga tushmagan")?;
    let want = chunks::length(size, i);
    let ready = |p: &PathBuf| std::fs::metadata(p).map(|m| m.len() == want).unwrap_or(false);
    if ready(&path) {
        return Ok(path);
    }
    let lk = lock(LOCKS.get_or_init(|| Mutex::new(HashMap::new()))).entry(format!("{name}_{i}")).or_default().clone();
    let _g = lock(&lk);
    if ready(&path) {
        return Ok(path);
    }
    let c = core().ok_or("yadro ishga tushmagan")?;
    let token = c.token();
    if token.is_empty() {
        return Err("kirish kerak".into());
    }
    net::download(&c.url(&format!("/api/chunk?name={name}&i={i}")), &token, want, &path)?;
    trim();
    Ok(path)
}

/// UZ: keshdagi bo'laklar jami `CACHE_LIMIT` dan oshsa eng eskilari o'chadi.
fn trim() {
    let Some(c) = core() else { return };
    let Ok(rd) = std::fs::read_dir(c.cache_dir.join("chunks")) else { return };
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = rd
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "bin"))
        .filter_map(|e| e.metadata().ok().map(|m| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path())))
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort();
    for (_, len, p) in files {
        if total <= CACHE_LIMIT {
            break;
        }
        total -= len;
        let _ = std::fs::remove_file(p);
    }
}

fn prefetch(name: &str, size: u64, i: u64) {
    if i >= chunks::count(size) || chunk_path(name, i).is_some_and(|p| p.is_file()) {
        return;
    }
    let n = name.to_string();
    std::thread::spawn(move || {
        let _ = ensure(&n, size, i);
    });
}

/// UZ: `pos` dan boshlab `buf` ni TO'LDIRADI (shifri ochilgan), bo'lak chegarasida to'xtaydi. `0` — fayl tugadi. Qaytadi: baytlar soni.
pub fn read(h: i64, pos: u64, buf: &mut [u8]) -> Result<usize, String> {
    let m = lock(handles()).get(&h).cloned().ok_or("tutqich yo'q")?;
    if pos >= m.size || buf.is_empty() {
        return Ok(0);
    }
    let (ci, in_chunk) = (pos / CHUNK, pos % CHUNK);
    let want = (buf.len() as u64).min(chunks::length(m.size, ci) - in_chunk).min(m.size - pos) as usize;
    let path = ensure(&m.name, m.size, ci)?;
    if in_chunk * 10 > chunks::length(m.size, ci) * 4 {
        prefetch(&m.name, m.size, ci + 1);
    }
    let f = std::fs::File::open(&path).map_err(|e| e.to_string())?;
    f.read_exact_at(&mut buf[..want], in_chunk).map_err(|e| e.to_string())?;
    crypto::apply(&m.key, pos, &mut buf[..want]);
    Ok(want)
}

/// UZ: muqova (JPEG): serverdan shifrlangan holda olinadi, diskda shifrlangan saqlanadi, qaytishda ochiladi.
pub fn thumb(name: &str, key_hex: &str) -> Result<Vec<u8>, String> {
    let key = crypto::key_from_hex(key_hex).ok_or("kalit noto'g'ri")?;
    if !name_ok(name) {
        return Err("nom noto'g'ri".into());
    }
    let c = core().ok_or("yadro ishga tushmagan")?;
    let path = c.cache_dir.join("thumbs").join(format!("{name}.bin"));
    let mut data = std::fs::read(&path).ok().filter(|d| !d.is_empty());
    if data.is_none() {
        let r = net::call("GET", &c.url(&format!("/api/thumb?name={name}")), &c.token(), None, "")?;
        if !r.ok() || r.body.is_empty() || r.body.len() > COVER_MAX {
            return Err(r.error());
        }
        if let Some(p) = path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::write(&path, &r.body);
        data = Some(r.body);
    }
    let mut d = data.unwrap_or_default();
    crypto::apply(&key, COVER_OFFSET, &mut d);
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("am-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        crate::state::init("http://127.0.0.1:1", d.to_str().unwrap_or("."), d.to_str().unwrap_or("."));
        d
    }

    /// UZ: keshdagi (oldindan yozilgan) shifrlangan bo'laklardan, bo'lak chegarasi orqali o'tib, aynan asl matn o'qiladi.
    #[test]
    fn bolaklar_chegarasida_oqish() {
        let d = setup();
        let c = core().expect("core");
        let name = "vid_utest_0000000000000001";
        let key_hex = "2881149cfae813ccffb92ad95ad9edcd";
        let key = crypto::key_from_hex(key_hex).unwrap_or_default();
        let size = CHUNK + 1000;
        let plain: Vec<u8> = (0..size).map(|i| (i.wrapping_mul(2654435761) >> 7) as u8).collect();
        let mut enc = plain.clone();
        crypto::apply(&key, 0, &mut enc);
        let dir = c.cache_dir.join("chunks");
        std::fs::create_dir_all(&dir).ok();
        std::fs::write(dir.join(format!("{name}_0.bin")), &enc[..CHUNK as usize]).ok();
        std::fs::write(dir.join(format!("{name}_1.bin")), &enc[CHUNK as usize..]).ok();

        let h = open(name, key_hex, size);
        assert!(h > 0);
        let mut b = vec![0u8; 100];
        // bo'lak ichida
        assert_eq!(read(h, 5, &mut b).unwrap_or(0), 100);
        assert_eq!(b, plain[5..105]);
        // chegarada: faqat birinchi bo'lak oxirigacha (10 bayt), keyin ikkinchidan
        let p = CHUNK - 10;
        assert_eq!(read(h, p, &mut b).unwrap_or(0), 10);
        assert_eq!(b[..10], plain[p as usize..CHUNK as usize]);
        assert_eq!(read(h, CHUNK, &mut b).unwrap_or(0), 100);
        assert_eq!(b, plain[CHUNK as usize..CHUNK as usize + 100]);
        // fayl oxiri
        let mut big = vec![0u8; 5000];
        assert_eq!(read(h, size - 7, &mut big).unwrap_or(0), 7);
        assert_eq!(big[..7], plain[(size - 7) as usize..]);
        assert_eq!(read(h, size, &mut big).unwrap_or(1), 0);
        close(h);
        assert!(read(h, 0, &mut b).is_err());
        let _ = d;
    }

    #[test]
    fn notogri_kirishlar() {
        assert!(open("../x", "2881149cfae813ccffb92ad95ad9edcd", 10) < 0);
        assert!(open("ok_name", "qisqa", 10) < 0);
        assert!(open("ok_name", "2881149cfae813ccffb92ad95ad9edcd", 0) < 0);
    }
}
