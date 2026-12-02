//! UZ: Worker lentasi (`{"items":[...]}`, xom raqamlar) ga o'zbekcha matnlar qo'shadi: ko'rishlar soni, davomiylik, "necha vaqt oldin".
//! EN: decorates the worker feed (raw numbers) with Uzbek text: view count, duration, "time ago".
//! RU: dobavlyaet k lente worker uzbekskie teksty: prosmotry, dlitelnost, "skolko nazad".
use crate::fmt;
use serde_json::{json, Value};

/// UZ: `raw` — worker javobi; `now_ms` — hozirgi vaqt (ms). Buzuq matn — bo'sh ro'yxat.
pub fn decorate(raw: &str, now_ms: u64) -> String {
    let v: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    let items: Vec<Value> = v["items"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|mut it| {
            let views = it["views"].as_u64().unwrap_or(0);
            let secs = it["secs"].as_u64().unwrap_or(0);
            let created = it["created_at"].as_u64().unwrap_or(0);
            it["views_text"] = json!(fmt::count(views));
            it["duration_text"] = json!(fmt::duration(secs));
            it["age_text"] = json!(fmt::ago(now_ms.saturating_sub(created) / 1000));
            it
        })
        .collect();
    json!({ "items": items }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matnlar_qoshiladi() {
        let raw = r#"{"items":[{"id":"v1","title":"T","channel":"K","views":1200000,"secs":754,"created_at":1000,"hue":10,"kind":0}]}"#;
        let j: Value = serde_json::from_str(&decorate(raw, 1000 + 2 * 3_600_000)).unwrap_or(Value::Null);
        let it = &j["items"][0];
        assert_eq!(it["views_text"], "1,2 mln");
        assert_eq!(it["duration_text"], "12:34");
        assert_eq!(it["age_text"], "2 soat oldin");
        assert_eq!(it["title"], "T");
    }

    #[test]
    fn buzuq_matn_bosh_royxat() {
        assert_eq!(decorate("", 0), r#"{"items":[]}"#);
        assert_eq!(decorate("{xato", 0), r#"{"items":[]}"#);
        assert_eq!(decorate(r#"{"error":"x"}"#, 0), r#"{"items":[]}"#);
    }
}
