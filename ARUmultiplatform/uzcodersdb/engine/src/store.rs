//! UZ: tartiblangan saqlash — bargli (leaf) bloklarga o'ralgan B+daraxt ko'rinishi. Har bir blokda yozuvlar zich (kalit+qiymat bitta xotira bo'lagida), shuning uchun xotira kam va skanerlash tez.
//! EN: ordered storage — a B+tree-like structure of packed leaf blocks. Entries live contiguously inside a leaf (key+value in one buffer), so memory overhead is small and scans are cache friendly.
//! RU: упорядоченное хранилище — B+-подобная структура из плотных листовых блоков; записи лежат подряд, поэтому памяти мало, а сканирование быстрое.
#[cfg(test)]
use std::collections::BTreeMap;
use std::ops::Bound;

/// UZ: bargdagi "tirik" baytlar shu chegaradan oshsa blok ikkiga bo'linadi. EN: a leaf splits when its live bytes exceed this.
const LEAF_MAX: usize = 8 * 1024;

#[derive(Default, Clone)]
struct Leaf {
    /// UZ: yozuvlar: [klen varint][vlen varint][kalit][qiymat]; o'chirilgan/almashgan yozuvlar "axlat" bo'lib qoladi. EN: entries; replaced/deleted ones remain as garbage until compaction.
    data: Vec<u8>,
    /// UZ: kalit bo'yicha tartiblangan yozuv boshlanishlari. EN: entry start offsets, sorted by key.
    offs: Vec<u32>,
    live: usize,
}

#[inline]
fn put_var(out: &mut Vec<u8>, mut x: usize) {
    while x >= 0x80 { out.push((x as u8) | 0x80); x >>= 7; }
    out.push(x as u8);
}

#[inline]
fn get_var(b: &[u8], p: &mut usize) -> usize {
    let mut x = 0usize;
    let mut s = 0;
    loop {
        let c = b[*p];
        *p += 1;
        x |= ((c & 0x7F) as usize) << s;
        if c & 0x80 == 0 { return x; }
        s += 7;
    }
}

impl Leaf {
    #[inline]
    fn entry(&self, i: usize) -> (&[u8], &[u8]) {
        let mut p = self.offs[i] as usize;
        let kl = get_var(&self.data, &mut p);
        let vl = get_var(&self.data, &mut p);
        (&self.data[p..p + kl], &self.data[p + kl..p + kl + vl])
    }
    #[inline]
    fn key(&self, i: usize) -> &[u8] {
        let mut p = self.offs[i] as usize;
        let kl = get_var(&self.data, &mut p);
        let _ = get_var(&self.data, &mut p);
        &self.data[p..p + kl]
    }
    fn entry_size(&self, i: usize) -> usize {
        let s = self.offs[i] as usize;
        let mut p = s;
        let kl = get_var(&self.data, &mut p);
        let vl = get_var(&self.data, &mut p);
        p - s + kl + vl
    }
    /// UZ: Ok(i) — topildi; Err(i) — kiritish o'rni. EN: binary search.
    fn find(&self, k: &[u8]) -> Result<usize, usize> {
        let n = self.offs.len();
        // UZ: ketma-ket qo'shish: kalit oxirgisidan katta bo'lsa — qidirmaymiz. EN: append fast path.
        if n > 0 && self.key(n - 1) < k { return Err(n); }
        let (mut lo, mut hi) = (0usize, n);
        while lo < hi {
            let mid = (lo + hi) / 2;
            match self.key(mid).cmp(k) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => return Ok(mid),
            }
        }
        Err(lo)
    }
    /// UZ: birinchi i: pred(key_i) false (pred "chap tomonda" uchun to'g'ri). EN: partition point by predicate on keys.
    fn part(&self, pred: impl Fn(&[u8]) -> bool) -> usize {
        let (mut lo, mut hi) = (0usize, self.offs.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if pred(self.key(mid)) { lo = mid + 1 } else { hi = mid }
        }
        lo
    }
    fn append(&mut self, k: &[u8], v: &[u8]) -> u32 {
        let off = self.data.len() as u32;
        put_var(&mut self.data, k.len());
        put_var(&mut self.data, v.len());
        self.data.extend_from_slice(k);
        self.data.extend_from_slice(v);
        self.live += self.data.len() - off as usize;
        off
    }
    fn compact(&mut self) {
        let mut nd = Vec::with_capacity(self.live + self.live / 8 + 64);
        for i in 0..self.offs.len() {
            let s = self.offs[i] as usize;
            let sz = self.entry_size(i);
            self.offs[i] = nd.len() as u32;
            nd.extend_from_slice(&self.data[s..s + sz]);
        }
        self.data = nd;
    }
    fn maybe_compact(&mut self) {
        if self.data.len() > self.live + (self.live / 2).max(2048) { self.compact(); }
    }
    /// UZ: [from..) yozuvlarni yangi bargga ko'chiradi. EN: moves entries [from..) into a new leaf.
    fn split_off(&mut self, from: usize) -> Leaf {
        let mut r = Leaf::default();
        for i in from..self.offs.len() {
            let (k, v) = self.entry(i);
            let off = r.append(k, v);
            r.offs.push(off);
        }
        let removed: usize = (from..self.offs.len()).map(|i| self.entry_size(i)).sum();
        self.live -= removed;
        self.offs.truncate(from);
        self.compact();
        r.data.shrink_to(r.live + r.live / 8 + 64);
        r
    }
}

pub struct Store {
    leaves: Vec<Leaf>,
    /// UZ: bo'luvchi kalitlar (har bargning pastki chegarasi) bitta arenada — qidirish keshga qulay. EN: leaf separator keys (lower bounds) packed in one arena for cache-friendly search.
    seps: Vec<(u32, u32)>,
    arena: Vec<u8>,
    arena_live: usize,
    len: usize,
}

impl Default for Store {
    fn default() -> Self { Store::new() }
}

impl Store {
    pub fn new() -> Store {
        Store { leaves: vec![Leaf::default()], seps: vec![(0, 0)], arena: Vec::new(), arena_live: 0, len: 0 }
    }

    pub fn len(&self) -> usize { self.len }
    pub fn is_empty(&self) -> bool { self.len == 0 }

    #[inline]
    fn sep(&self, i: usize) -> &[u8] {
        let (o, l) = self.seps[i];
        &self.arena[o as usize..(o + l) as usize]
    }

    /// UZ: `k` tegishli barg indeksi (separator <= k bo'lgan oxirgisi). EN: index of the leaf that owns `k`.
    #[inline]
    fn leaf_idx(&self, k: &[u8]) -> usize {
        let (mut lo, mut hi) = (1usize, self.seps.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.sep(mid) <= k { lo = mid + 1 } else { hi = mid }
        }
        lo - 1
    }

    fn add_sep(&mut self, at: usize, key: &[u8]) {
        let off = self.arena.len() as u32;
        self.arena.extend_from_slice(key);
        self.arena_live += key.len();
        self.seps.insert(at, (off, key.len() as u32));
    }

    fn drop_sep(&mut self, at: usize) {
        let (_, l) = self.seps.remove(at);
        self.arena_live -= l as usize;
        if self.arena.len() > 2 * self.arena_live + 4096 {
            let mut na = Vec::with_capacity(self.arena_live + 64);
            for s in self.seps.iter_mut() {
                let o = s.0 as usize;
                s.0 = na.len() as u32;
                na.extend_from_slice(&self.arena[o..o + s.1 as usize]);
            }
            self.arena = na;
        }
    }

    pub fn get(&self, k: &[u8]) -> Option<&[u8]> {
        let l = &self.leaves[self.leaf_idx(k)];
        match l.find(k) { Ok(i) => Some(l.entry(i).1), Err(_) => None }
    }

    /// UZ: kiritadi/almashtiradi; eski qiymatni qaytaradi. EN: inserts or replaces; returns the old value.
    pub fn insert(&mut self, k: &[u8], v: &[u8]) -> Option<Box<[u8]>> {
        let last = self.leaves.len() - 1;
        // UZ: ketma-ket qo'shishda oxirgi bargni to'g'ridan-to'g'ri tanlaymiz. EN: sequential appends pick the last leaf directly.
        let idx = if last > 0 && self.sep(last) <= k { last } else { self.leaf_idx(k) };
        let mut new_leaf: Option<Leaf> = None;
        let old;
        {
            let l = &mut self.leaves[idx];
            match l.find(k) {
                Ok(i) => {
                    let (_, ov) = l.entry(i);
                    old = Some(Box::<[u8]>::from(ov));
                    if ov.len() == v.len() {
                        // UZ: o'sha joyning o'zida yangilaymiz. EN: same size — overwrite in place.
                        let mut p = l.offs[i] as usize;
                        let kl = get_var(&l.data, &mut p);
                        let _ = get_var(&l.data, &mut p);
                        let start = p + kl;
                        l.data[start..start + v.len()].copy_from_slice(v);
                    } else {
                        let sz = l.entry_size(i);
                        l.live -= sz;
                        let off = l.append(k, v);
                        l.offs[i] = off;
                        l.maybe_compact();
                    }
                }
                Err(i) => {
                    old = None;
                    let off = l.append(k, v);
                    l.offs.insert(i, off);
                    self.len += 1;
                    if l.live > LEAF_MAX && l.offs.len() >= 2 {
                        // UZ: oxiriga qo'shishda faqat oxirgisini yangi bargga o'tkazamiz — bloklar to'la qoladi. EN: append pattern: move only the last entry so blocks stay full.
                        let at = if i + 1 == l.offs.len() { l.offs.len() - 1 } else { l.offs.len() / 2 };
                        new_leaf = Some(l.split_off(at));
                    } else {
                        l.maybe_compact();
                    }
                }
            }
        }
        if let Some(r) = new_leaf {
            let sep: Vec<u8> = r.entry(0).0.to_vec();
            self.leaves.insert(idx + 1, r);
            self.add_sep(idx + 1, &sep);
        }
        old
    }

    pub fn remove(&mut self, k: &[u8]) -> Option<Box<[u8]>> {
        let idx = self.leaf_idx(k);
        let l = &mut self.leaves[idx];
        let i = l.find(k).ok()?;
        let old = Some(Box::<[u8]>::from(l.entry(i).1));
        let sz = l.entry_size(i);
        l.live -= sz;
        l.offs.remove(i);
        self.len -= 1;
        if l.offs.is_empty() {
            l.data = Vec::new();
            if idx > 0 {
                // UZ: bo'sh barg olib tashlanadi; uning oralig'i oldingi bargga o'tadi. EN: empty leaf is dropped; its range merges into the previous leaf.
                self.leaves.remove(idx);
                self.drop_sep(idx);
            }
        } else {
            l.maybe_compact();
        }
        old
    }

    pub fn range<'a>(&'a self, from: Bound<&[u8]>, to: Bound<&[u8]>) -> Iter<'a> {
        // UZ: teskari/bo'sh diapazon — bo'sh natija. EN: inverted/empty range yields nothing.
        let bad = match (&from, &to) {
            (Bound::Included(a), Bound::Included(b)) => a > b,
            (Bound::Included(a), Bound::Excluded(b)) | (Bound::Excluded(a), Bound::Included(b)) | (Bound::Excluded(a), Bound::Excluded(b)) => a >= b,
            _ => false,
        };
        let own = |b: Bound<&[u8]>| match b { Bound::Included(x) => Bound::Included(x.to_vec()), Bound::Excluded(x) => Bound::Excluded(x.to_vec()), Bound::Unbounded => Bound::Unbounded };
        if bad {
            return Iter { leaves: [].iter(), lo: Bound::Unbounded, hi: Bound::Unbounded, front: None, back: None };
        }
        let s = match &from { Bound::Unbounded => 0, Bound::Included(k) | Bound::Excluded(k) => self.leaf_idx(k) };
        let e = match &to { Bound::Unbounded => self.leaves.len() - 1, Bound::Included(k) | Bound::Excluded(k) => self.leaf_idx(k) };
        let leaves = if s <= e { self.leaves[s..=e].iter() } else { [].iter() };
        Iter { leaves, lo: own(from), hi: own(to), front: None, back: None }
    }

    pub fn prefix<'a>(&'a self, prefix: &[u8]) -> Iter<'a> {
        let hi = crate::kv::prefix_end(prefix);
        let hb = match &hi { Some(h) => Bound::Excluded(h.as_slice()), None => Bound::Unbounded };
        self.range(Bound::Included(prefix), hb)
    }
}

struct Cur<'a> { leaf: &'a Leaf, i: usize, end: usize }

pub struct Iter<'a> {
    leaves: std::slice::Iter<'a, Leaf>,
    lo: Bound<Vec<u8>>,
    hi: Bound<Vec<u8>>,
    front: Option<Cur<'a>>,
    back: Option<Cur<'a>>,
}

impl<'a> Iter<'a> {
    fn window(&self, leaf: &'a Leaf) -> Cur<'a> {
        let i = match &self.lo {
            Bound::Unbounded => 0,
            Bound::Included(k) => leaf.part(|x| x < &k[..]),
            Bound::Excluded(k) => leaf.part(|x| x <= &k[..]),
        };
        let end = match &self.hi {
            Bound::Unbounded => leaf.offs.len(),
            Bound::Included(k) => leaf.part(|x| x <= &k[..]),
            Bound::Excluded(k) => leaf.part(|x| x < &k[..]),
        };
        Cur { leaf, i, end: end.max(i) }
    }
}

impl<'a> Iterator for Iter<'a> {
    type Item = (&'a [u8], &'a [u8]);
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(c) = &mut self.front {
                if c.i < c.end { let r = c.leaf.entry(c.i); c.i += 1; return Some(r); }
                self.front = None;
            }
            match self.leaves.next() {
                Some(l) => self.front = Some(self.window(l)),
                None => {
                    // UZ: qolgani orqa kursorda. EN: the rest is in the back cursor.
                    if let Some(c) = &mut self.back {
                        if c.i < c.end { let r = c.leaf.entry(c.i); c.i += 1; return Some(r); }
                    }
                    return None;
                }
            }
        }
    }
}

impl<'a> DoubleEndedIterator for Iter<'a> {
    fn next_back(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(c) = &mut self.back {
                if c.i < c.end { c.end -= 1; return Some(c.leaf.entry(c.end)); }
                self.back = None;
            }
            match self.leaves.next_back() {
                Some(l) => self.back = Some(self.window(l)),
                None => {
                    if let Some(c) = &mut self.front {
                        if c.i < c.end { c.end -= 1; return Some(c.leaf.entry(c.end)); }
                    }
                    return None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bd(x: &Bound<Vec<u8>>) -> Bound<&[u8]> {
        match x { Bound::Included(v) => Bound::Included(v.as_slice()), Bound::Excluded(v) => Bound::Excluded(v.as_slice()), Bound::Unbounded => Bound::Unbounded }
    }

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    }

    fn key(r: &mut Rng, space: u64) -> Vec<u8> {
        let n = r.next() % space;
        let mut k = n.to_be_bytes()[5..].to_vec();
        if r.next() % 7 == 0 { k.extend_from_slice(&[0, 255, 3]); }
        k
    }

    #[test]
    fn matches_btreemap_model() {
        for seed in 1..=12u64 {
            let mut r = Rng(0x9E37_79B9 ^ seed.wrapping_mul(0x1234_5678_9ABC));
            let mut s = Store::new();
            let mut m: BTreeMap<Vec<u8>, Vec<u8>> = BTreeMap::new();
            let space = if seed % 3 == 0 { 50 } else { 4000 };
            for step in 0..20_000 {
                let k = key(&mut r, space);
                let op = r.next() % 10;
                if op < 6 {
                    let vl = (r.next() % if seed % 4 == 0 { 3000 } else { 40 }) as usize;
                    let v: Vec<u8> = (0..vl).map(|j| (j as u8) ^ (step as u8)).collect();
                    let a = s.insert(&k, &v).map(|b| b.to_vec());
                    assert_eq!(a, m.insert(k, v));
                } else if op < 9 {
                    assert_eq!(s.remove(&k).map(|b| b.to_vec()), m.remove(&k));
                } else {
                    assert_eq!(s.get(&k).map(|x| x.to_vec()), m.get(&k).cloned());
                }
                assert_eq!(s.len(), m.len());
                if step % 997 == 0 {
                    let all: Vec<_> = s.range(Bound::Unbounded, Bound::Unbounded).map(|(a, b)| (a.to_vec(), b.to_vec())).collect();
                    let want: Vec<_> = m.iter().map(|(a, b)| (a.clone(), b.clone())).collect();
                    assert_eq!(all, want);
                    let rev: Vec<_> = s.range(Bound::Unbounded, Bound::Unbounded).rev().map(|(a, _)| a.to_vec()).collect();
                    assert_eq!(rev, want.iter().rev().map(|x| x.0.clone()).collect::<Vec<_>>());
                    for _ in 0..20 {
                        let (a, b) = (key(&mut r, space), key(&mut r, space));
                        let mk = |x: &Vec<u8>, t: u64| match t % 3 { 0 => Bound::Included(x.clone()), 1 => Bound::Excluded(x.clone()), _ => Bound::Unbounded };
                        let (ta, tb) = (r.next(), r.next());
                        let (la, lb) = (mk(&a, ta), mk(&b, tb));
                        let bad = match (&la, &lb) {
                            (Bound::Included(x), Bound::Included(y)) => x > y,
                            (Bound::Included(x), Bound::Excluded(y)) | (Bound::Excluded(x), Bound::Included(y)) | (Bound::Excluded(x), Bound::Excluded(y)) => x >= y,
                            _ => false,
                        };
                        let want: Vec<Vec<u8>> = if bad { vec![] } else { m.range((la.clone(), lb.clone())).map(|(k, _)| k.clone()).collect() };
                        let got: Vec<Vec<u8>> = s.range(bd(&la), bd(&lb)).map(|(k, _)| k.to_vec()).collect();
                        assert_eq!(got, want, "seed {seed} range");
                        let gotr: Vec<Vec<u8>> = s.range(bd(&la), bd(&lb)).rev().map(|(k, _)| k.to_vec()).collect();
                        assert_eq!(gotr, want.iter().rev().cloned().collect::<Vec<_>>());
                        // aralash: oldin va orqadan / mixed ends
                        let mut it = s.range(bd(&la), bd(&lb));
                        let mut mixed = vec![];
                        let mut front = true;
                        loop {
                            let x = if front { it.next() } else { it.next_back() };
                            match x { Some((k, _)) => mixed.push(k.to_vec()), None => break }
                            front = !front;
                        }
                        let mut sorted = mixed.clone();
                        sorted.sort();
                        assert_eq!(sorted, want, "aralash iteratsiya hammasini bir marta beradi");
                    }
                }
            }
        }
    }

    #[test]
    fn sequential_appends_keep_blocks_full() {
        let mut s = Store::new();
        for i in 0..50_000u64 { s.insert(&i.to_be_bytes(), &[7u8; 24]); }
        // 50k * ~(2+8+24) = 1.7MB; bloklar to'la bo'lsa ~ 210 ta barg
        assert!(s.leaves.len() < 300, "barglar soni: {}", s.leaves.len());
        assert_eq!(s.len(), 50_000);
    }
}
