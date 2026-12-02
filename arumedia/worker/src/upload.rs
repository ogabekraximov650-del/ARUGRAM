//! UZ: Video yuklash: telefon faylni 18 MiB bo'laklarga bo'ladi, har bo'lakni (AES-128-CTR, bitta kalit butun fayl uchun) shifrlab yuboradi;
//!     worker har bo'lakni Telegram "Storage" kanaliga hujjat qilib saqlaydi (ARUMEDIATV support-chat tizimidagidek). Sof mantiq — xostda sinaladi.
//! EN: Video upload: the phone splits the file into 18 MiB chunks, encrypts each (AES-128-CTR, one key per file) and sends it; the worker
//!     stores each chunk as a document in the Telegram storage channel. Pure logic, unit-tested on host.
//! RU: Zagruzka video: telefon delit fail na chasti po 18 MiB, shifruet (AES-128-CTR) i otpravlyaet; worker khranit kazhduyu chast v Telegram.
use crate::auth::sha256_hex;

/// UZ: bo'lak o'lchami: 18 MiB = 16 ga karrali, shu sabab shifrni faylning istalgan joyidan ochish mumkin.
pub const CHUNK: i64 = 18 * 1024 * 1024;
/// UZ: muqova (JPEG) eng ko'pi 256 KB. Shifrlash hisoblagichi videoniki bilan TO'QNASHMASLIGI uchun juda uzoq joydan boshlanadi (`COVER_OFFSET`).
pub const COVER_MAX: usize = 256 * 1024;
/// UZ: eng katta fayl: 2 GiB.
pub const MAX_SIZE: i64 = 2 * 1024 * 1024 * 1024;

pub fn chunks_of(size: i64) -> i64 {
    (size + CHUNK - 1) / CHUNK
}

/// UZ: `i`-bo'lakning baytlari soni (oxirgisi qolgani).
pub fn chunk_len(size: i64, i: i64) -> i64 {
    CHUNK.min(size - i * CHUNK)
}

/// UZ: AES-128 kaliti: 32 ta o'n oltilik belgi.
pub fn valid_key(k: &str) -> bool {
    k.len() == 32 && k.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn ids(csv: &str) -> Vec<&str> {
    csv.split(',').filter(|s| !s.is_empty()).collect()
}

/// UZ: fayl nomi `vid_<foydalanuvchi>_<tasodifiy 16>` (<= 40 belgi — video ID sifatida ham ishlatiladi).
pub fn new_name(uid: &str, rnd_hex: &str) -> String {
    format!("vid_{uid}_{}", &rnd_hex[..16.min(rnd_hex.len())])
}

/// UZ: nom shu foydalanuvchiniki va xavfsiz belgilardan iborat.
pub fn name_ok(name: &str, uid: &str) -> bool {
    name.starts_with(&format!("vid_{uid}_")) && name.len() <= 40 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// UZ: Telegram'dagi hujjat nomi.
pub fn doc_name(name: &str, i: i64) -> String {
    format!("{name}_{:03}.bin", i + 1)
}

/// UZ: muqovaning Telegram'dagi hujjat nomi.
pub fn cover_doc_name(name: &str) -> String {
    format!("{name}_cover.bin")
}

/// UZ: muqova rangi (0..359) fayl nomidan.
pub fn hue_of(name: &str) -> i64 {
    i64::from_str_radix(&sha256_hex(name)[..4], 16).unwrap_or(0) % 360
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bolaklar_soni() {
        assert_eq!(chunks_of(1), 1);
        assert_eq!(chunks_of(CHUNK), 1);
        assert_eq!(chunks_of(CHUNK + 1), 2);
        assert_eq!(chunk_len(CHUNK + 5, 0), CHUNK);
        assert_eq!(chunk_len(CHUNK + 5, 1), 5);
        assert_eq!(CHUNK % 16, 0);
    }

    #[test]
    fn kalit_va_nom() {
        assert!(valid_key("0123456789abcdef0123456789ABCDEF"));
        assert!(!valid_key("xyz"));
        let n = new_name("u0123456789abcdef", "00112233445566778899aabbccddeeff");
        assert_eq!(n, "vid_u0123456789abcdef_0011223344556677");
        assert!(n.len() <= 40);
        assert!(name_ok(&n, "u0123456789abcdef"));
        assert!(!name_ok(&n, "u9999999999999999"));
        assert!(!name_ok("vid_u0123456789abcdef_../x", "u0123456789abcdef"));
        assert_eq!(doc_name("a", 0), "a_001.bin");
        assert_eq!(ids("a,b,,c").len(), 3);
        assert!(hue_of("a") < 360);
    }
}
