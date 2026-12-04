//! UZ: Virtual ombor — APK'ni tahlil qilish, ARU Space ichiga "o'rnatish" (nusxa + native kutubxonalar), ro'yxat, o'chirish.
//! EN: Virtual store — APK parsing, "installing" into ARU Space (copy + native libs), list, remove.
//!
//! Joylashuv / Layout:
//!   <root>/packages/<paket>/base.apk, lib/*.so, package.json
//!   <root>/data/<paket>/{files,cache,databases,shared_prefs}

use crate::axml::{self, Manifest};
use crate::hash::{hex_upper, Sha256};
use crate::sig::{self, Cert};
use crate::zipfile::Zip;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct ApkInfo {
    pub manifest: Manifest,
    pub available_abis: Vec<String>,
    pub certs: Vec<Cert>,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InstalledPackage {
    pub package: String,
    pub version_code: i64,
    pub version_name: String,
    pub min_sdk: i64,
    pub target_sdk: i64,
    pub abi: Option<String>,
    pub available_abis: Vec<String>,
    pub native_libs: Vec<String>,
    pub size_bytes: u64,
    pub sha256: String,
    pub installed_at: u64,
    pub launcher_activity: Option<String>,
    pub application_class: Option<String>,
    pub permissions: Vec<String>,
    pub components: usize,
    pub cert_sha1: Option<String>,
    pub cert_sha256: Option<String>,
}

/// Paket nomi xavfsizmi (yo'l buzish yo'q). / Is the package name safe (no path tricks)?
pub fn valid_package(p: &str) -> bool {
    !p.is_empty()
        && p.len() <= 255
        && !p.starts_with('.')
        && !p.contains("..")
        && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
}

fn abis_in(zip: &Zip) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for e in &zip.entries {
        if let Some(rest) = e.name.strip_prefix("lib/") {
            if let Some((abi, file)) = rest.split_once('/') {
                if !file.is_empty() && !file.contains('/') && file.ends_with(".so") && !v.iter().any(|a| a == abi) {
                    v.push(abi.to_string());
                }
            }
        }
    }
    v
}

/// Qurilma afzalligi bo'yicha ABI tanlash. / Pick an ABI by device preference order.
pub fn choose_abi(device_abis: &[String], available: &[String]) -> Option<String> {
    device_abis.iter().find(|d| available.iter().any(|a| a == *d)).cloned()
}

fn hash_file(path: &Path) -> Result<(u64, String), String> {
    let mut f = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        total += n as u64;
    }
    Ok((total, hex_upper(&h.finish())))
}

/// Faylni faqat-o'qish qiladi: Android 14+ (target 34+) yozish mumkin bo'lgan dex/native fayllarni yuklashni rad etadi.
fn make_readonly(p: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(p, fs::Permissions::from_mode(0o444));
    }
    #[cfg(not(unix))]
    {
        if let Ok(m) = fs::metadata(p) {
            let mut perm = m.permissions();
            perm.set_readonly(true);
            let _ = fs::set_permissions(p, perm);
        }
    }
}

pub fn parse_apk(path: &Path) -> Result<ApkInfo, String> {
    let mut zip = Zip::open(path)?;
    let manifest_bytes = zip.read_by_name("AndroidManifest.xml").map_err(|e| format!("APK emas: {e}"))?;
    let manifest = axml::parse_manifest(&manifest_bytes)?;
    if !valid_package(&manifest.package) {
        return Err(format!("xavfli paket nomi: {}", manifest.package));
    }
    let available_abis = abis_in(&zip);
    let certs = sig::read_certs(&mut zip);
    let (size_bytes, sha256) = hash_file(path)?;
    Ok(ApkInfo { manifest, available_abis, certs, size_bytes, sha256 })
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn pkg_dir(root: &Path, pkg: &str) -> PathBuf {
    root.join("packages").join(pkg)
}
fn data_dir(root: &Path, pkg: &str) -> PathBuf {
    root.join("data").join(pkg)
}

pub fn install(apk: &Path, root: &Path, device_abis: &[String]) -> Result<InstalledPackage, String> {
    let info = parse_apk(apk)?;
    let pkg = info.manifest.package.clone();

    let tmp_root = root.join("tmp");
    fs::create_dir_all(&tmp_root).map_err(|e| format!("tmp: {e}"))?;
    let stage = tmp_root.join(format!("{}.{}", pkg, std::process::id()));
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(stage.join("lib")).map_err(|e| format!("stage: {e}"))?;

    let result = (|| -> Result<InstalledPackage, String> {
        // 1) APK nusxasi
        fs::copy(apk, stage.join("base.apk")).map_err(|e| format!("APK nusxasi: {e}"))?;
        make_readonly(&stage.join("base.apk"));

        // 2) native kutubxonalar (tanlangan ABI uchun, tekis papkaga)
        let abi = choose_abi(device_abis, &info.available_abis);
        let mut native_libs = Vec::new();
        if let Some(abi) = &abi {
            let mut zip = Zip::open(apk)?;
            let prefix = format!("lib/{abi}/");
            let entries: Vec<_> = zip.entries.iter().filter(|e| e.name.starts_with(&prefix)).cloned().collect();
            for e in entries {
                let file = &e.name[prefix.len()..];
                if file.is_empty() || file.contains('/') || file.contains("..") || !file.ends_with(".so") {
                    continue;
                }
                zip.extract(&e, &stage.join("lib").join(file))?;
                make_readonly(&stage.join("lib").join(file));
                native_libs.push(file.to_string());
            }
            native_libs.sort();
        }

        let first = info.certs.first();
        let rec = InstalledPackage {
            package: pkg.clone(),
            version_code: info.manifest.version_code,
            version_name: info.manifest.version_name.clone(),
            min_sdk: info.manifest.min_sdk,
            target_sdk: info.manifest.target_sdk,
            abi,
            available_abis: info.available_abis.clone(),
            native_libs,
            size_bytes: info.size_bytes,
            sha256: info.sha256.clone(),
            installed_at: now_secs(),
            launcher_activity: info.manifest.launcher_activity().map(|c| c.name.clone()),
            application_class: info.manifest.application_class.clone(),
            permissions: info.manifest.permissions.clone(),
            components: info.manifest.components.len(),
            cert_sha1: first.map(|c| c.sha1.clone()),
            cert_sha256: first.map(|c| c.sha256.clone()),
        };
        let json = serde_json::to_vec_pretty(&rec).map_err(|e| e.to_string())?;
        fs::write(stage.join("package.json"), json).map_err(|e| format!("package.json: {e}"))?;
        Ok(rec)
    })();

    let rec = match result {
        Ok(r) => r,
        Err(e) => {
            let _ = fs::remove_dir_all(&stage);
            return Err(e);
        }
    };

    // 3) almashtirish: eski nusxa bo'lsa chetga olinadi, yangisi joyiga qo'yiladi
    let target = pkg_dir(root, &pkg);
    fs::create_dir_all(root.join("packages")).map_err(|e| e.to_string())?;
    let old = tmp_root.join(format!("{}.old.{}", pkg, std::process::id()));
    let _ = fs::remove_dir_all(&old);
    let had_old = target.exists();
    if had_old {
        fs::rename(&target, &old).map_err(|e| format!("eskisini olib bo'lmadi: {e}"))?;
    }
    if let Err(e) = fs::rename(&stage, &target) {
        if had_old {
            let _ = fs::rename(&old, &target); // qaytarish
        }
        let _ = fs::remove_dir_all(&stage);
        return Err(format!("o'rnatib bo'lmadi: {e}"));
    }
    let _ = fs::remove_dir_all(&old);

    // 4) ma'lumot papkalari (mavjud bo'lsa tegilmaydi)
    for d in ["files", "cache", "databases", "shared_prefs"] {
        fs::create_dir_all(data_dir(root, &pkg).join(d)).map_err(|e| format!("ma'lumot papkasi: {e}"))?;
    }
    Ok(rec)
}

pub fn list(root: &Path) -> Vec<InstalledPackage> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(root.join("packages")) {
        for ent in rd.flatten() {
            let p = ent.path().join("package.json");
            if let Ok(bytes) = fs::read(&p) {
                if let Ok(rec) = serde_json::from_slice::<InstalledPackage>(&bytes) {
                    out.push(rec);
                }
            }
        }
    }
    out.sort_by(|a, b| b.installed_at.cmp(&a.installed_at).then(a.package.cmp(&b.package)));
    out
}

pub fn remove(root: &Path, pkg: &str) -> Result<(), String> {
    if !valid_package(pkg) {
        return Err("noto'g'ri paket nomi".into());
    }
    let d = pkg_dir(root, pkg);
    if !d.exists() {
        return Err("bunday paket o'rnatilmagan".into());
    }
    fs::remove_dir_all(&d).map_err(|e| format!("o'chirib bo'lmadi: {e}"))?;
    let _ = fs::remove_dir_all(data_dir(root, pkg));
    Ok(())
}

pub fn clear_data(root: &Path, pkg: &str) -> Result<(), String> {
    if !valid_package(pkg) {
        return Err("noto'g'ri paket nomi".into());
    }
    if !pkg_dir(root, pkg).exists() {
        return Err("bunday paket o'rnatilmagan".into());
    }
    let d = data_dir(root, pkg);
    let _ = fs::remove_dir_all(&d);
    for s in ["files", "cache", "databases", "shared_prefs"] {
        fs::create_dir_all(d.join(s)).map_err(|e| format!("ma'lumot papkasi: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axml::testutil::*;
    use crate::sig::testutil::*;
    use crate::zipfile::testutil::build_zip;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ds_store_{}_{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn manifest_bytes(pkg: &str, ver: i32) -> Vec<u8> {
        let root = el(
            "manifest",
            vec![("package", V::S(pkg)), ("versionCode", V::I(ver)), ("versionName", V::S("1.0"))],
            vec![
                el("uses-sdk", vec![("minSdkVersion", V::I(21)), ("targetSdkVersion", V::I(34))], vec![]),
                el("uses-permission", vec![("name", V::S("android.permission.INTERNET"))], vec![]),
                el(
                    "application",
                    vec![("name", V::S(".App"))],
                    vec![el(
                        "activity",
                        vec![("name", V::S(".Main"))],
                        vec![el(
                            "intent-filter",
                            vec![],
                            vec![
                                el("action", vec![("name", V::S("android.intent.action.MAIN"))], vec![]),
                                el("category", vec![("name", V::S("android.intent.category.LAUNCHER"))], vec![]),
                            ],
                        )],
                    )],
                ),
            ],
        );
        build(&root, true, &[])
    }

    fn make_apk(dir: &Path, pkg: &str, ver: i32) -> PathBuf {
        let cert = fake_cert(5);
        let z = build_zip(
            &[
                ("AndroidManifest.xml", manifest_bytes(pkg, ver), true),
                ("classes.dex", vec![0xde, 0x78, 0x0a], false),
                ("lib/armeabi-v7a/libnative.so", vec![1; 3000], true),
                ("lib/armeabi-v7a/libother.so", vec![2; 100], false),
                ("lib/arm64-v8a/libnative.so", vec![3; 3000], true),
                ("lib/x86/libx.so", vec![4; 10], false),
                ("META-INF/CERT.RSA", fake_pkcs7(&cert), true),
            ],
            &[],
        );
        let p = dir.join(format!("{pkg}-{ver}.apk"));
        fs::write(&p, z).unwrap();
        p
    }

    fn abis(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn paket_nomi_tekshiruvi() {
        assert!(valid_package("com.example.app_1"));
        assert!(!valid_package(""));
        assert!(!valid_package("../etc"));
        assert!(!valid_package("a/b"));
        assert!(!valid_package(".hidden"));
        assert!(!valid_package("a..b"));
    }

    #[test]
    fn abi_tanlash() {
        let av = abis(&["arm64-v8a", "armeabi-v7a"]);
        assert_eq!(choose_abi(&abis(&["armeabi-v7a", "armeabi"]), &av).as_deref(), Some("armeabi-v7a"));
        assert_eq!(choose_abi(&abis(&["arm64-v8a", "armeabi-v7a"]), &av).as_deref(), Some("arm64-v8a"));
        assert_eq!(choose_abi(&abis(&["x86_64"]), &av), None);
    }

    #[test]
    fn tahlil_va_ornatish() {
        let d = tmp("inst");
        let apk = make_apk(&d, "com.example.app", 7);
        let info = parse_apk(&apk).unwrap();
        assert_eq!(info.manifest.package, "com.example.app");
        assert_eq!(info.available_abis.len(), 3);
        assert_eq!(info.certs.len(), 1);
        assert_eq!(info.sha256.len(), 64);

        let root = d.join("space");
        let rec = install(&apk, &root, &abis(&["armeabi-v7a", "armeabi"])).unwrap();
        assert_eq!(rec.abi.as_deref(), Some("armeabi-v7a"));
        assert_eq!(rec.native_libs, vec!["libnative.so", "libother.so"]);
        assert_eq!(rec.launcher_activity.as_deref(), Some("com.example.app.Main"));
        assert_eq!(rec.version_code, 7);
        assert!(rec.cert_sha1.is_some());
        assert_eq!(fs::read(root.join("packages/com.example.app/lib/libnative.so")).unwrap(), vec![1; 3000]);
        assert!(root.join("packages/com.example.app/base.apk").exists());
        assert!(root.join("data/com.example.app/shared_prefs").is_dir());

        let l = list(&root);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0], rec);
    }

    #[cfg(unix)]
    #[test]
    fn apk_va_kutubxonalar_faqat_oqish() {
        use std::os::unix::fs::PermissionsExt;
        let d = tmp("ro");
        let root = d.join("space");
        let apk = make_apk(&d, "com.example.app", 1);
        install(&apk, &root, &abis(&["armeabi-v7a"])).unwrap();
        for f in ["packages/com.example.app/base.apk", "packages/com.example.app/lib/libnative.so"] {
            let mode = fs::metadata(root.join(f)).unwrap().permissions().mode();
            assert_eq!(mode & 0o222, 0, "{f} yozilishi mumkin");
        }
        // faqat-o'qish fayllar qayta o'rnatish va olib tashlashga xalaqit bermaydi
        install(&apk, &root, &abis(&["armeabi-v7a"])).unwrap();
        remove(&root, "com.example.app").unwrap();
        assert!(list(&root).is_empty());
    }

    #[test]
    fn qayta_ornatish_malumotni_saqlaydi_va_versiyani_almashtiradi() {
        let d = tmp("reinst");
        let root = d.join("space");
        let v1 = make_apk(&d, "com.example.app", 1);
        install(&v1, &root, &abis(&["arm64-v8a"])).unwrap();
        fs::write(root.join("data/com.example.app/files/saqla.txt"), b"muhim").unwrap();
        let v2 = make_apk(&d, "com.example.app", 2);
        let rec = install(&v2, &root, &abis(&["armeabi-v7a"])).unwrap();
        assert_eq!(rec.version_code, 2);
        assert_eq!(rec.abi.as_deref(), Some("armeabi-v7a"));
        assert_eq!(fs::read(root.join("data/com.example.app/files/saqla.txt")).unwrap(), b"muhim");
        assert_eq!(list(&root).len(), 1);
        // eski ABI kutubxonalari qolmagan: faqat yangi tanlov
        assert!(root.join("packages/com.example.app/lib/libother.so").exists());
    }

    #[test]
    fn pure_java_apk_kutubxonasiz() {
        let d = tmp("pure");
        let z = build_zip(&[("AndroidManifest.xml", manifest_bytes("p.q", 1), true), ("classes.dex", vec![1], false)], &[]);
        let apk = d.join("p.apk");
        fs::write(&apk, z).unwrap();
        let rec = install(&apk, &d.join("s"), &abis(&["armeabi-v7a"])).unwrap();
        assert_eq!(rec.abi, None);
        assert!(rec.native_libs.is_empty());
        assert_eq!(rec.cert_sha1, None);
    }

    #[test]
    fn ochirish_va_malumotni_tozalash() {
        let d = tmp("rm");
        let root = d.join("space");
        let apk = make_apk(&d, "com.example.app", 1);
        install(&apk, &root, &abis(&["armeabi-v7a"])).unwrap();
        fs::write(root.join("data/com.example.app/files/x"), b"1").unwrap();
        clear_data(&root, "com.example.app").unwrap();
        assert!(!root.join("data/com.example.app/files/x").exists());
        assert!(root.join("data/com.example.app/files").is_dir());
        remove(&root, "com.example.app").unwrap();
        assert!(list(&root).is_empty());
        assert!(!root.join("data/com.example.app").exists());
        assert!(remove(&root, "com.example.app").is_err());
        assert!(remove(&root, "../x").is_err());
        assert!(clear_data(&root, "yoq.paket").is_err());
    }

    #[test]
    fn yomon_apk_ornatilmaydi_va_iz_qoldirmaydi() {
        let d = tmp("bad");
        let root = d.join("space");
        let apk = d.join("bad.apk");
        fs::write(&apk, b"bu zip emas").unwrap();
        assert!(install(&apk, &root, &abis(&["armeabi-v7a"])).is_err());
        let z = build_zip(&[("classes.dex", vec![1], false)], &[]); // manifestsiz
        fs::write(&apk, z).unwrap();
        assert!(install(&apk, &root, &abis(&["armeabi-v7a"])).is_err());
        assert!(list(&root).is_empty());
    }

    #[test]
    fn xavfli_paket_nomi_rad_etiladi() {
        let d = tmp("evil");
        let z = build_zip(&[("AndroidManifest.xml", manifest_bytes("../../evil", 1), true)], &[]);
        let apk = d.join("e.apk");
        fs::write(&apk, z).unwrap();
        assert!(install(&apk, &d.join("s"), &abis(&["armeabi-v7a"])).is_err());
        assert!(!d.join("evil").exists());
    }

    /// UZ: Rust JSON'i Kotlin modellariga (`app/src/test/resources/golden_*.json`) mos kelishini kafolatlaydi.
    /// Yangilash: `DS_UPDATE_GOLDEN=1 cargo test golden`. EN: keeps the JSON in sync with the Kotlin models.
    #[test]
    fn golden_json_kotlin_bilan_mos() {
        use serde_json::{json, Value};
        let d = tmp("golden");
        let apk = make_apk(&d, "com.example.app", 7);
        let info = parse_apk(&apk).unwrap();
        let rec = install(&apk, &d.join("space"), &abis(&["armeabi-v7a", "armeabi"])).unwrap();

        // Qiymatlari muhitga bog'liq maydonlar (fayl hash'i, hajm, vaqt) normallashtiriladi.
        let norm = |mut v: Value| -> Value {
            if let Some(o) = v.as_object_mut() {
                for (k, x) in [("sha256", json!("X")), ("size_bytes", json!(0)), ("installed_at", json!(0))] {
                    if o.contains_key(k) {
                        o.insert(k.to_string(), x);
                    }
                }
            }
            v
        };
        let files = [
            ("golden_parse_apk.json", json!({"ok": true, "data": norm(serde_json::to_value(&info).unwrap())})),
            ("golden_install.json", json!({"ok": true, "data": norm(serde_json::to_value(&rec).unwrap())})),
            ("golden_error.json", json!({"ok": false, "error": "sinov xatosi"})),
        ];
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/src/test/resources");
        let update = std::env::var("DS_UPDATE_GOLDEN").is_ok();
        for (name, value) in files {
            let path = dir.join(name);
            if update {
                fs::create_dir_all(&dir).unwrap();
                fs::write(&path, serde_json::to_string_pretty(&value).unwrap() + "\n").unwrap();
            } else {
                let have: Value = serde_json::from_slice(&fs::read(&path).unwrap_or_else(|_| {
                    panic!("{name} yo'q — `DS_UPDATE_GOLDEN=1 cargo test golden` bilan yarating")
                }))
                .unwrap();
                assert_eq!(have, value, "{name} eskirgan: `DS_UPDATE_GOLDEN=1 cargo test golden`");
            }
        }
    }

    #[test]
    fn xavfli_kutubxona_nomi_o_tkazib_yuboriladi() {
        let d = tmp("zipslip");
        let z = build_zip(
            &[
                ("AndroidManifest.xml", manifest_bytes("a.b", 1), true),
                ("lib/armeabi-v7a/../../evil.so", vec![9; 5], false),
                ("lib/armeabi-v7a/ok.so", vec![1; 5], false),
            ],
            &[],
        );
        let apk = d.join("z.apk");
        fs::write(&apk, z).unwrap();
        let root = d.join("s");
        let rec = install(&apk, &root, &abis(&["armeabi-v7a"])).unwrap();
        assert_eq!(rec.native_libs, vec!["ok.so"]);
        assert!(!root.join("evil.so").exists());
        assert!(!d.join("evil.so").exists());
    }
}
