//! UZ: AES-128-CTR (nol IV, 128 bitli big-endian hisoblagich fayl bo'ylab davom etadi): istalgan joydan shifrlash/ochish. Shifrlash va ochish bir xil amal.
//! EN: AES-128-CTR with a zero IV; the counter runs along the file so any offset can be (de)crypted directly. Encrypt and decrypt are the same operation.
//! RU: AES-128-CTR s nulevym IV; schetchik idet po faylu, mozhno rabotat s lyubogo smeshcheniya.
use aes::Aes128;
use ctr::cipher::generic_array::GenericArray;
use ctr::cipher::{KeyIvInit, StreamCipher, StreamCipherSeek};
use ctr::Ctr128BE;

pub type Key = [u8; 16];

/// UZ: 32 ta o'n oltilik belgi -> 16 bayt kalit.
pub fn key_from_hex(h: &str) -> Option<Key> {
    if h.len() != 32 || !h.is_ascii() {
        return None;
    }
    let mut k = [0u8; 16];
    for (i, b) in k.iter_mut().enumerate() {
        *b = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(k)
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// UZ: `buf` ni faylning `offset` baytidan boshlab joyida shifrlaydi/ochadi.
pub fn apply(key: &Key, offset: u64, buf: &mut [u8]) {
    let iv = [0u8; 16];
    let mut c = Ctr128BE::<Aes128>::new(GenericArray::from_slice(key), GenericArray::from_slice(&iv));
    c.seek(offset);
    c.apply_keystream(buf);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kalit_hexdan() {
        assert_eq!(key_from_hex("000102030405060708090a0b0c0d0e0f"), Some([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]));
        assert_eq!(key_from_hex("xyz"), None);
        assert_eq!(key_from_hex(&"g".repeat(32)), None);
    }

    /// NIST SP 800-38A F.5.1 (AES-128-CTR): kutubxona ma'nosini tekshirish (boshlang'ich hisoblagich bilan).
    #[test]
    fn nist_vektori() {
        let key = key_from_hex("2b7e151628aed2a6abf7158809cf4f3c").unwrap_or_default();
        let iv: [u8; 16] = [0xf0, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xfb, 0xfc, 0xfd, 0xfe, 0xff];
        let mut c = Ctr128BE::<Aes128>::new(GenericArray::from_slice(&key), GenericArray::from_slice(&iv));
        let mut b = [0x6b, 0xc1, 0xbe, 0xe2, 0x2e, 0x40, 0x9f, 0x96, 0xe9, 0x3d, 0x7e, 0x11, 0x73, 0x93, 0x17, 0x2a];
        c.apply_keystream(&mut b);
        assert_eq!(hex(&b), "874d6191b620e3261bef6864990db6ce");
    }

    #[test]
    fn joydan_ochish_butunga_teng() {
        let key = key_from_hex("2881149cfae813ccffb92ad95ad9edcd").unwrap_or_default();
        let plain: Vec<u8> = (0..5000u32).map(|i| (i * 31) as u8).collect();
        let mut whole = plain.clone();
        apply(&key, 0, &mut whole);
        // istalgan joydan (16 ga karrali bo'lmasa ham)
        for off in [0usize, 16, 17, 100, 1234, 4999] {
            let mut part = plain[off..].to_vec();
            apply(&key, off as u64, &mut part);
            assert_eq!(part, whole[off..], "offset {off}");
        }
        // qayta qo'llash asl matnni beradi
        apply(&key, 0, &mut whole);
        assert_eq!(whole, plain);
    }
}
