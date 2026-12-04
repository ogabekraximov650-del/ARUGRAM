//! UZ: Buyruq satri vositasi: `cargo run --example parse_apk -- <apk> [<ombor_papkasi>]` (sinov va tekshiruv uchun).
//! EN: CLI tool for manual checks: `cargo run --example parse_apk -- <apk> [<store_dir>]`.
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(apk) = args.get(1) else {
        eprintln!("ishlatish: parse_apk <apk> [ombor]");
        std::process::exit(2);
    };
    match ds_core::store::parse_apk(Path::new(apk)) {
        Ok(info) => {
            let m = &info.manifest;
            println!("paket: {}  versiya: {} ({})", m.package, m.version_name, m.version_code);
            println!("minSdk/targetSdk: {}/{}", m.min_sdk, m.target_sdk);
            println!("ruxsatlar: {}", m.permissions.len());
            let count = |k: &str| m.components.iter().filter(|c| c.kind == k).count();
            println!(
                "activity: {}  service: {}  receiver: {}  provider: {}",
                count("activity") + count("activity-alias"),
                count("service"),
                count("receiver"),
                count("provider")
            );
            println!("ishga tushirish: {:?}", m.launcher_activity().map(|c| &c.name));
            println!("ABI: {:?}", info.available_abis);
            for c in &info.certs {
                println!("sertifikat {}: SHA1 {}", c.source, c.sha1);
            }
            println!("hajm: {} bayt  sha256: {}", info.size_bytes, info.sha256);
        }
        Err(e) => {
            eprintln!("XATO: {e}");
            std::process::exit(1);
        }
    }
    if let Some(root) = args.get(2) {
        let abis = vec!["armeabi-v7a".to_string(), "armeabi".to_string()];
        match ds_core::store::install(Path::new(apk), Path::new(root), &abis) {
            Ok(r) => println!("o'rnatildi: {} abi={:?} kutubxonalar={}", r.package, r.abi, r.native_libs.len()),
            Err(e) => {
                eprintln!("O'RNATISH XATOSI: {e}");
                std::process::exit(1);
            }
        }
    }
}
