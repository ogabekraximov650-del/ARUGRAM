//! UZ: saqlash qatlami: xotiradagi tartiblangan xarita + CRC himoyali yozuv jurnali (WAL) + snapshot. Jurnal yozuvi — BITTA atomik paket.
//! EN: storage layer: ordered in-memory map + CRC-protected write-ahead log + snapshot. One log record = one atomic batch.
//! RU: слой хранения: упорядоченная карта в памяти + журнал с CRC + снимок; одна запись журнала = один атомарный пакет.
use crate::crc::crc32;
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::ops::Bound;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Put(Vec<u8>, Vec<u8>),
    Del(Vec<u8>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sync {
    /// UZ: har commit'da fsync (to'liq chidamli). EN: fsync on every commit (fully durable).
    Always,
    /// UZ: fsync yo'q (tez; OS to'satdan o'chsa oxirgi yozuvlar yo'qolishi mumkin). EN: no fsync (fast; recent commits may be lost on power loss).
    Never,
}

pub struct Kv {
    map: BTreeMap<Vec<u8>, Vec<u8>>,
    /// UZ: bo'sh diapazon uchun (BTreeMap teskari diapazonda panika beradi). EN: for empty/inverted ranges (BTreeMap panics on them).
    empty: BTreeMap<Vec<u8>, Vec<u8>>,
    dir: Option<PathBuf>,
    log: Option<File>,
    pub sync: Sync,
    log_bytes: u64,
    /// UZ: jurnal shu hajmdan oshsa avtomatik snapshot. EN: auto-checkpoint threshold.
    pub checkpoint_at: u64,
}

fn encode_batch(ops: &[Op]) -> Vec<u8> {
    let mut b = Vec::with_capacity(64);
    b.extend_from_slice(&(ops.len() as u32).to_le_bytes());
    for op in ops {
        match op {
            Op::Put(k, v) => {
                b.push(1);
                b.extend_from_slice(&(k.len() as u32).to_le_bytes());
                b.extend_from_slice(k);
                b.extend_from_slice(&(v.len() as u32).to_le_bytes());
                b.extend_from_slice(v);
            }
            Op::Del(k) => {
                b.push(2);
                b.extend_from_slice(&(k.len() as u32).to_le_bytes());
                b.extend_from_slice(k);
            }
        }
    }
    b
}

fn decode_batch(buf: &[u8]) -> Option<Vec<Op>> {
    let mut p = 0usize;
    let rd32 = |p: &mut usize| -> Option<usize> {
        let v = u32::from_le_bytes(buf.get(*p..*p + 4)?.try_into().ok()?) as usize;
        *p += 4;
        Some(v)
    };
    let n = rd32(&mut p)?;
    let mut ops = Vec::with_capacity(n.min(1 << 20));
    for _ in 0..n {
        let t = *buf.get(p)?;
        p += 1;
        let kl = rd32(&mut p)?;
        let k = buf.get(p..p + kl)?.to_vec();
        p += kl;
        if t == 1 {
            let vl = rd32(&mut p)?;
            let v = buf.get(p..p + vl)?.to_vec();
            p += vl;
            ops.push(Op::Put(k, v));
        } else if t == 2 {
            ops.push(Op::Del(k));
        } else {
            return None;
        }
    }
    if p == buf.len() { Some(ops) } else { None }
}

fn frame(payload: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(payload.len() + 8);
    f.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    f.extend_from_slice(&crc32(payload).to_le_bytes());
    f.extend_from_slice(payload);
    f
}

/// UZ: fayldan yaroqli yozuvlarni o'qiydi; birinchi buzuq/yarim yozuvda to'xtaydi. Qaytadi: (paketlar, yaroqli bayt uzunligi). EN: reads valid records, stops at the first torn/corrupt one.
fn read_frames(data: &[u8]) -> (Vec<Vec<Op>>, usize) {
    let mut p = 0usize;
    let mut out = vec![];
    while p + 8 <= data.len() {
        let len = u32::from_le_bytes(data[p..p + 4].try_into().unwrap()) as usize;
        let crc = u32::from_le_bytes(data[p + 4..p + 8].try_into().unwrap());
        let Some(payload) = data.get(p + 8..p + 8 + len) else { break };
        if crc32(payload) != crc { break; }
        let Some(ops) = decode_batch(payload) else { break };
        out.push(ops);
        p += 8 + len;
    }
    (out, p)
}

fn sync_dir(dir: &Path) {
    // UZ: katalogni fsync qilish (rename ni mustahkamlaydi); Windows'da ishlamasligi mumkin — e'tibor berilmaydi. EN: best-effort directory fsync.
    if let Ok(d) = File::open(dir) { let _ = d.sync_all(); }
}

impl Kv {
    pub fn memory() -> Kv {
        Kv { map: BTreeMap::new(), empty: BTreeMap::new(), dir: None, log: None, sync: Sync::Never, log_bytes: 0, checkpoint_at: u64::MAX }
    }

    pub fn open(dir: &Path, sync: Sync) -> io::Result<Kv> {
        std::fs::create_dir_all(dir)?;
        let mut kv = Kv { map: BTreeMap::new(), empty: BTreeMap::new(), dir: Some(dir.to_path_buf()), log: None, sync, log_bytes: 0, checkpoint_at: 64 << 20 };
        let snap = dir.join("snapshot.bin");
        if snap.exists() {
            let mut d = vec![];
            File::open(&snap)?.read_to_end(&mut d)?;
            let (batches, ok) = read_frames(&d);
            if ok != d.len() {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "snapshot.bin buzilgan (snapshot is corrupt)"));
            }
            for b in batches { kv.apply_mem(b); }
        }
        let logp = dir.join("data.log");
        let mut d = vec![];
        if logp.exists() { File::open(&logp)?.read_to_end(&mut d)?; }
        let (batches, ok) = read_frames(&d);
        for b in batches { kv.apply_mem(b); }
        let f = OpenOptions::new().create(true).read(true).write(true).open(&logp)?;
        if ok != d.len() {
            // UZ: yarim yozilgan dum — kesib tashlaymiz. EN: drop the torn tail.
            f.set_len(ok as u64)?;
            f.sync_all()?;
        }
        let mut f = f;
        use std::io::Seek;
        f.seek(io::SeekFrom::End(0))?;
        kv.log_bytes = ok as u64;
        kv.log = Some(f);
        Ok(kv)
    }

    fn apply_mem(&mut self, ops: Vec<Op>) {
        for op in ops {
            match op {
                Op::Put(k, v) => { self.map.insert(k, v); }
                Op::Del(k) => { self.map.remove(&k); }
            }
        }
    }

    // ── o'qish / reads ─────────────────────────────────────────────────────────────────────────────
    pub fn get(&self, k: &[u8]) -> Option<&Vec<u8>> { self.map.get(k) }
    pub fn len(&self) -> usize { self.map.len() }
    pub fn is_empty(&self) -> bool { self.map.is_empty() }

    pub fn range<'a>(&'a self, from: Bound<&[u8]>, to: Bound<&[u8]>) -> impl DoubleEndedIterator<Item = (&'a Vec<u8>, &'a Vec<u8>)> + 'a {
        let lo: Bound<Vec<u8>> = match from { Bound::Included(x) => Bound::Included(x.to_vec()), Bound::Excluded(x) => Bound::Excluded(x.to_vec()), Bound::Unbounded => Bound::Unbounded };
        let hi: Bound<Vec<u8>> = match to { Bound::Included(x) => Bound::Included(x.to_vec()), Bound::Excluded(x) => Bound::Excluded(x.to_vec()), Bound::Unbounded => Bound::Unbounded };
        // UZ: teskari yoki bo'sh diapazon (masalan `id > 50 AND id < 10`) — bo'sh natija, panika emas. EN: inverted/empty range yields nothing instead of panicking.
        let bad = match (&lo, &hi) {
            (Bound::Included(a), Bound::Included(b)) => a > b,
            (Bound::Included(a), Bound::Excluded(b)) | (Bound::Excluded(a), Bound::Included(b)) | (Bound::Excluded(a), Bound::Excluded(b)) => a >= b,
            _ => false,
        };
        if bad { self.empty.range::<Vec<u8>, _>(..) } else { self.map.range((lo, hi)) }
    }

    /// UZ: prefiks bo'yicha. EN: all entries whose key starts with `prefix`.
    pub fn prefix<'a>(&'a self, prefix: &[u8]) -> impl DoubleEndedIterator<Item = (&'a Vec<u8>, &'a Vec<u8>)> + 'a {
        let hi = prefix_end(prefix);
        let hi_b = match &hi { Some(h) => Bound::Excluded(h.as_slice()), None => Bound::Unbounded };
        self.range(Bound::Included(prefix), hi_b)
    }

    // ── yozish: xotirada (jurnalsiz) / in-memory writes (undo is the caller's job) ────────────────────
    pub fn put_mem(&mut self, k: Vec<u8>, v: Vec<u8>) -> Option<Vec<u8>> { self.map.insert(k, v) }
    pub fn del_mem(&mut self, k: &[u8]) -> Option<Vec<u8>> { self.map.remove(k) }

    /// UZ: paketni jurnalga BITTA yozuv qilib yozadi (+ fsync). Xotira allaqachon yangilangan bo'ladi. EN: appends one atomic record (+fsync per mode).
    pub fn append(&mut self, ops: &[Op]) -> io::Result<()> {
        if ops.is_empty() { return Ok(()); }
        if let Some(f) = self.log.as_mut() {
            let fr = frame(&encode_batch(ops));
            f.write_all(&fr)?;
            if self.sync == Sync::Always { f.sync_data()?; }
            self.log_bytes += fr.len() as u64;
        }
        if self.log_bytes >= self.checkpoint_at { self.checkpoint()?; }
        Ok(())
    }

    /// UZ: butun holatni snapshot faylga yozib, jurnalni bo'shatadi. Snapshot'dan keyin jurnalni qayta o'ynash zararsiz (oxirgi yozuv g'olib). EN: writes a full snapshot and truncates the log; replaying an old log over a newer snapshot is harmless.
    pub fn checkpoint(&mut self) -> io::Result<()> {
        let Some(dir) = self.dir.clone() else { return Ok(()) };
        let tmp = dir.join("snapshot.tmp");
        {
            let mut f = File::create(&tmp)?;
            let mut batch: Vec<Op> = vec![];
            let mut size = 0usize;
            for (k, v) in &self.map {
                size += k.len() + v.len() + 9;
                batch.push(Op::Put(k.clone(), v.clone()));
                if size >= 1 << 20 {
                    f.write_all(&frame(&encode_batch(&batch)))?;
                    batch.clear();
                    size = 0;
                }
            }
            if !batch.is_empty() { f.write_all(&frame(&encode_batch(&batch)))?; }
            f.sync_all()?;
        }
        std::fs::rename(&tmp, dir.join("snapshot.bin"))?;
        sync_dir(&dir);
        if let Some(f) = self.log.as_mut() {
            use std::io::Seek;
            f.set_len(0)?;
            f.seek(io::SeekFrom::Start(0))?;
            f.sync_all()?;
        }
        self.log_bytes = 0;
        Ok(())
    }

    pub fn log_bytes(&self) -> u64 { self.log_bytes }
}

/// UZ: prefiksdan keyingi birinchi kalit (yuqori chegara). EN: exclusive upper bound for a prefix scan.
pub fn prefix_end(p: &[u8]) -> Option<Vec<u8>> {
    let mut e = p.to_vec();
    while let Some(last) = e.last_mut() {
        if *last < 0xFF { *last += 1; return Some(e); }
        e.pop();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("uzcodersdb_test_{}_{}_{}", n, std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn put(kv: &mut Kv, k: &str, v: &str) {
        kv.put_mem(k.as_bytes().to_vec(), v.as_bytes().to_vec());
        kv.append(&[Op::Put(k.as_bytes().to_vec(), v.as_bytes().to_vec())]).unwrap();
    }

    #[test]
    fn persists_across_reopen() {
        let d = tmpdir("reopen");
        {
            let mut kv = Kv::open(&d, Sync::Always).unwrap();
            put(&mut kv, "a", "1");
            put(&mut kv, "b", "2");
            kv.del_mem(b"a");
            kv.append(&[Op::Del(b"a".to_vec())]).unwrap();
        }
        let kv = Kv::open(&d, Sync::Always).unwrap();
        assert_eq!(kv.get(b"a"), None);
        assert_eq!(kv.get(b"b").unwrap(), b"2");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn torn_tail_is_dropped() {
        let d = tmpdir("torn");
        {
            let mut kv = Kv::open(&d, Sync::Always).unwrap();
            put(&mut kv, "k1", "v1");
            put(&mut kv, "k2", "v2");
        }
        // oxirgi yozuvni yarim qilib kesamiz / chop the last record in half
        let lp = d.join("data.log");
        let len = std::fs::metadata(&lp).unwrap().len();
        let f = OpenOptions::new().write(true).open(&lp).unwrap();
        f.set_len(len - 5).unwrap();
        drop(f);
        let kv = Kv::open(&d, Sync::Always).unwrap();
        assert_eq!(kv.get(b"k1").unwrap(), b"v1");
        assert_eq!(kv.get(b"k2"), None, "yarim yozuv qo'llanmaydi");
        // qayta ochilganda log toza davom etadi
        let mut kv = kv;
        put(&mut kv, "k3", "v3");
        drop(kv);
        let kv = Kv::open(&d, Sync::Always).unwrap();
        assert_eq!(kv.get(b"k3").unwrap(), b"v3");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn corrupt_byte_stops_replay() {
        let d = tmpdir("corrupt");
        {
            let mut kv = Kv::open(&d, Sync::Always).unwrap();
            put(&mut kv, "k1", "v1");
            put(&mut kv, "k2", "v2");
        }
        let lp = d.join("data.log");
        let mut data = std::fs::read(&lp).unwrap();
        let n = data.len();
        data[n - 2] ^= 0xFF; // ikkinchi yozuv ichini buzamiz
        std::fs::write(&lp, &data).unwrap();
        let kv = Kv::open(&d, Sync::Always).unwrap();
        assert_eq!(kv.get(b"k1").unwrap(), b"v1");
        assert_eq!(kv.get(b"k2"), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn checkpoint_then_more_writes() {
        let d = tmpdir("ckpt");
        {
            let mut kv = Kv::open(&d, Sync::Never).unwrap();
            for i in 0..500 { put(&mut kv, &format!("key{:04}", i), &format!("val{}", i)); }
            kv.checkpoint().unwrap();
            assert_eq!(kv.log_bytes(), 0);
            put(&mut kv, "after", "x");
        }
        let kv = Kv::open(&d, Sync::Never).unwrap();
        assert_eq!(kv.len(), 501);
        assert_eq!(kv.get(b"key0123").unwrap(), b"val123");
        assert_eq!(kv.get(b"after").unwrap(), b"x");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn crash_between_snapshot_and_truncate_is_harmless() {
        let d = tmpdir("crash2");
        {
            let mut kv = Kv::open(&d, Sync::Always).unwrap();
            put(&mut kv, "a", "1");
            kv.del_mem(b"a");
            kv.append(&[Op::Del(b"a".to_vec())]).unwrap();
            put(&mut kv, "b", "2");
            let log_before = std::fs::read(d.join("data.log")).unwrap();
            kv.checkpoint().unwrap();
            // "jurnal bo'shatilmay qoldi" holatini taqlid qilamiz / simulate crash before truncation
            std::fs::write(d.join("data.log"), &log_before).unwrap();
        }
        let kv = Kv::open(&d, Sync::Always).unwrap();
        assert_eq!(kv.get(b"a"), None);
        assert_eq!(kv.get(b"b").unwrap(), b"2");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn inverted_range_is_empty_not_panic() {
        let mut kv = Kv::memory();
        for k in [b"a".to_vec(), b"b".to_vec(), b"c".to_vec()] { kv.put_mem(k, vec![]); }
        assert_eq!(kv.range(Bound::Included(b"c".as_slice()), Bound::Included(b"a".as_slice())).count(), 0);
        assert_eq!(kv.range(Bound::Excluded(b"b".as_slice()), Bound::Excluded(b"b".as_slice())).count(), 0);
        assert_eq!(kv.range(Bound::Excluded(b"b".as_slice()), Bound::Included(b"b".as_slice())).count(), 0);
        assert_eq!(kv.range(Bound::Included(b"b".as_slice()), Bound::Included(b"b".as_slice())).count(), 1);
    }

    #[test]
    fn prefix_scan() {
        let mut kv = Kv::memory();
        for k in ["a\0\x01", "a\0\x02", "b\0\x01", "a"] { kv.put_mem(k.as_bytes().to_vec(), vec![]); }
        let got: Vec<_> = kv.prefix(b"a\0").map(|(k, _)| k.clone()).collect();
        assert_eq!(got.len(), 2);
        assert_eq!(prefix_end(b"a\xff"), Some(b"b".to_vec()));
        assert_eq!(prefix_end(&[0xff, 0xff]), None);
    }
}
