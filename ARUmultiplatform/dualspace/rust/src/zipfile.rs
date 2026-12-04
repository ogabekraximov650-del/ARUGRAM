//! UZ: Minimal ZIP/APK o'quvchi (markaziy katalog + deflate). APK imzo bloki uchun xom ofsetlarni ham beradi.
//! EN: Minimal ZIP/APK reader (central directory + deflate). Also exposes raw offsets for the APK signing block.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Bitta yozuv hajmi chegarasi (buzuq/yomon fayldan himoya). / Per-entry size cap (guards against hostile files).
const MAX_ENTRY: u64 = 1 << 30;

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub method: u16,
    pub flags: u16,
    pub comp_size: u64,
    pub size: u64,
    pub local_off: u64,
}

pub struct Zip {
    file: File,
    pub entries: Vec<Entry>,
    pub cd_offset: u64,
    pub len: u64,
}

fn u16le(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32le(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

impl Zip {
    pub fn open(path: &Path) -> Result<Zip, String> {
        let mut file = File::open(path).map_err(|e| format!("fayl ochilmadi: {e}"))?;
        let len = file.metadata().map_err(|e| format!("fayl o'lchami: {e}"))?.len();
        if len < 22 {
            return Err("ZIP emas (fayl juda kichik)".into());
        }
        // End Of Central Directory — faylning oxirgi 64 KB + 22 baytida.
        let tail_len = len.min(65_557);
        file.seek(SeekFrom::Start(len - tail_len)).map_err(|e| e.to_string())?;
        let mut tail = vec![0u8; tail_len as usize];
        file.read_exact(&mut tail).map_err(|e| e.to_string())?;
        let mut eocd = None;
        let mut i = tail.len() - 22;
        loop {
            if u32le(&tail, i) == 0x0605_4b50 {
                eocd = Some(i);
                break;
            }
            if i == 0 {
                break;
            }
            i -= 1;
        }
        let e = eocd.ok_or("ZIP emas (EOCD topilmadi)")?;
        let total = u16le(&tail, e + 10) as usize;
        let cd_size = u32le(&tail, e + 12) as u64;
        let cd_offset = u32le(&tail, e + 16) as u64;
        if total == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_offset == 0xFFFF_FFFF {
            return Err("ZIP64 qo'llanmaydi".into());
        }
        if cd_offset.checked_add(cd_size).map_or(true, |end| end > len) {
            return Err("markaziy katalog fayldan tashqarida".into());
        }
        file.seek(SeekFrom::Start(cd_offset)).map_err(|e| e.to_string())?;
        let mut cd = vec![0u8; cd_size as usize];
        file.read_exact(&mut cd).map_err(|e| e.to_string())?;

        let mut entries = Vec::with_capacity(total);
        let mut p = 0usize;
        for _ in 0..total {
            if p + 46 > cd.len() || u32le(&cd, p) != 0x0201_4b50 {
                return Err("markaziy katalog buzuq".into());
            }
            let flags = u16le(&cd, p + 8);
            let method = u16le(&cd, p + 10);
            let comp_size = u32le(&cd, p + 20) as u64;
            let size = u32le(&cd, p + 24) as u64;
            let n = u16le(&cd, p + 28) as usize;
            let m = u16le(&cd, p + 30) as usize;
            let k = u16le(&cd, p + 32) as usize;
            let local_off = u32le(&cd, p + 42) as u64;
            if p + 46 + n + m + k > cd.len() {
                return Err("markaziy katalog yozuvi kesilgan".into());
            }
            let name = String::from_utf8_lossy(&cd[p + 46..p + 46 + n]).into_owned();
            entries.push(Entry { name, method, flags, comp_size, size, local_off });
            p += 46 + n + m + k;
        }
        Ok(Zip { file, entries, cd_offset, len })
    }

    pub fn find(&self, name: &str) -> Option<Entry> {
        self.entries.iter().find(|e| e.name == name).cloned()
    }

    /// Xom o'qish (imzo bloki uchun). / Raw read (for the signing block).
    pub fn read_at(&mut self, off: u64, n: usize) -> Result<Vec<u8>, String> {
        if off.checked_add(n as u64).map_or(true, |e| e > self.len) {
            return Err("o'qish fayldan tashqarida".into());
        }
        self.file.seek(SeekFrom::Start(off)).map_err(|e| e.to_string())?;
        let mut v = vec![0u8; n];
        self.file.read_exact(&mut v).map_err(|e| e.to_string())?;
        Ok(v)
    }

    fn data_offset(&mut self, e: &Entry) -> Result<u64, String> {
        let h = self.read_at(e.local_off, 30)?;
        if u32le(&h, 0) != 0x0403_4b50 {
            return Err(format!("mahalliy sarlavha buzuq: {}", e.name));
        }
        Ok(e.local_off + 30 + u16le(&h, 26) as u64 + u16le(&h, 28) as u64)
    }

    /// Yozuvni to'liq o'qiydi (kerak bo'lsa ochadi). / Reads (and inflates) an entry fully.
    pub fn read(&mut self, e: &Entry) -> Result<Vec<u8>, String> {
        if e.flags & 1 != 0 {
            return Err(format!("shifrlangan yozuv: {}", e.name));
        }
        if e.size > MAX_ENTRY || e.comp_size > MAX_ENTRY {
            return Err(format!("yozuv juda katta: {}", e.name));
        }
        let off = self.data_offset(e)?;
        let raw = self.read_at(off, e.comp_size as usize)?;
        match e.method {
            0 => Ok(raw),
            8 => {
                let out = miniz_oxide::inflate::decompress_to_vec(&raw)
                    .map_err(|err| format!("deflate xatosi ({}): {:?}", e.name, err))?;
                if out.len() as u64 != e.size {
                    return Err(format!("o'lcham mos emas: {}", e.name));
                }
                Ok(out)
            }
            m => Err(format!("qo'llanmaydigan siqish usuli {m}: {}", e.name)),
        }
    }

    pub fn read_by_name(&mut self, name: &str) -> Result<Vec<u8>, String> {
        let e = self.find(name).ok_or_else(|| format!("yozuv topilmadi: {name}"))?;
        self.read(&e)
    }

    /// Yozuvni diskka yozadi. / Writes an entry to disk.
    pub fn extract(&mut self, e: &Entry, dest: &Path) -> Result<u64, String> {
        let data = self.read(e)?;
        let mut f = File::create(dest).map_err(|er| format!("{}: {er}", dest.display()))?;
        f.write_all(&data).map_err(|er| er.to_string())?;
        f.sync_all().ok();
        Ok(data.len() as u64)
    }
}

/// Sinov uchun: oddiy ZIP yig'ish (stored yoki deflate'siz). / Test helper: builds a simple stored ZIP.
#[cfg(test)]
pub mod testutil {
    pub fn crc32(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
        }
        !c
    }

    /// `files`: (nom, baytlar, deflate'mi). `pre_cd`: markaziy katalogdan oldin qo'yiladigan xom baytlar (imzo bloki).
    pub fn build_zip(files: &[(&str, Vec<u8>, bool)], pre_cd: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for (name, data, deflate) in files {
            let off = out.len() as u32;
            let (method, body) = if *deflate {
                (8u16, miniz_oxide::deflate::compress_to_vec(data, 6))
            } else {
                (0u16, data.clone())
            };
            let crc = crc32(data);
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&[0u8; 4]);
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&body);

            cd.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&method.to_le_bytes());
            cd.extend_from_slice(&[0u8; 4]);
            cd.extend_from_slice(&crc.to_le_bytes());
            cd.extend_from_slice(&(body.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(name.len() as u16).to_le_bytes());
            cd.extend_from_slice(&[0u8; 12]);
            cd.extend_from_slice(&off.to_le_bytes());
            cd.extend_from_slice(name.as_bytes());
        }
        out.extend_from_slice(pre_cd);
        let cd_off = out.len() as u32;
        out.extend_from_slice(&cd);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&[0u8; 4]);
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&(cd.len() as u32).to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::*;
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("ds_zip_{}_{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn stored_va_deflate_yozuvlar_oqiladi() {
        let big: Vec<u8> = (0..5000u32).map(|i| (i % 7) as u8).collect();
        let z = build_zip(&[("a.txt", b"salom".to_vec(), false), ("dir/b.bin", big.clone(), true)], &[]);
        let p = tmp("rw").join("t.zip");
        std::fs::write(&p, z).unwrap();
        let mut zip = Zip::open(&p).unwrap();
        assert_eq!(zip.entries.len(), 2);
        assert_eq!(zip.read_by_name("a.txt").unwrap(), b"salom");
        assert_eq!(zip.read_by_name("dir/b.bin").unwrap(), big);
        assert!(zip.read_by_name("yoq").is_err());
    }

    #[test]
    fn zip_emas_xato_beradi() {
        let p = tmp("bad").join("x.zip");
        std::fs::write(&p, vec![7u8; 100]).unwrap();
        assert!(Zip::open(&p).is_err());
        std::fs::write(&p, b"kichik").unwrap();
        assert!(Zip::open(&p).is_err());
    }

    #[test]
    fn kesilgan_katalog_xato_beradi() {
        let mut z = build_zip(&[("a", b"x".to_vec(), false)], &[]);
        let n = z.len();
        z[n - 6] = 0xFF; // cd_size kattalashtiriladi
        let p = tmp("cut").join("c.zip");
        std::fs::write(&p, z).unwrap();
        assert!(Zip::open(&p).is_err());
    }
}
