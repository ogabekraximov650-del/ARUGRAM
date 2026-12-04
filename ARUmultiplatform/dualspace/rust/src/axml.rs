//! UZ: Android ikkilik XML (AndroidManifest.xml) tahlilchisi. Paket, versiya, ruxsatlar, komponentlar, ishga tushirish activity'si.
//! EN: Android binary XML (AndroidManifest.xml) parser. Package, version, permissions, components, launcher activity.

use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Component {
    /// activity | activity-alias | service | receiver | provider
    pub kind: String,
    pub name: String,
    pub exported: Option<bool>,
    pub process: Option<String>,
    pub authorities: Option<String>,
    pub launcher: bool,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Manifest {
    pub package: String,
    pub version_code: i64,
    pub version_name: String,
    pub min_sdk: i64,
    pub target_sdk: i64,
    pub shared_user_id: Option<String>,
    pub application_class: Option<String>,
    pub label: Option<String>,
    pub process: Option<String>,
    pub extract_native_libs: Option<bool>,
    pub permissions: Vec<String>,
    pub components: Vec<Component>,
}

impl Manifest {
    /// Birinchi ishga tushirish (MAIN+LAUNCHER) activity'si. / First MAIN+LAUNCHER activity.
    pub fn launcher_activity(&self) -> Option<&Component> {
        self.components
            .iter()
            .find(|c| c.launcher && (c.kind == "activity" || c.kind == "activity-alias"))
    }
}

#[derive(Debug, Clone)]
enum Val {
    Str(String),
    Int(i64),
    Bool(bool),
    Ref,
    Other,
}

fn u16le(b: &[u8], o: usize) -> Result<u16, String> {
    b.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]])).ok_or_else(|| "AXML: kesilgan".to_string())
}
fn u32le(b: &[u8], o: usize) -> Result<u32, String> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| "AXML: kesilgan".to_string())
}

fn read_utf8_len(b: &[u8], p: &mut usize) -> Result<usize, String> {
    let a = *b.get(*p).ok_or("AXML: satr kesilgan")? as usize;
    *p += 1;
    if a & 0x80 != 0 {
        let c = *b.get(*p).ok_or("AXML: satr kesilgan")? as usize;
        *p += 1;
        Ok(((a & 0x7F) << 8) | c)
    } else {
        Ok(a)
    }
}

fn parse_pool(b: &[u8], start: usize) -> Result<Vec<String>, String> {
    let count = u32le(b, start + 8)? as usize;
    let flags = u32le(b, start + 16)?;
    let strings_start = u32le(b, start + 20)? as usize;
    let utf8 = flags & 0x100 != 0;
    if count > 1_000_000 {
        return Err("AXML: satrlar juda ko'p".into());
    }
    let hsize = u16le(b, start + 2)? as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let off = u32le(b, start + hsize + i * 4)? as usize;
        let mut p = start + strings_start + off;
        if utf8 {
            let _chars = read_utf8_len(b, &mut p)?;
            let n = read_utf8_len(b, &mut p)?;
            let s = b.get(p..p + n).ok_or("AXML: satr kesilgan")?;
            out.push(String::from_utf8_lossy(s).into_owned());
        } else {
            let mut n = u16le(b, p)? as usize;
            p += 2;
            if n & 0x8000 != 0 {
                n = ((n & 0x7FFF) << 16) | u16le(b, p)? as usize;
                p += 2;
            }
            let raw = b.get(p..p + n * 2).ok_or("AXML: satr kesilgan")?;
            let units: Vec<u16> = raw.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            out.push(String::from_utf16_lossy(&units));
        }
    }
    Ok(out)
}

/// Atribut resurs ID'si -> ma'lum nom (zararsizlantirilgan manifestlar uchun). / Attr resource id -> known name.
fn known_attr(id: u32) -> Option<&'static str> {
    Some(match id {
        0x0101_0001 => "label",
        0x0101_0003 => "name",
        0x0101_0010 => "exported",
        0x0101_0011 => "process",
        0x0101_0018 => "authorities",
        0x0101_020c => "minSdkVersion",
        0x0101_021b => "versionCode",
        0x0101_021c => "versionName",
        0x0101_0270 => "targetSdkVersion",
        0x0101_04ea => "extractNativeLibs",
        0x0101_000b => "sharedUserId", // android:sharedUserId = 0x0101000b
        _ => return None,
    })
}

fn full_name(pkg: &str, n: &str) -> String {
    if n.starts_with('.') {
        format!("{pkg}{n}")
    } else if !n.contains('.') && !pkg.is_empty() {
        format!("{pkg}.{n}")
    } else {
        n.to_string()
    }
}

fn val_str(v: &Val) -> Option<String> {
    match v {
        Val::Str(s) => Some(s.clone()),
        _ => None,
    }
}
fn val_int(v: &Val) -> Option<i64> {
    match v {
        Val::Int(i) => Some(*i),
        _ => None,
    }
}
fn val_bool(v: &Val) -> Option<bool> {
    match v {
        Val::Bool(b) => Some(*b),
        Val::Int(i) => Some(*i != 0),
        _ => None,
    }
}

pub fn parse_manifest(b: &[u8]) -> Result<Manifest, String> {
    if b.len() < 8 || u16le(b, 0)? != 0x0003 {
        return Err("AXML emas".into());
    }
    let mut pool: Vec<String> = Vec::new();
    let mut res_ids: Vec<u32> = Vec::new();
    let mut m = Manifest::default();
    let mut cur: Option<usize> = None; // joriy komponent indeksi
    let mut in_app = false;
    let (mut f_main, mut f_launcher) = (false, false);
    let mut stack: Vec<String> = Vec::new();

    let mut off = u16le(b, 2)? as usize; // fayl sarlavhasi (8)
    while off + 8 <= b.len() {
        let ty = u16le(b, off)?;
        let hsize = u16le(b, off + 2)? as usize;
        let size = u32le(b, off + 4)? as usize;
        if size < 8 || off + size > b.len() {
            return Err("AXML: bo'lak o'lchami buzuq".into());
        }
        match ty {
            0x0001 => pool = parse_pool(b, off)?,
            0x0180 => {
                let n = size.saturating_sub(hsize) / 4;
                for i in 0..n {
                    res_ids.push(u32le(b, off + hsize + i * 4)?);
                }
            }
            0x0102 => {
                // START_ELEMENT
                let name_idx = u32le(b, off + 20)? as usize;
                let attr_start = u16le(b, off + 24)? as usize;
                let attr_size = u16le(b, off + 26)? as usize;
                let attr_count = u16le(b, off + 28)? as usize;
                let tag = pool.get(name_idx).cloned().unwrap_or_default();
                let mut attrs: Vec<(String, Val)> = Vec::with_capacity(attr_count);
                for i in 0..attr_count {
                    let a = off + 16 + attr_start + i * attr_size;
                    let ns = u32le(b, a)?;
                    let key_idx = u32le(b, a + 4)? as usize;
                    let raw = u32le(b, a + 8)?;
                    let dtype = *b.get(a + 15).ok_or("AXML: kesilgan")?;
                    let data = u32le(b, a + 16)?;
                    let key = res_ids
                        .get(key_idx)
                        .and_then(|id| known_attr(*id))
                        .map(|s| s.to_string())
                        .or_else(|| pool.get(key_idx).cloned())
                        .unwrap_or_default();
                    let _ = ns;
                    let val = match dtype {
                        0x03 => Val::Str(pool.get(data as usize).cloned().unwrap_or_default()),
                        0x10 | 0x11 => Val::Int(data as i32 as i64),
                        0x12 => Val::Bool(data != 0),
                        0x01 => Val::Ref,
                        _ => {
                            if raw != 0xFFFF_FFFF {
                                Val::Str(pool.get(raw as usize).cloned().unwrap_or_default())
                            } else {
                                Val::Other
                            }
                        }
                    };
                    attrs.push((key, val));
                }
                let get = |k: &str| attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v);
                match tag.as_str() {
                    "manifest" => {
                        if let Some(v) = get("package").and_then(val_str) {
                            m.package = v;
                        }
                        if let Some(v) = get("versionCode").and_then(val_int) {
                            m.version_code = v;
                        }
                        if let Some(v) = get("versionName").and_then(val_str) {
                            m.version_name = v;
                        }
                        m.shared_user_id = get("sharedUserId").and_then(val_str);
                    }
                    "uses-sdk" => {
                        if let Some(v) = get("minSdkVersion").and_then(val_int) {
                            m.min_sdk = v;
                        }
                        if let Some(v) = get("targetSdkVersion").and_then(val_int) {
                            m.target_sdk = v;
                        }
                    }
                    "uses-permission" | "uses-permission-sdk-23" => {
                        if let Some(v) = get("name").and_then(val_str) {
                            if !m.permissions.contains(&v) {
                                m.permissions.push(v);
                            }
                        }
                    }
                    "application" => {
                        in_app = true;
                        m.application_class = get("name").and_then(val_str).map(|n| full_name(&m.package, &n));
                        m.label = get("label").and_then(val_str);
                        m.process = get("process").and_then(val_str);
                        m.extract_native_libs = get("extractNativeLibs").and_then(val_bool);
                    }
                    "activity" | "activity-alias" | "service" | "receiver" | "provider" if in_app => {
                        let name = get("name").and_then(val_str).map(|n| full_name(&m.package, &n)).unwrap_or_default();
                        m.components.push(Component {
                            kind: tag.clone(),
                            name,
                            exported: get("exported").and_then(val_bool),
                            process: get("process").and_then(val_str),
                            authorities: get("authorities").and_then(val_str),
                            launcher: false,
                        });
                        cur = Some(m.components.len() - 1);
                    }
                    "intent-filter" => {
                        f_main = false;
                        f_launcher = false;
                    }
                    "action" => {
                        if get("name").and_then(val_str).as_deref() == Some("android.intent.action.MAIN") {
                            f_main = true;
                        }
                    }
                    "category" => {
                        if get("name").and_then(val_str).as_deref() == Some("android.intent.category.LAUNCHER") {
                            f_launcher = true;
                        }
                    }
                    _ => {}
                }
                stack.push(tag);
            }
            0x0103 => {
                // END_ELEMENT
                if let Some(tag) = stack.pop() {
                    match tag.as_str() {
                        "intent-filter" => {
                            if f_main && f_launcher {
                                if let Some(i) = cur {
                                    m.components[i].launcher = true;
                                }
                            }
                        }
                        "activity" | "activity-alias" | "service" | "receiver" | "provider" => cur = None,
                        "application" => in_app = false,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        off += size;
    }
    if m.package.is_empty() {
        return Err("manifestda paket nomi yo'q".into());
    }
    Ok(m)
}

/// Sinov uchun AXML yig'uvchi. / Test AXML builder.
#[cfg(test)]
pub mod testutil {
    pub enum V<'a> {
        S(&'a str),
        I(i32),
        B(bool),
    }
    pub struct El<'a> {
        pub tag: &'a str,
        pub attrs: Vec<(&'a str, V<'a>)>,
        pub children: Vec<El<'a>>,
    }
    pub fn el<'a>(tag: &'a str, attrs: Vec<(&'a str, V<'a>)>, children: Vec<El<'a>>) -> El<'a> {
        El { tag, attrs, children }
    }

    fn put16(v: &mut Vec<u8>, x: u16) {
        v.extend_from_slice(&x.to_le_bytes());
    }
    fn put32(v: &mut Vec<u8>, x: u32) {
        v.extend_from_slice(&x.to_le_bytes());
    }

    /// `utf8`: satr havzasi kodlanishi. Xarita: atribut nomi bo'yicha resurs ID (ixtiyoriy).
    pub fn build(root: &El, utf8: bool, res_ids: &[(&str, u32)]) -> Vec<u8> {
        // 1) satrlar
        let mut strings: Vec<String> = Vec::new();
        fn idx(strings: &mut Vec<String>, s: &str) -> u32 {
            if let Some(i) = strings.iter().position(|x| x == s) {
                return i as u32;
            }
            strings.push(s.to_string());
            (strings.len() - 1) as u32
        }
        // resurs ID'li atribut nomlari havzaning boshida (indeks == resurs xaritasi indeksi)
        for (n, _) in res_ids {
            idx(&mut strings, n);
        }
        fn collect(e: &El, strings: &mut Vec<String>) {
            idx(strings, e.tag);
            for (n, v) in &e.attrs {
                idx(strings, n);
                if let V::S(s) = v {
                    idx(strings, s);
                }
            }
            for c in &e.children {
                collect(c, strings);
            }
        }
        collect(root, &mut strings);

        // 2) satr havzasi
        let mut pool = Vec::new();
        let mut offsets = Vec::new();
        for s in &strings {
            offsets.push(pool.len() as u32);
            if utf8 {
                let n = s.len();
                assert!(n < 128);
                pool.push(s.chars().count() as u8);
                pool.push(n as u8);
                pool.extend_from_slice(s.as_bytes());
                pool.push(0);
            } else {
                let u: Vec<u16> = s.encode_utf16().collect();
                put16(&mut pool, u.len() as u16);
                for x in &u {
                    put16(&mut pool, *x);
                }
                put16(&mut pool, 0);
            }
        }
        while pool.len() % 4 != 0 {
            pool.push(0);
        }
        let strings_start = 28 + offsets.len() * 4;
        let mut pc = Vec::new();
        put16(&mut pc, 0x0001);
        put16(&mut pc, 28);
        put32(&mut pc, (strings_start + pool.len()) as u32);
        put32(&mut pc, strings.len() as u32);
        put32(&mut pc, 0);
        put32(&mut pc, if utf8 { 0x100 } else { 0 });
        put32(&mut pc, strings_start as u32);
        put32(&mut pc, 0);
        for o in &offsets {
            put32(&mut pc, *o);
        }
        pc.extend_from_slice(&pool);

        // 3) resurs xaritasi
        let mut rm = Vec::new();
        if !res_ids.is_empty() {
            put16(&mut rm, 0x0180);
            put16(&mut rm, 8);
            put32(&mut rm, (8 + res_ids.len() * 4) as u32);
            for (_, id) in res_ids {
                put32(&mut rm, *id);
            }
        }

        // 4) elementlar
        fn emit(e: &El, strings: &mut Vec<String>, out: &mut Vec<u8>) {
            let name = idx(strings, e.tag);
            let mut attrs = Vec::new();
            for (n, v) in &e.attrs {
                let ni = idx(strings, n);
                put32(&mut attrs, 0xFFFF_FFFF); // ns
                put32(&mut attrs, ni);
                match v {
                    V::S(s) => {
                        let si = idx(strings, s);
                        put32(&mut attrs, si);
                        put16(&mut attrs, 8);
                        attrs.push(0);
                        attrs.push(0x03);
                        put32(&mut attrs, si);
                    }
                    V::I(i) => {
                        put32(&mut attrs, 0xFFFF_FFFF);
                        put16(&mut attrs, 8);
                        attrs.push(0);
                        attrs.push(0x10);
                        put32(&mut attrs, *i as u32);
                    }
                    V::B(b) => {
                        put32(&mut attrs, 0xFFFF_FFFF);
                        put16(&mut attrs, 8);
                        attrs.push(0);
                        attrs.push(0x12);
                        put32(&mut attrs, if *b { 0xFFFF_FFFF } else { 0 });
                    }
                }
            }
            put16(out, 0x0102);
            put16(out, 16);
            put32(out, (36 + attrs.len()) as u32);
            put32(out, 1); // line
            put32(out, 0xFFFF_FFFF); // comment
            put32(out, 0xFFFF_FFFF); // ns
            put32(out, name);
            put16(out, 20); // attributeStart
            put16(out, 20); // attributeSize
            put16(out, e.attrs.len() as u16);
            put16(out, 0);
            put16(out, 0);
            put16(out, 0);
            out.extend_from_slice(&attrs);
            for c in &e.children {
                emit(c, strings, out);
            }
            put16(out, 0x0103);
            put16(out, 16);
            put32(out, 24);
            put32(out, 1);
            put32(out, 0xFFFF_FFFF);
            put32(out, 0xFFFF_FFFF);
            put32(out, name);
        }
        let mut body = Vec::new();
        emit(root, &mut strings, &mut body);
        // (emit satr qo'shmaydi: collect hammasini oldindan kiritgan)
        let mut file = Vec::new();
        put16(&mut file, 0x0003);
        put16(&mut file, 8);
        put32(&mut file, (8 + pc.len() + rm.len() + body.len()) as u32);
        file.extend_from_slice(&pc);
        file.extend_from_slice(&rm);
        file.extend_from_slice(&body);
        file
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::*;
    use super::*;

    fn sample() -> El<'static> {
        el(
            "manifest",
            vec![
                ("package", V::S("com.example.app")),
                ("versionCode", V::I(42)),
                ("versionName", V::S("1.2.3")),
            ],
            vec![
                el("uses-sdk", vec![("minSdkVersion", V::I(21)), ("targetSdkVersion", V::I(34))], vec![]),
                el("uses-permission", vec![("name", V::S("android.permission.INTERNET"))], vec![]),
                el("uses-permission", vec![("name", V::S("android.permission.CAMERA"))], vec![]),
                el("uses-permission", vec![("name", V::S("android.permission.INTERNET"))], vec![]),
                el(
                    "application",
                    vec![("name", V::S(".App")), ("label", V::S("Sinov")), ("extractNativeLibs", V::B(false))],
                    vec![
                        el(
                            "activity",
                            vec![("name", V::S(".Main")), ("exported", V::B(true))],
                            vec![el(
                                "intent-filter",
                                vec![],
                                vec![
                                    el("action", vec![("name", V::S("android.intent.action.MAIN"))], vec![]),
                                    el("category", vec![("name", V::S("android.intent.category.LAUNCHER"))], vec![]),
                                ],
                            )],
                        ),
                        el("activity", vec![("name", V::S("com.other.Second"))], vec![]),
                        el("service", vec![("name", V::S("Sync")), ("process", V::S(":bg"))], vec![]),
                        el(
                            "provider",
                            vec![("name", V::S(".Prov")), ("authorities", V::S("com.example.app.prov"))],
                            vec![],
                        ),
                    ],
                ),
            ],
        )
    }

    fn check(m: &Manifest) {
        assert_eq!(m.package, "com.example.app");
        assert_eq!(m.version_code, 42);
        assert_eq!(m.version_name, "1.2.3");
        assert_eq!((m.min_sdk, m.target_sdk), (21, 34));
        assert_eq!(m.permissions, vec!["android.permission.INTERNET", "android.permission.CAMERA"]);
        assert_eq!(m.application_class.as_deref(), Some("com.example.app.App"));
        assert_eq!(m.label.as_deref(), Some("Sinov"));
        assert_eq!(m.extract_native_libs, Some(false));
        assert_eq!(m.components.len(), 4);
        let l = m.launcher_activity().unwrap();
        assert_eq!(l.name, "com.example.app.Main");
        assert_eq!(l.exported, Some(true));
        assert_eq!(m.components[1].name, "com.other.Second");
        assert!(!m.components[1].launcher);
        assert_eq!(m.components[2].name, "com.example.app.Sync");
        assert_eq!(m.components[2].process.as_deref(), Some(":bg"));
        assert_eq!(m.components[3].authorities.as_deref(), Some("com.example.app.prov"));
    }

    #[test]
    fn utf8_havza() {
        let bytes = build(&sample(), true, &[]);
        check(&parse_manifest(&bytes).unwrap());
    }

    #[test]
    fn utf16_havza() {
        let bytes = build(&sample(), false, &[]);
        check(&parse_manifest(&bytes).unwrap());
    }

    #[test]
    fn resurs_idlari_orqali_nomlar_tiklanadi() {
        // Atribut nomlari obfuskatsiyalangan (`a`,`b`,...) lekin resurs ID'lari bor.
        let root = el(
            "manifest",
            vec![("package", V::S("x.y")), ("zz1", V::I(7)), ("zz2", V::S("9.9"))],
            vec![el("uses-sdk", vec![("zz3", V::I(23))], vec![])],
        );
        let bytes = build(&root, true, &[("zz1", 0x0101_021b), ("zz2", 0x0101_021c), ("zz3", 0x0101_020c)]);
        let m = parse_manifest(&bytes).unwrap();
        assert_eq!((m.version_code, m.version_name.as_str(), m.min_sdk), (7, "9.9", 23));
    }

    #[test]
    fn buzuq_kirish_xato_beradi() {
        assert!(parse_manifest(&[]).is_err());
        assert!(parse_manifest(&[1, 2, 3, 4, 5, 6, 7, 8, 9]).is_err());
        let mut bytes = build(&sample(), true, &[]);
        bytes.truncate(bytes.len() / 2);
        // kesilgan fayl: panic bo'lmasligi shart (xato yoki qisman natija)
        let _ = parse_manifest(&bytes);
        let mut bad = build(&sample(), true, &[]);
        bad[4] = 0xFF; // bo'lak hajmi buzildi
        bad[5] = 0xFF;
        let _ = parse_manifest(&bad); // panic bo'lmasligi yetarli
    }

    #[test]
    fn paketsiz_manifest_rad_etiladi() {
        let root = el("manifest", vec![("versionCode", V::I(1))], vec![]);
        assert!(parse_manifest(&build(&root, true, &[])).is_err());
    }
}
