//! UZ: qiymat turlari, qator kodlash va tartibni saqlovchi kalit kodlash. EN: values, row encoding and order-preserving key encoding. RU: значения, кодирование строк и ключей.
use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Value {
    pub fn is_null(&self) -> bool { matches!(self, Value::Null) }

    pub fn as_f64(&self) -> Option<f64> {
        match self { Value::Int(i) => Some(*i as f64), Value::Real(r) => Some(*r), _ => None }
    }

    /// UZ: SQL "rost" qiymati (NULL va 0 yolg'on). EN: SQL truthiness (NULL and 0 are false).
    pub fn truthy(&self) -> bool {
        match self { Value::Null => false, Value::Int(i) => *i != 0, Value::Real(r) => *r != 0.0, Value::Text(s) => s.parse::<f64>().map(|x| x != 0.0).unwrap_or(false), Value::Blob(_) => false }
    }

    fn class(&self) -> u8 {
        match self { Value::Null => 0, Value::Int(_) | Value::Real(_) => 1, Value::Text(_) => 2, Value::Blob(_) => 3 }
    }
}

/// UZ: to'liq tartib (saralash uchun, NULL birinchi). EN: total order for sorting (NULL first, then numbers, text, blobs).
pub fn total_cmp(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x.cmp(y),
        (Value::Text(x), Value::Text(y)) => x.cmp(y),
        (Value::Blob(x), Value::Blob(y)) => x.cmp(y),
        _ if a.class() != b.class() => a.class().cmp(&b.class()),
        _ => match (a.as_f64(), b.as_f64()) { (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal), _ => Ordering::Equal },
    }
}

/// UZ: SQL taqqoslash: NULL bilan natija yo'q. EN: SQL comparison: None when either side is NULL.
pub fn sql_cmp(a: &Value, b: &Value) -> Option<Ordering> {
    if a.is_null() || b.is_null() { None } else { Some(total_cmp(a, b)) }
}

// ── qator kodlash / row encoding ──────────────────────────────────────────────────────────────────────
// UZ: ixcham format: o'zgaruvchan uzunlikdagi butun sonlar (zigzag varint); rowid-ustuni qatorda saqlanmaydi (kalitdan olinadi).
// EN: compact format: zigzag varints; the rowid alias column is not stored (taken from the key).
fn put_varint(out: &mut Vec<u8>, mut x: u64) {
    while x >= 0x80 { out.push((x as u8) | 0x80); x >>= 7; }
    out.push(x as u8);
}

#[inline]
fn get_varint(buf: &[u8], p: &mut usize) -> Option<u64> {
    let mut x = 0u64;
    let mut shift = 0u32;
    loop {
        let b = *buf.get(*p)?;
        *p += 1;
        x |= ((b & 0x7F) as u64) << shift;
        if b & 0x80 == 0 { return Some(x); }
        shift += 7;
        if shift > 63 { return None; }
    }
}

pub fn encode_row(vals: &[Value], skip: Option<usize>, out: &mut Vec<u8>) {
    put_varint(out, vals.len() as u64);
    for (i, v) in vals.iter().enumerate() {
        if Some(i) == skip { out.push(0); continue; }
        match v {
            Value::Null => out.push(0),
            Value::Int(n) => { out.push(1); put_varint(out, ((*n << 1) ^ (*n >> 63)) as u64); }
            Value::Real(r) => { out.push(2); out.extend_from_slice(&r.to_le_bytes()); }
            Value::Text(s) => { out.push(3); put_varint(out, s.len() as u64); out.extend_from_slice(s.as_bytes()); }
            Value::Blob(b) => { out.push(4); put_varint(out, b.len() as u64); out.extend_from_slice(b); }
        }
    }
}

/// UZ: qatorni `out`ga o'qiydi; `want` — kerakli ustunlar maskasi (kerak bo'lmaganlari Null, matn/blob ajratilmaydi). EN: decodes into `out`, materialising only the columns in `want`.
pub fn decode_row_into(buf: &[u8], want: Option<u64>, out: &mut Vec<Value>) -> bool {
    out.clear();
    let mut p = 0usize;
    let Some(n) = get_varint(buf, &mut p) else { return false };
    let n = n as usize;
    // UZ: kerakli eng oxirgi ustundan keyingilarini o'qimaymiz (erta to'xtash). EN: stop after the last wanted column.
    let last = match want { Some(0) => Some(None), Some(m) if m >> 63 == 0 => Some(Some(63 - m.leading_zeros() as usize)), _ => None };
    if let Some(None) = last { return true; }
    for i in 0..n {
        if let Some(Some(l)) = last { if i > l { return true; } }
        let Some(&t) = buf.get(p) else { return false };
        p += 1;
        let keep = want.map_or(true, |m| m & (1u64 << i.min(63)) != 0);
        match t {
            0 => out.push(Value::Null),
            1 => {
                let Some(z) = get_varint(buf, &mut p) else { return false };
                out.push(if keep { Value::Int(((z >> 1) as i64) ^ -((z & 1) as i64)) } else { Value::Null });
            }
            2 => {
                let Some(b) = buf.get(p..p + 8) else { return false };
                p += 8;
                out.push(if keep { Value::Real(f64::from_le_bytes(b.try_into().unwrap())) } else { Value::Null });
            }
            3 | 4 => {
                let Some(l) = get_varint(buf, &mut p) else { return false };
                let l = l as usize;
                let Some(d) = buf.get(p..p.saturating_add(l)) else { return false };
                p += l;
                if !keep { out.push(Value::Null); }
                else if t == 3 { match std::str::from_utf8(d) { Ok(s) => out.push(Value::Text(s.to_owned())), Err(_) => return false } }
                else { out.push(Value::Blob(d.to_vec())); }
            }
            _ => return false,
        }
    }
    p == buf.len()
}

pub fn decode_row(buf: &[u8]) -> Option<Vec<Value>> {
    let mut out = Vec::new();
    if decode_row_into(buf, None, &mut out) { Some(out) } else { None }
}

// ── kalit kodlash / order-preserving key encoding ─────────────────────────────────────────────────────
pub fn rowid_key(id: i64) -> [u8; 8] { ((id as u64) ^ (1u64 << 63)).to_be_bytes() }
pub fn rowid_from_key(b: &[u8]) -> i64 { (u64::from_be_bytes(b.try_into().unwrap_or([0; 8])) ^ (1u64 << 63)) as i64 }

/// UZ: qiymatni baytlarga shunday yozadiki, bayt tartibi qiymat tartibiga teng bo'ladi. Butun va haqiqiy son bir xil "son" sinfida (f64 sifatida). EN: bytes sort like values; ints and reals share one numeric class.
pub fn key_encode(v: &Value, out: &mut Vec<u8>) {
    match v {
        Value::Null => out.push(0),
        Value::Int(_) | Value::Real(_) => {
            out.push(1);
            let f = v.as_f64().unwrap_or(0.0);
            let bits = f.to_bits();
            let t = if bits >> 63 == 1 { !bits } else { bits | (1 << 63) };
            out.extend_from_slice(&t.to_be_bytes());
        }
        Value::Text(s) => { out.push(2); esc(s.as_bytes(), out); }
        Value::Blob(b) => { out.push(3); esc(b, out); }
    }
}

fn esc(b: &[u8], out: &mut Vec<u8>) {
    for &x in b {
        if x == 0 { out.extend_from_slice(&[0, 0xFF]); } else { out.push(x); }
    }
    out.extend_from_slice(&[0, 0]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_round_trip() {
        let r = vec![Value::Null, Value::Int(-5), Value::Real(2.5), Value::Text("salom".into()), Value::Blob(vec![0, 1, 255])];
        let mut b = vec![];
        encode_row(&r, None, &mut b);
        assert_eq!(decode_row(&b).unwrap(), r);
        assert!(decode_row(&b[..b.len() - 1]).is_none());
    }

    fn k(v: Value) -> Vec<u8> { let mut o = vec![]; key_encode(&v, &mut o); o }

    #[test]
    fn key_order_matches_value_order() {
        let vals = vec![Value::Null, Value::Int(-100), Value::Real(-0.5), Value::Int(0), Value::Real(0.25), Value::Int(7), Value::Text("a".into()), Value::Text("a\0b".into()), Value::Text("ab".into()), Value::Blob(vec![1])];
        for i in 0..vals.len() {
            for j in 0..vals.len() {
                assert_eq!(k(vals[i].clone()).cmp(&k(vals[j].clone())), total_cmp(&vals[i], &vals[j]), "{:?} vs {:?}", vals[i], vals[j]);
            }
        }
    }

    #[test]
    fn rowid_order() {
        let ids = [i64::MIN, -3, -1, 0, 1, 42, i64::MAX];
        for w in ids.windows(2) { assert!(rowid_key(w[0]) < rowid_key(w[1])); }
        assert_eq!(rowid_from_key(&rowid_key(-77)), -77);
    }
}
