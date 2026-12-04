//! UZ: APK sertifikatini o'qish (v1 JAR imzosi: PKCS#7; v2/v3: imzo bloki) va barmoq izlarini hisoblash.
//! DIQQAT: bu faqat sertifikatni O'QIYDI — imzo to'g'riligini TEKSHIRMAYDI. Ishonch qarori uchun ishlatmang.
//! EN: Reads the APK signing certificate (v1 JAR PKCS#7; v2/v3 signing block) and computes fingerprints.
//! NOTE: it only READS the certificate — it does NOT verify the signature. Do not use it for trust decisions.

use crate::hash::{hex_upper, sha1, sha256};
use crate::zipfile::Zip;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Cert {
    /// v1 | v2 | v3
    pub source: String,
    pub sha1: String,
    pub sha256: String,
}

impl Cert {
    fn from_der(source: &str, der: &[u8]) -> Cert {
        Cert { source: source.to_string(), sha1: hex_upper(&sha1(der)), sha256: hex_upper(&sha256(der)) }
    }
}

/// DER TLV: (tag, tarkib boshlanishi, tarkib oxiri). / DER TLV: (tag, content start, content end).
fn der(b: &[u8], pos: usize) -> Option<(u8, usize, usize)> {
    let tag = *b.get(pos)?;
    let l0 = *b.get(pos + 1)? as usize;
    let (len, hdr) = if l0 < 0x80 {
        (l0, 2)
    } else {
        let n = l0 & 0x7F;
        if n == 0 || n > 4 {
            return None;
        }
        let mut v = 0usize;
        for i in 0..n {
            v = (v << 8) | *b.get(pos + 2 + i)? as usize;
        }
        (v, 2 + n)
    };
    let start = pos + hdr;
    let end = start.checked_add(len)?;
    if end > b.len() {
        return None;
    }
    Some((tag, start, end))
}

/// PKCS#7 SignedData ichidan birinchi X.509 sertifikat (to'liq DER). / First X.509 certificate DER from PKCS#7.
pub fn first_cert_of_pkcs7(b: &[u8]) -> Option<Vec<u8>> {
    let (t, s, _e) = der(b, 0)?; // ContentInfo SEQUENCE
    if t != 0x30 {
        return None;
    }
    let (t, s1, e1) = der(b, s)?; // contentType OID
    if t != 0x06 {
        return None;
    }
    let (t, s2, _e2) = der(b, e1)?; // [0] EXPLICIT
    if t != 0xA0 {
        return None;
    }
    let (t, s3, e3) = der(b, s2)?; // SignedData SEQUENCE
    if t != 0x30 {
        return None;
    }
    let _ = s1;
    let mut p = s3;
    while p < e3 {
        let (tag, cs, ce) = der(b, p)?;
        if tag == 0xA0 {
            // certificates [0] IMPLICIT: birinchi SEQUENCE — sertifikat
            let (ct, _, cend) = der(b, cs)?;
            if ct != 0x30 {
                return None;
            }
            return Some(b[cs..cend].to_vec());
        }
        p = ce;
    }
    None
}

fn le32(b: &[u8], o: usize) -> Option<usize> {
    b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
}
fn le64(b: &[u8], o: usize) -> Option<u64> {
    b.get(o..o + 8).map(|s| u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

/// v2/v3 imzo bloki qiymatidan birinchi imzochi sertifikati. / First signer's certificate from a v2/v3 block value.
fn first_cert_of_block_value(v: &[u8]) -> Option<Vec<u8>> {
    // signers: u32 uzunlik, har biri: u32 uzunlik + imzochi
    let signers_len = le32(v, 0)?;
    let signers = v.get(4..4 + signers_len)?;
    let signer_len = le32(signers, 0)?;
    let signer = signers.get(4..4 + signer_len)?;
    // signer: signed_data (u32 uzunlik + ...), signatures, public key
    let sd_len = le32(signer, 0)?;
    let sd = signer.get(4..4 + sd_len)?;
    // signed_data: digests (u32 uzunlik + ...), certificates (u32 uzunlik + [u32 uzunlik + DER]...)
    let dig_len = le32(sd, 0)?;
    let rest = sd.get(4 + dig_len..)?;
    let certs_len = le32(rest, 0)?;
    let certs = rest.get(4..4 + certs_len)?;
    let c_len = le32(certs, 0)?;
    certs.get(4..4 + c_len).map(|c| c.to_vec())
}

fn signing_block_certs(zip: &mut Zip) -> Vec<Cert> {
    let mut out = Vec::new();
    let cd = zip.cd_offset;
    if cd < 32 {
        return out;
    }
    let footer = match zip.read_at(cd - 24, 24) {
        Ok(f) => f,
        Err(_) => return out,
    };
    if &footer[8..24] != b"APK Sig Block 42" {
        return out;
    }
    let size = match le64(&footer, 0) {
        Some(s) => s,
        None => return out,
    };
    if size < 24 || size + 8 > cd {
        return out;
    }
    let start = cd - size - 8;
    let block = match zip.read_at(start, (size + 8) as usize) {
        Ok(b) => b,
        Err(_) => return out,
    };
    if le64(&block, 0) != Some(size) {
        return out;
    }
    // juftliklar: block[8 .. len-24]
    let end = block.len() - 24;
    let mut p = 8usize;
    while p + 12 <= end {
        let len = match le64(&block, p) {
            Some(l) => l as usize,
            None => break,
        };
        if len < 4 || p + 8 + len > end {
            break;
        }
        let id = le32(&block, p + 8).unwrap_or(0) as u32;
        let value = &block[p + 12..p + 8 + len];
        let src = match id {
            0x7109_871a => Some("v2"),
            0xf053_68c0 | 0x1b93_ad61 => Some("v3"),
            _ => None,
        };
        if let Some(src) = src {
            if let Some(der) = first_cert_of_block_value(value) {
                out.push(Cert::from_der(src, &der));
            }
        }
        p += 8 + len;
    }
    out
}

fn v1_certs(zip: &mut Zip) -> Vec<Cert> {
    let names: Vec<String> = zip
        .entries
        .iter()
        .filter(|e| {
            let n = e.name.to_ascii_uppercase();
            n.starts_with("META-INF/") && (n.ends_with(".RSA") || n.ends_with(".DSA") || n.ends_with(".EC"))
        })
        .map(|e| e.name.clone())
        .collect();
    let mut out = Vec::new();
    for n in names {
        if let Ok(data) = zip.read_by_name(&n) {
            if let Some(der) = first_cert_of_pkcs7(&data) {
                out.push(Cert::from_der("v1", &der));
            }
        }
    }
    out
}

/// Hamma topilgan sertifikatlar (v3, v2, v1 tartibida). / All certificates found (v3, v2, v1 order).
pub fn read_certs(zip: &mut Zip) -> Vec<Cert> {
    let mut all = signing_block_certs(zip);
    all.sort_by(|a, b| b.source.cmp(&a.source)); // v3 > v2 > v1
    all.extend(v1_certs(zip));
    all
}

#[cfg(test)]
pub mod testutil {
    fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
        let mut v = vec![tag];
        if content.len() < 0x80 {
            v.push(content.len() as u8);
        } else if content.len() < 0x100 {
            v.extend_from_slice(&[0x81, content.len() as u8]);
        } else {
            v.extend_from_slice(&[0x82, (content.len() >> 8) as u8, content.len() as u8]);
        }
        v.extend_from_slice(content);
        v
    }

    /// Soxta "sertifikat" (DER SEQUENCE). / Fake "certificate" (a DER SEQUENCE).
    pub fn fake_cert(seed: u8) -> Vec<u8> {
        tlv(0x30, &(0..200u32).map(|i| (i as u8).wrapping_add(seed)).collect::<Vec<u8>>())
    }

    /// PKCS#7: ContentInfo { OID, [0] { SignedData { version, digestAlgs, contentInfo, [0] { cert }, signerInfos } } }
    pub fn fake_pkcs7(cert: &[u8]) -> Vec<u8> {
        let mut sd = Vec::new();
        sd.extend(tlv(0x02, &[1])); // version
        sd.extend(tlv(0x31, &[])); // digestAlgorithms
        sd.extend(tlv(0x30, &tlv(0x06, &[0x2a, 0x86, 0x48]))); // contentInfo
        sd.extend(tlv(0xA0, cert)); // certificates
        sd.extend(tlv(0x31, &[])); // signerInfos
        let mut ci = Vec::new();
        ci.extend(tlv(0x06, &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02]));
        ci.extend(tlv(0xA0, &tlv(0x30, &sd)));
        tlv(0x30, &ci)
    }

    fn pref(v: &[u8]) -> Vec<u8> {
        let mut o = (v.len() as u32).to_le_bytes().to_vec();
        o.extend_from_slice(v);
        o
    }

    /// v2/v3 imzo bloki (to'liq, magic bilan). / A complete v2/v3 signing block (with magic).
    pub fn fake_signing_block(id: u32, cert: &[u8]) -> Vec<u8> {
        let signed_data = {
            let mut s = Vec::new();
            s.extend(pref(&pref(b"digest")));
            s.extend(pref(&pref(cert)));
            s.extend(pref(b""));
            s
        };
        let signer = {
            let mut s = Vec::new();
            s.extend(pref(&signed_data));
            s.extend(pref(b"sigs"));
            s.extend(pref(b"pubkey"));
            s
        };
        let value = pref(&pref(&signer));
        let mut pair = Vec::new();
        pair.extend_from_slice(&((value.len() + 4) as u64).to_le_bytes());
        pair.extend_from_slice(&id.to_le_bytes());
        pair.extend_from_slice(&value);
        let size = (pair.len() + 8 + 16) as u64;
        let mut b = Vec::new();
        b.extend_from_slice(&size.to_le_bytes());
        b.extend_from_slice(&pair);
        b.extend_from_slice(&size.to_le_bytes());
        b.extend_from_slice(b"APK Sig Block 42");
        b
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::*;
    use super::*;
    use crate::zipfile::testutil::build_zip;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("ds_sig_{}_{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join("t.apk")
    }

    #[test]
    fn pkcs7_dan_sertifikat_olinadi() {
        let c = fake_cert(3);
        assert_eq!(first_cert_of_pkcs7(&fake_pkcs7(&c)).unwrap(), c);
        assert!(first_cert_of_pkcs7(&[1, 2, 3]).is_none());
        assert!(first_cert_of_pkcs7(&[]).is_none());
    }

    #[test]
    fn v1_imzo_oqiladi() {
        let c = fake_cert(9);
        let z = build_zip(&[("META-INF/CERT.RSA", fake_pkcs7(&c), true), ("classes.dex", vec![1, 2, 3], false)], &[]);
        let p = tmp("v1");
        std::fs::write(&p, z).unwrap();
        let mut zip = Zip::open(&p).unwrap();
        let certs = read_certs(&mut zip);
        assert_eq!(certs.len(), 1);
        assert_eq!(certs[0].source, "v1");
        assert_eq!(certs[0].sha1, hex_upper(&sha1(&c)));
        assert_eq!(certs[0].sha256, hex_upper(&sha256(&c)));
    }

    #[test]
    fn v2_va_v3_bloki_oqiladi() {
        let c2 = fake_cert(1);
        let c3 = fake_cert(2);
        let mut blk = fake_signing_block(0x7109_871a, &c2);
        // ikkita blokni birlashtirish o'rniga v3 ni alohida faylda sinaymiz
        let z = build_zip(&[("classes.dex", vec![0; 10], false)], &blk);
        let p = tmp("v2");
        std::fs::write(&p, z).unwrap();
        let mut zip = Zip::open(&p).unwrap();
        let certs = read_certs(&mut zip);
        assert_eq!(certs.len(), 1);
        assert_eq!(certs[0].source, "v2");
        assert_eq!(certs[0].sha1, hex_upper(&sha1(&c2)));

        blk = fake_signing_block(0xf053_68c0, &c3);
        let z = build_zip(&[("classes.dex", vec![0; 10], false)], &blk);
        std::fs::write(&p, z).unwrap();
        let mut zip = Zip::open(&p).unwrap();
        let certs = read_certs(&mut zip);
        assert_eq!(certs[0].source, "v3");
        assert_eq!(certs[0].sha256, hex_upper(&sha256(&c3)));
    }

    #[test]
    fn imzosiz_apk_bosh_royxat() {
        let z = build_zip(&[("classes.dex", vec![0; 10], false)], &[]);
        let p = tmp("none");
        std::fs::write(&p, z).unwrap();
        let mut zip = Zip::open(&p).unwrap();
        assert!(read_certs(&mut zip).is_empty());
    }
}
