//! UZ: HTTP (ureq + rustls): oddiy so'rov va faylga oqim bilan yuklash. Hamma chaqiruv BLOKLAYDI — Kotlin faqat fon oqimidan chaqiradi.
//! EN: HTTP via ureq/rustls: plain requests and streaming download to a file. All calls block.
//! RU: HTTP cherez ureq/rustls: obychnye zaprosy i potokovaya zagruzka v fail.
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

pub struct Resp {
    pub code: u16,
    pub body: Vec<u8>,
}

impl Resp {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.code)
    }

    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).unwrap_or(serde_json::Value::Null)
    }

    /// UZ: serverning `{"error": "..."}` matni yoki `HTTP <kod>`.
    pub fn error(&self) -> String {
        self.json()["error"].as_str().map(str::to_string).unwrap_or_else(|| format!("HTTP {}", self.code))
    }
}

fn agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(120))
            .timeout_write(Duration::from_secs(180))
            .build()
    })
}

fn read_resp(r: ureq::Response) -> Resp {
    let code = r.status();
    let mut body = Vec::new();
    let _ = r.into_reader().take(64 * 1024 * 1024).read_to_end(&mut body);
    Resp { code, body }
}

/// UZ: HTTP so'rov; 4xx/5xx ham `Ok` (kod va tana bilan), faqat tarmoq xatosi `Err`.
pub fn call(method: &str, url: &str, token: &str, body: Option<&[u8]>, ctype: &str) -> Result<Resp, String> {
    let mut rq = agent().request(method, url);
    if !token.is_empty() {
        rq = rq.set("Authorization", &format!("Bearer {token}"));
    }
    let res = match body {
        Some(b) => rq.set("Content-Type", ctype).send_bytes(b),
        None => rq.call(),
    };
    match res {
        Ok(r) | Err(ureq::Error::Status(_, r)) => Ok(read_resp(r)),
        Err(e) => Err(e.to_string()),
    }
}

pub fn json_post(url: &str, token: &str, v: &serde_json::Value) -> Result<Resp, String> {
    call("POST", url, token, Some(v.to_string().as_bytes()), "application/json")
}

/// UZ: faylga oqim bilan yuklaydi (xotiraga to'liq o'qilmaydi), hajmi `expect` ga teng bo'lsagina `dest` ga ko'chiradi.
pub fn download(url: &str, token: &str, expect: u64, dest: &Path) -> Result<(), String> {
    let mut rq = agent().get(url);
    if !token.is_empty() {
        rq = rq.set("Authorization", &format!("Bearer {token}"));
    }
    let r = match rq.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(c, _)) => return Err(format!("server javobi {c}")),
        Err(e) => return Err(e.to_string()),
    };
    if let Some(p) = dest.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let tmp = dest.with_extension("part");
    let n = {
        let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        std::io::copy(&mut r.into_reader(), &mut f).map_err(|e| e.to_string())?
    };
    if n != expect {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("bo'lak hajmi mos emas ({n} != {expect})"));
    }
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())
}

#[cfg(test)]
pub(crate) mod test_server {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// UZ: sinov uchun oddiy HTTP server: har so'rovga `handler(path, req_text)` -> (kod, tana). Manzilni qaytaradi.
    pub fn start(handler: impl Fn(&str, &str) -> (u16, Vec<u8>) + Send + 'static) -> String {
        let l = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = format!("http://{}", l.local_addr().expect("addr"));
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let mut buf = vec![0u8; 65536];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
                let (code, body) = handler(&path, &req);
                let head = format!("HTTP/1.1 {code} X\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&body);
            }
        });
        addr
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oddiy_sorov_va_xato_kodi() {
        let a = test_server::start(|p, req| {
            if p == "/ok" {
                assert!(req.to_lowercase().contains("authorization: bearer tok"));
                (200, br#"{"x":1}"#.to_vec())
            } else {
                (401, br#"{"error":"kirish kerak"}"#.to_vec())
            }
        });
        let r = call("GET", &format!("{a}/ok"), "tok", None, "").unwrap_or(Resp { code: 0, body: vec![] });
        assert!(r.ok() && r.json()["x"] == 1);
        let r = call("GET", &format!("{a}/no"), "", None, "").unwrap_or(Resp { code: 0, body: vec![] });
        assert_eq!(r.code, 401);
        assert_eq!(r.error(), "kirish kerak");
    }

    #[test]
    fn faylga_yuklash_hajmni_tekshiradi() {
        let a = test_server::start(|_, _| (200, vec![7u8; 1000]));
        let d = std::env::temp_dir().join(format!("am-net-{}", std::process::id()));
        let f = d.join("x.bin");
        assert!(download(&format!("{a}/f"), "", 1000, &f).is_ok());
        assert_eq!(std::fs::read(&f).map(|v| v.len()).unwrap_or(0), 1000);
        let g = d.join("y.bin");
        assert!(download(&format!("{a}/f"), "", 999, &g).is_err());
        assert!(!g.exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
