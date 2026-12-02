//! UZ: Ample bazasi bilan gaplashish (Hrana "pipeline" JSON): so'rov tanasini yig'ish va javobni o'qish. Sof mantiq — xostda sinaladi.
//! EN: talking to the Ample database (Hrana pipeline JSON): build request bodies and parse replies. Pure logic, unit-tested on host.
//! RU: Obshchenie s bazoi Ample (Hrana pipeline JSON): sborka zaprosa i razbor otveta. Chistaya logika.
use serde_json::{json, Value};

pub fn arg_text(s: &str) -> Value {
    json!({"type": "text", "value": s})
}

pub fn arg_int(i: i64) -> Value {
    json!({"type": "integer", "value": i.to_string()})
}

/// UZ: bir nechta SQL bitta so'rovda (bitta tranzaksiya). Oxirida `close`.
pub fn pipeline_body(stmts: &[(String, Vec<Value>)]) -> Value {
    let mut reqs: Vec<Value> = stmts
        .iter()
        .map(|(sql, args)| json!({"type": "execute", "stmt": {"sql": sql, "args": args}}))
        .collect();
    reqs.push(json!({"type": "close"}));
    json!({"requests": reqs})
}

/// UZ: Hrana qiymatini oddiy JSON qiymatiga: integer (matn ko'rinishida keladi) -> son, text -> matn, null -> null.
fn plain(cell: &Value) -> Value {
    match cell["type"].as_str().unwrap_or("null") {
        "integer" => cell["value"].as_str().and_then(|s| s.parse::<i64>().ok()).map(Value::from).unwrap_or(Value::Null),
        "float" => cell["value"].clone(),
        "text" => cell["value"].clone(),
        _ => Value::Null,
    }
}

/// UZ: `idx`-so'rov natijasi qatorlari. Xato bo'lsa `Err(xabar)`.
pub fn rows(resp: &Value, idx: usize) -> Result<Vec<Vec<Value>>, String> {
    let r = resp["results"].get(idx).ok_or_else(|| "javobda natija yo'q".to_string())?;
    if r["type"] == "error" {
        return Err(r["error"]["message"].as_str().unwrap_or("baza xatosi").to_string());
    }
    let rows = r["response"]["result"]["rows"].as_array().cloned().unwrap_or_default();
    Ok(rows.iter().map(|row| row.as_array().map(|c| c.iter().map(plain).collect()).unwrap_or_default()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tana_oxirida_close() {
        let b = pipeline_body(&[("select 1".to_string(), vec![arg_int(5), arg_text("a")])]);
        let reqs = b["requests"].as_array().cloned().unwrap_or_default();
        assert_eq!(reqs.len(), 2);
        assert_eq!(reqs[0]["stmt"]["args"][0]["value"], "5");
        assert_eq!(reqs[1]["type"], "close");
    }

    #[test]
    fn qatorlar_oqiladi() {
        let resp = json!({"results": [{"type": "ok", "response": {"type": "execute", "result": {
            "cols": [{"name": "a"}, {"name": "b"}, {"name": "c"}],
            "rows": [[{"type": "integer", "value": "42"}, {"type": "text", "value": "x"}, {"type": "null"}]]}}}]});
        let r = rows(&resp, 0).unwrap_or_default();
        assert_eq!(r, vec![vec![json!(42), json!("x"), Value::Null]]);
    }

    #[test]
    fn xato_qaytadi() {
        let resp = json!({"results": [{"type": "error", "error": {"message": "no such table: am_videos"}}]});
        assert_eq!(rows(&resp, 0), Err("no such table: am_videos".to_string()));
        assert!(rows(&resp, 3).is_err());
    }
}
