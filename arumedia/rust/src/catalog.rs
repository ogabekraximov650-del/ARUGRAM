//! UZ: Namunaviy katalog va qidiruv. Hozircha server yo'q: ro'yxat shu yerda, keyin tarmoq manbasi bilan almashadi.
//! EN: Sample catalog and search. No backend yet: the list lives here and will be swapped for a network source.
//! RU: Primernyi katalog i poisk. Servera poka net: spisok zdes i pozzhe zamenitsya setevym istochnikom.

use crate::fmt;
use serde_json::{json, Value};

/// UZ: 0 — oddiy (16:9) video, 1 — qisqa (vertikal) video.
pub const LONG: i32 = 0;
pub const SHORT: i32 = 1;

pub struct Video {
    pub id: &'static str,
    pub title: &'static str,
    pub channel: &'static str,
    pub views: u64,
    pub secs: u64,
    pub age_secs: u64,
    pub hue: u32,
    pub kind: i32,
}

const H: u64 = 3_600;
const D: u64 = 86_400;

pub const VIDEOS: &[Video] = &[
    Video { id: "v1", title: "Kunning eng sara jangi | 4K", channel: "ARUstudio", views: 1_200_000, secs: 754, age_secs: 2 * H, hue: 20, kind: LONG },
    Video { id: "v2", title: "Bir kunda butun Toshkent bo'ylab", channel: "Safar_uz", views: 480_000, secs: 487, age_secs: D, hue: 210, kind: LONG },
    Video { id: "v3", title: "Yangi qism sharhi: kutilmagan burilish", channel: "KinoTahlil", views: 96_000, secs: 942, age_secs: 3 * D, hue: 150, kind: LONG },
    Video { id: "v4", title: "Eng yaxshi 10 ta sarguzasht anime", channel: "AnimeUz", views: 2_400_000, secs: 1_105, age_secs: 6 * D, hue: 300, kind: LONG },
    Video { id: "v5", title: "Uyda tez va mazali osh tayyorlash", channel: "OshxonaTV", views: 740_000, secs: 612, age_secs: 9 * D, hue: 35, kind: LONG },
    Video { id: "v6", title: "Telefon kamerasi bilan professional suratlar", channel: "FotoDars", views: 58_000, secs: 1_320, age_secs: 14 * D, hue: 260, kind: LONG },
    Video { id: "v7", title: "Rust tilida birinchi ilovamiz", channel: "KodAka", views: 33_000, secs: 2_480, age_secs: 40 * D, hue: 190, kind: LONG },
    Video { id: "v8", title: "Tog'dagi sokin kecha | Chorvoq", channel: "Safar_uz", views: 205_000, secs: 366, age_secs: 70 * D, hue: 120, kind: LONG },
    Video { id: "s1", title: "Eng zo'r lahzalar", channel: "arumedia", views: 2_400_000, secs: 28, age_secs: 5 * H, hue: 10, kind: SHORT },
    Video { id: "s2", title: "Kulgili daqiqa", channel: "KulguTV", views: 880_000, secs: 21, age_secs: 8 * H, hue: 330, kind: SHORT },
    Video { id: "s3", title: "Bir zumda tayyor", channel: "OshxonaTV", views: 1_100_000, secs: 34, age_secs: D, hue: 45, kind: SHORT },
    Video { id: "s4", title: "Sahna ortida", channel: "ARUstudio", views: 310_000, secs: 40, age_secs: 2 * D, hue: 230, kind: SHORT },
    Video { id: "s5", title: "Bir kunlik sayohat", channel: "Safar_uz", views: 96_000, secs: 52, age_secs: 4 * D, hue: 170, kind: SHORT },
    Video { id: "s6", title: "Mashhur qahramon", channel: "AnimeUz", views: 54_000, secs: 19, age_secs: 6 * D, hue: 280, kind: SHORT },
];

/// UZ: kichik harfga o'tkazish (lotin harflari uchun yetarli).
fn norm(s: &str) -> String {
    s.to_lowercase()
}

/// UZ: `kind` bo'yicha ro'yxat; `query` bo'sh bo'lmasa — sarlavha yoki kanal nomida topiladiganlar.
pub fn select(kind: i32, query: &str) -> Vec<&'static Video> {
    let q = norm(query.trim());
    VIDEOS
        .iter()
        .filter(|v| v.kind == kind)
        .filter(|v| q.is_empty() || norm(v.title).contains(&q) || norm(v.channel).contains(&q))
        .collect()
}

pub fn to_json(v: &Video) -> Value {
    json!({
        "id": v.id,
        "title": v.title,
        "channel": v.channel,
        "views_text": fmt::count(v.views),
        "duration_text": fmt::duration(v.secs),
        "age_text": fmt::ago(v.age_secs),
        "hue": v.hue,
        "kind": v.kind,
    })
}

pub fn feed_json(kind: i32, query: &str) -> String {
    let items: Vec<Value> = select(kind, query).into_iter().map(to_json).collect();
    json!({ "items": items }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turlari_ajratiladi() {
        assert!(select(LONG, "").iter().all(|v| v.kind == LONG));
        assert!(select(SHORT, "").iter().all(|v| v.kind == SHORT));
        assert!(select(LONG, "").len() >= 6 && select(SHORT, "").len() >= 4);
    }

    #[test]
    fn qidiruv_katta_kichik_harfni_farqlamaydi() {
        let r = select(LONG, "  TOSHKENT ");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].id, "v2");
        // kanal nomi bo'yicha
        assert!(select(LONG, "safar").len() >= 2);
        assert!(select(LONG, "yo'q bunday narsa").is_empty());
    }

    #[test]
    fn json_tuzilishi() {
        let j: Value = serde_json::from_str(&feed_json(LONG, "kunning")).unwrap_or(Value::Null);
        let first = &j["items"][0];
        assert_eq!(first["views_text"], "1,2 mln");
        assert_eq!(first["duration_text"], "12:34");
        assert_eq!(first["age_text"], "2 soat oldin");
    }

    #[test]
    fn idlar_takrorlanmaydi() {
        let mut ids: Vec<&str> = VIDEOS.iter().map(|v| v.id).collect();
        ids.sort_unstable();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }
}
