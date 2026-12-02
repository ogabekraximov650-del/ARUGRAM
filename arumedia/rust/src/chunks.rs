//! UZ: Katta faylni 18 MiB bo'laklarga bo'lish (ARUMEDIATV `vd` tizimi bilan bir xil sxema). Sof mantiq.
//! EN: splitting a big file into 18 MiB chunks (same scheme as the vd system). Pure logic.
//! RU: delenie bolshogo faila na chasti po 18 MiB. Chistaya logika.

/// 18 MiB = 16 ga karrali: shifrni fayldagi istalgan bo'lak boshidan ochish mumkin.
pub const CHUNK: u64 = 18 * 1024 * 1024;
pub const MAX_FILE: u64 = 2 * 1024 * 1024 * 1024;
/// UZ: muqova shifri hisoblagichi videoniki bilan to'qnashmasligi uchun juda uzoq joydan boshlanadi (bir kalit, bir hisoblagich ikki marta ishlatilmaydi).
pub const COVER_OFFSET: u64 = 1 << 40;
pub const COVER_MAX: usize = 256 * 1024;
/// UZ: keshdagi shifrlangan bo'laklarning jami chegarasi.
pub const CACHE_LIMIT: u64 = 2 * 1024 * 1024 * 1024;

pub fn count(size: u64) -> u64 {
    size.div_ceil(CHUNK)
}

/// UZ: `i`-bo'lakning baytlari soni (oxirgisi qolgani).
pub fn length(size: u64, i: u64) -> u64 {
    CHUNK.min(size.saturating_sub(i * CHUNK))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bolaklar_soni() {
        assert_eq!(count(1), 1);
        assert_eq!(count(CHUNK), 1);
        assert_eq!(count(CHUNK + 1), 2);
        assert_eq!(length(CHUNK + 5, 0), CHUNK);
        assert_eq!(length(CHUNK + 5, 1), 5);
        assert_eq!(length(10, 3), 0);
        assert_eq!(CHUNK % 16, 0);
    }

    #[test]
    fn muqova_hisoblagichi_uzoq() {
        assert!(COVER_OFFSET > MAX_FILE * 2);
        assert_eq!(COVER_OFFSET % 16, 0);
    }
}
