//! UZ: CRC-32 (IEEE) — jurnal yozuvlarining butunligini tekshirish. EN: CRC-32 (IEEE) for log record integrity. RU: CRC-32 для проверки целостности журнала.

const fn make_tables() -> [[u32; 256]; 8] {
    let mut t = [[0u32; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut j = 0;
        while j < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            j += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut i = 0;
    while i < 256 {
        let mut c = t[0][i];
        let mut k = 1;
        while k < 8 {
            c = t[0][(c & 0xff) as usize] ^ (c >> 8);
            t[k][i] = c;
            k += 1;
        }
        i += 1;
    }
    t
}

static TABLES: [[u32; 256]; 8] = make_tables();

/// UZ: "slicing-by-8" — bir vaqtda 8 bayt (oddiy bayt-bayt usuldan ~5 baravar tez). EN: slicing-by-8, ~5x faster than bytewise.
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    let mut chunks = data.chunks_exact(8);
    for ch in &mut chunks {
        let a = u32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]) ^ c;
        let b = u32::from_le_bytes([ch[4], ch[5], ch[6], ch[7]]);
        c = TABLES[7][(a & 0xff) as usize] ^ TABLES[6][((a >> 8) & 0xff) as usize] ^ TABLES[5][((a >> 16) & 0xff) as usize] ^ TABLES[4][(a >> 24) as usize]
            ^ TABLES[3][(b & 0xff) as usize] ^ TABLES[2][((b >> 8) & 0xff) as usize] ^ TABLES[1][((b >> 16) & 0xff) as usize] ^ TABLES[0][(b >> 24) as usize];
    }
    for &b in chunks.remainder() {
        c = TABLES[0][((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    !c
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
        // UZ: uzun kirishda ham sekin variant bilan mos. EN: long input agrees with the bytewise reference.
        let d: Vec<u8> = (0..1000u32).map(|i| (i * 31 + 7) as u8).collect();
        let mut c = !0u32;
        for &b in &d { c = TABLES[0][((c ^ b as u32) & 0xff) as usize] ^ (c >> 8); }
        assert_eq!(crc32(&d), !c);
    }
}
