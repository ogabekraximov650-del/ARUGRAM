//! UZ: O'zbekcha matn formatlash (ko'rishlar soni, davomiylik, "necha vaqt oldin").
//! EN: Uzbek text formatting (view counts, durations, "time ago").
//! RU: Uzbekskoe formatirovanie teksta (prosmotry, dlitelnost, "skolko nazad").

/// UZ: Songa bo'linadigan qiymat: o'ndan bir bilan ("1,2"); 10 va undan katta bo'lsa butun ("48").
/// EN: scaled value with one decimal ("1,2"), whole number from 10 up ("48").
fn scaled(n: u64, div: u64) -> String {
    let whole = n / div;
    if whole >= 10 {
        return whole.to_string();
    }
    let tenth = (n % div) * 10 / div;
    if tenth == 0 {
        whole.to_string()
    } else {
        format!("{whole},{tenth}")
    }
}

/// UZ: 950 -> "950", 1200 -> "1,2 ming", 48000 -> "48 ming", 2_400_000 -> "2,4 mln".
pub fn count(n: u64) -> String {
    if n < 1_000 {
        n.to_string()
    } else if n < 1_000_000 {
        format!("{} ming", scaled(n, 1_000))
    } else if n < 1_000_000_000 {
        format!("{} mln", scaled(n, 1_000_000))
    } else {
        format!("{} mlrd", scaled(n, 1_000_000_000))
    }
}

/// UZ: 754 -> "12:34", 3725 -> "1:02:05".
pub fn duration(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// UZ: o'tgan soniyalar -> "2 soat oldin".
pub fn ago(secs: u64) -> String {
    const MIN: u64 = 60;
    const HOUR: u64 = 3_600;
    const DAY: u64 = 86_400;
    if secs < MIN {
        "hozirgina".to_string()
    } else if secs < HOUR {
        format!("{} daqiqa oldin", secs / MIN)
    } else if secs < DAY {
        format!("{} soat oldin", secs / HOUR)
    } else if secs < 30 * DAY {
        format!("{} kun oldin", secs / DAY)
    } else if secs < 365 * DAY {
        format!("{} oy oldin", secs / (30 * DAY))
    } else {
        format!("{} yil oldin", secs / (365 * DAY))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sonlar() {
        assert_eq!(count(0), "0");
        assert_eq!(count(950), "950");
        assert_eq!(count(1_000), "1 ming");
        assert_eq!(count(1_200), "1,2 ming");
        assert_eq!(count(48_000), "48 ming");
        assert_eq!(count(999_999), "999 ming");
        assert_eq!(count(1_200_000), "1,2 mln");
        assert_eq!(count(2_400_000), "2,4 mln");
        assert_eq!(count(3_100_000_000), "3,1 mlrd");
    }

    #[test]
    fn davomiylik() {
        assert_eq!(duration(0), "0:00");
        assert_eq!(duration(65), "1:05");
        assert_eq!(duration(754), "12:34");
        assert_eq!(duration(3_725), "1:02:05");
    }

    #[test]
    fn vaqt() {
        assert_eq!(ago(5), "hozirgina");
        assert_eq!(ago(120), "2 daqiqa oldin");
        assert_eq!(ago(7_300), "2 soat oldin");
        assert_eq!(ago(3 * 86_400), "3 kun oldin");
        assert_eq!(ago(65 * 86_400), "2 oy oldin");
        assert_eq!(ago(800 * 86_400), "2 yil oldin");
    }
}
