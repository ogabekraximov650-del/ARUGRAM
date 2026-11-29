//! Rasmdan qahramon: PNG (siqilgan ham) o'qiladi, fon olib tashlanadi va rasm "shishirilgan" blokli 3D figuraga aylantiriladi:
//! oldi rasm, orqasi qoramtir nusxa, yonlari chekka ranglari, qalinlik markazda ko'proq (yumaloq tana). Tashqi kutubxona yo'q.
use crate::math::*;
use crate::mesh::Vertex;

// ---------------------------------------------------------------- inflate (zlib/deflate)

struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
    bit: u32,
    cnt: u32,
}

impl Bits<'_> {
    fn get(&mut self, n: u32) -> Option<u32> {
        let mut v = self.bit;
        while self.cnt < n {
            let b = *self.d.get(self.pos)? as u32;
            self.pos += 1;
            v |= b << self.cnt;
            self.cnt += 8;
        }
        self.bit = if n >= 32 { 0 } else { v >> n };
        self.cnt -= n;
        Some(if n >= 32 { v } else { v & ((1u32 << n) - 1) })
    }
}

struct Huff {
    count: [u16; 16],
    symbol: Vec<u16>,
}

fn build(lengths: &[u8]) -> Huff {
    let mut count = [0u16; 16];
    for &l in lengths {
        count[l as usize] += 1;
    }
    let mut offs = [0u16; 16];
    for i in 1..15 {
        offs[i + 1] = offs[i] + count[i];
    }
    let mut symbol = vec![0u16; lengths.len()];
    for (s, &l) in lengths.iter().enumerate() {
        if l != 0 {
            symbol[offs[l as usize] as usize] = s as u16;
            offs[l as usize] += 1;
        }
    }
    Huff { count, symbol }
}

fn decode(b: &mut Bits, h: &Huff) -> Option<u16> {
    let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
    for len in 1..16 {
        code |= b.get(1)? as i32;
        let c = h.count[len] as i32;
        if code - c < first {
            return h.symbol.get((index + (code - first)) as usize).copied();
        }
        index += c;
        first += c;
        first <<= 1;
        code <<= 1;
    }
    None
}

const LBASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DBASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DEXT: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

fn codes(b: &mut Bits, out: &mut Vec<u8>, lit: &Huff, dist: &Huff, limit: usize) -> Option<()> {
    loop {
        let s = decode(b, lit)? as usize;
        if s < 256 {
            out.push(s as u8);
        } else if s == 256 {
            return Some(());
        } else {
            let s = s - 257;
            if s >= 29 {
                return None;
            }
            let len = LBASE[s] as usize + b.get(LEXT[s] as u32)? as usize;
            let ds = decode(b, dist)? as usize;
            if ds >= 30 {
                return None;
            }
            let d = DBASE[ds] as usize + b.get(DEXT[ds] as u32)? as usize;
            if d > out.len() {
                return None;
            }
            for _ in 0..len {
                let v = out[out.len() - d];
                out.push(v);
            }
        }
        if out.len() > limit {
            return None;
        }
    }
}

/// zlib oqimini ochadi (`limit` — chiqish hajmi chegarasi: buzuq fayl xotirani to'ldirmasin).
pub fn inflate(z: &[u8], limit: usize) -> Option<Vec<u8>> {
    let d = z.get(2..)?;
    let mut b = Bits { d, pos: 0, bit: 0, cnt: 0 };
    let mut out = Vec::new();
    loop {
        let last = b.get(1)?;
        match b.get(2)? {
            0 => {
                b.bit = 0;
                b.cnt = 0;
                let len = u16::from_le_bytes([*b.d.get(b.pos)?, *b.d.get(b.pos + 1)?]) as usize;
                b.pos += 4;
                out.extend_from_slice(b.d.get(b.pos..b.pos + len)?);
                b.pos += len;
            }
            1 => {
                let mut l = [0u8; 288];
                for (i, v) in l.iter_mut().enumerate() {
                    *v = if i < 144 {
                        8
                    } else if i < 256 {
                        9
                    } else if i < 280 {
                        7
                    } else {
                        8
                    };
                }
                codes(&mut b, &mut out, &build(&l), &build(&[5u8; 30]), limit)?;
            }
            2 => {
                let nlen = b.get(5)? as usize + 257;
                let ndist = b.get(5)? as usize + 1;
                let ncode = b.get(4)? as usize + 4;
                if nlen > 286 || ndist > 30 {
                    return None;
                }
                const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                let mut cl = [0u8; 19];
                for &o in ORDER.iter().take(ncode) {
                    cl[o] = b.get(3)? as u8;
                }
                let ch = build(&cl);
                let mut lens = vec![0u8; nlen + ndist];
                let mut i = 0;
                while i < nlen + ndist {
                    let s = decode(&mut b, &ch)?;
                    if s < 16 {
                        lens[i] = s as u8;
                        i += 1;
                    } else {
                        let (v, rep) = match s {
                            16 => (*lens.get(i.checked_sub(1)?)?, 3 + b.get(2)? as usize),
                            17 => (0, 3 + b.get(3)? as usize),
                            _ => (0, 11 + b.get(7)? as usize),
                        };
                        if i + rep > nlen + ndist {
                            return None;
                        }
                        for _ in 0..rep {
                            lens[i] = v;
                            i += 1;
                        }
                    }
                }
                codes(&mut b, &mut out, &build(&lens[..nlen]), &build(&lens[nlen..]), limit)?;
            }
            _ => return None,
        }
        if out.len() > limit {
            return None;
        }
        if last == 1 {
            return Some(out);
        }
    }
}

// ---------------------------------------------------------------- PNG o'qish

/// PNG (8 bit, qatlamsiz: kulrang, RGB, palitra, kulrang+alfa, RGBA) -> (kenglik, balandlik, RGBA).
pub fn decode_png(d: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    if d.get(0..8)? != [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return None;
    }
    let (mut o, mut w, mut h, mut ct) = (8usize, 0usize, 0usize, 0u8);
    let (mut idat, mut plte, mut trns) = (Vec::new(), Vec::new(), Vec::new());
    while o + 8 <= d.len() {
        let len = u32::from_be_bytes(d[o..o + 4].try_into().ok()?) as usize;
        let kind = &d[o + 4..o + 8];
        let body = d.get(o + 8..o + 8 + len)?;
        match kind {
            b"IHDR" => {
                w = u32::from_be_bytes(body.get(0..4)?.try_into().ok()?) as usize;
                h = u32::from_be_bytes(body.get(4..8)?.try_into().ok()?) as usize;
                if *body.get(8)? != 8 || *body.get(12)? != 0 {
                    return None;
                }
                ct = *body.get(9)?;
            }
            b"PLTE" => plte = body.to_vec(),
            b"tRNS" => trns = body.to_vec(),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        o += 12 + len;
    }
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let bpp = match ct {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    let stride = w * bpp;
    let raw = inflate(&idat, (stride + 1) * h + 16)?;
    if raw.len() < (stride + 1) * h {
        return None;
    }
    let mut px = vec![0u8; stride * h];
    for y in 0..h {
        let f = raw[y * (stride + 1)];
        let line = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        for x in 0..stride {
            let a = if x >= bpp { px[y * stride + x - bpp] as i32 } else { 0 };
            let b = if y > 0 { px[(y - 1) * stride + x] as i32 } else { 0 };
            let c = if x >= bpp && y > 0 { px[(y - 1) * stride + x - bpp] as i32 } else { 0 };
            let add = match f {
                0 => 0,
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                _ => return None,
            };
            px[y * stride + x] = (line[x] as i32 + add) as u8;
        }
    }
    let mut out = vec![255u8; w * h * 4];
    for i in 0..w * h {
        let s = &px[i * bpp..(i + 1) * bpp];
        let (r, g, b, a) = match ct {
            0 => (s[0], s[0], s[0], 255),
            2 => (s[0], s[1], s[2], 255),
            3 => {
                let k = s[0] as usize;
                let p = plte.get(k * 3..k * 3 + 3)?;
                (p[0], p[1], p[2], trns.get(k).copied().unwrap_or(255))
            }
            4 => (s[0], s[0], s[0], s[1]),
            _ => (s[0], s[1], s[2], s[3]),
        };
        out[i * 4..i * 4 + 4].copy_from_slice(&[r, g, b, a]);
    }
    Some((w, h, out))
}

// ---------------------------------------------------------------- qahramon

/// Qahramon balandligi (voksel).
pub const AV_H: usize = 56;

pub struct Quad {
    /// To'rt burchak (mahalliy: x — o'ng, y — tepa, z — old; blok o'lchamida, oyoq markazi (0,0,0)).
    p: [[f32; 3]; 4],
    c: [u8; 3],
    n: [f32; 3],
}

pub struct Avatar {
    pub quads: Vec<Quad>,
    /// Figura kengligi (blok).
    pub width: f32,
}

fn dist2(a: [u8; 3], b: [u8; 3]) -> i32 {
    (0..3).map(|i| (a[i] as i32 - b[i] as i32).pow(2)).sum()
}

impl Avatar {
    /// Rasmdan (RGBA) figura yasaydi. Fon: shaffoflik bo'lsa shu, aks holda burchaklar rangiga o'xshash chekka maydon.
    pub fn from_rgba(w: usize, h: usize, rgba: &[u8], height_blocks: f32) -> Option<Avatar> {
        if w < 4 || h < 4 || rgba.len() < w * h * 4 {
            return None;
        }
        let px = |x: usize, y: usize| -> [u8; 4] {
            let i = (y * w + x) * 4;
            [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
        };
        let has_alpha = (0..w * h).any(|i| rgba[i * 4 + 3] < 200);
        let mut fg = vec![true; w * h];
        if has_alpha {
            for i in 0..w * h {
                fg[i] = rgba[i * 4 + 3] >= 128;
            }
        } else {
            // chekkadan to'ldirish: burchaklar o'rtacha rangiga yaqin piksellar — fon
            let cs = [px(0, 0), px(w - 1, 0), px(0, h - 1), px(w - 1, h - 1)];
            let bg = [0, 1, 2].map(|k| (cs.iter().map(|c| c[k] as u32).sum::<u32>() / 4) as u8);
            let thr = 55 * 55;
            let mut stack: Vec<(usize, usize)> = Vec::new();
            let mut seen = vec![false; w * h];
            for x in 0..w {
                stack.push((x, 0));
                stack.push((x, h - 1));
            }
            for y in 0..h {
                stack.push((0, y));
                stack.push((w - 1, y));
            }
            while let Some((x, y)) = stack.pop() {
                let i = y * w + x;
                if seen[i] {
                    continue;
                }
                let p = px(x, y);
                if dist2([p[0], p[1], p[2]], bg) > thr {
                    continue;
                }
                seen[i] = true;
                fg[i] = false;
                if x > 0 {
                    stack.push((x - 1, y));
                }
                if x + 1 < w {
                    stack.push((x + 1, y));
                }
                if y > 0 {
                    stack.push((x, y - 1));
                }
                if y + 1 < h {
                    stack.push((x, y + 1));
                }
            }
        }
        // chegaraviy quti
        let (mut x0, mut x1, mut y0, mut y1) = (w, 0usize, h, 0usize);
        for y in 0..h {
            for x in 0..w {
                if fg[y * w + x] {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
        }
        if x0 >= x1 || y0 >= y1 {
            return None;
        }
        let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
        let vh = AV_H;
        let vw = (((vh * cw) as f32 / ch as f32).round() as usize).clamp(6, 64);
        // o'lchamni kichraytirish (quti o'rtachasi): rang va "bor/yo'q"
        let mut col = vec![[0u8; 3]; vw * vh];
        let mut on = vec![false; vw * vh];
        for vy in 0..vh {
            for vx in 0..vw {
                let (sx0, sx1) = (x0 + vx * cw / vw, (x0 + (vx + 1) * cw / vw).max(x0 + vx * cw / vw + 1).min(x1 + 1));
                let (sy0, sy1) = (y0 + vy * ch / vh, (y0 + (vy + 1) * ch / vh).max(y0 + vy * ch / vh + 1).min(y1 + 1));
                let (mut n, mut cnt, mut s) = (0u32, 0u32, [0u32; 3]);
                for y in sy0..sy1 {
                    for x in sx0..sx1 {
                        n += 1;
                        if fg[y * w + x] {
                            cnt += 1;
                            let p = px(x, y);
                            for k in 0..3 {
                                s[k] += p[k] as u32;
                            }
                        }
                    }
                }
                if cnt * 2 >= n.max(1) && cnt > 0 {
                    on[vy * vw + vx] = true;
                    col[vy * vw + vx] = [(s[0] / cnt) as u8, (s[1] / cnt) as u8, (s[2] / cnt) as u8];
                }
            }
        }
        // chekkagacha masofa (to'rt qo'shnili) -> qalinlik
        let mut dist = vec![0u16; vw * vh];
        let inside = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < vw && (y as usize) < vh && on[y as usize * vw + x as usize];
        for _ in 0..2 {
            for y in 0..vh {
                for x in 0..vw {
                    if !on[y * vw + x] {
                        continue;
                    }
                    let mut d = if !inside(x as i32 - 1, y as i32) || !inside(x as i32, y as i32 - 1) { 1 } else { 255 };
                    if x > 0 && on[y * vw + x - 1] {
                        d = d.min(dist[y * vw + x - 1].saturating_add(1).min(255));
                    }
                    if y > 0 && on[(y - 1) * vw + x] {
                        d = d.min(dist[(y - 1) * vw + x].saturating_add(1).min(255));
                    }
                    dist[y * vw + x] = d;
                }
            }
            for y in (0..vh).rev() {
                for x in (0..vw).rev() {
                    if !on[y * vw + x] {
                        continue;
                    }
                    let mut d = if !inside(x as i32 + 1, y as i32) || !inside(x as i32, y as i32 + 1) { 1 } else { 255 };
                    d = d.min(dist[y * vw + x]);
                    if x + 1 < vw && on[y * vw + x + 1] {
                        d = d.min(dist[y * vw + x + 1].saturating_add(1).min(255));
                    }
                    if y + 1 < vh && on[(y + 1) * vw + x] {
                        d = d.min(dist[(y + 1) * vw + x].saturating_add(1).min(255));
                    }
                    dist[y * vw + x] = d;
                }
            }
        }
        let dmax = (vw as f32 * 0.26).clamp(4.0, 14.0);
        // qalinlik: chekkada 1, ichkarida tez o'sib dmax gacha (yumaloq)
        let thick = |d: u16| -> usize {
            let t = ((d as f32 - 1.0) / (vw as f32 * 0.14).max(2.0)).clamp(0.0, 1.0);
            (1.0 + (dmax - 1.0) * (t * (2.0 - t)).sqrt()).round().max(1.0) as usize
        };
        let dd = dmax as usize + 1;
        // vokselli to'r: (x, y, z) -> rang, z = 0 old tomon
        let idx = |x: usize, y: usize, z: usize| (z * vh + y) * vw + x;
        let mut vox: Vec<Option<[u8; 3]>> = vec![None; vw * vh * dd];
        for y in 0..vh {
            for x in 0..vw {
                if !on[y * vw + x] {
                    continue;
                }
                let t = thick(dist[y * vw + x]);
                let z0 = (dd - t) / 2;
                for k in 0..t {
                    let z = z0 + k;
                    let c = col[y * vw + x];
                    let shade = if t == 1 {
                        1.0
                    } else if k == 0 {
                        1.0
                    } else if k + 1 == t {
                        0.72
                    } else {
                        0.84
                    };
                    vox[idx(x, y, z)] = Some([(c[0] as f32 * shade) as u8, (c[1] as f32 * shade) as u8, (c[2] as f32 * shade) as u8]);
                }
            }
        }
        let s = height_blocks / vh as f32;
        let ox = vw as f32 * 0.5;
        let oz = dd as f32 * 0.5;
        let get = |x: i32, y: i32, z: i32| -> Option<[u8; 3]> {
            if x < 0 || y < 0 || z < 0 || x >= vw as i32 || y >= vh as i32 || z >= dd as i32 {
                None
            } else {
                vox[idx(x as usize, y as usize, z as usize)]
            }
        };
        let mut quads = Vec::new();
        for y in 0..vh as i32 {
            for x in 0..vw as i32 {
                for z in 0..dd as i32 {
                    let Some(c) = get(x, y, z) else { continue };
                    // mahalliy koordinata: x o'ngga, y tepaga (rasmda y pastga ketadi), z oldga (z=0 — old)
                    let (fx, fy, fz) = ((x as f32 - ox) * s, (vh as i32 - 1 - y) as f32 * s, (oz - z as f32 - 1.0) * s);
                    let p = |a: f32, b: f32, cc: f32| [fx + a * s, fy + b * s, fz + cc * s];
                    // (qo'shni, normal, 4 burchak, yorug'lik)
                    let faces: [((i32, i32, i32), [f32; 3], [[f32; 3]; 4], f32); 6] = [
                        ((0, 0, -1), [0.0, 0.0, 1.0], [p(0.0, 0.0, 1.0), p(1.0, 0.0, 1.0), p(1.0, 1.0, 1.0), p(0.0, 1.0, 1.0)], 1.0),
                        ((0, 0, 1), [0.0, 0.0, -1.0], [p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(1.0, 1.0, 0.0), p(0.0, 1.0, 0.0)], 0.7),
                        ((0, -1, 0), [0.0, 1.0, 0.0], [p(0.0, 1.0, 0.0), p(1.0, 1.0, 0.0), p(1.0, 1.0, 1.0), p(0.0, 1.0, 1.0)], 0.95),
                        ((0, 1, 0), [0.0, -1.0, 0.0], [p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(1.0, 0.0, 1.0), p(0.0, 0.0, 1.0)], 0.6),
                        ((1, 0, 0), [1.0, 0.0, 0.0], [p(1.0, 0.0, 0.0), p(1.0, 1.0, 0.0), p(1.0, 1.0, 1.0), p(1.0, 0.0, 1.0)], 0.82),
                        ((-1, 0, 0), [-1.0, 0.0, 0.0], [p(0.0, 0.0, 0.0), p(0.0, 1.0, 0.0), p(0.0, 1.0, 1.0), p(0.0, 0.0, 1.0)], 0.82),
                    ];
                    // z o'qi oldga qarab kamayadi (z=0 old): "old" yuz (+z mahalliy) z-1 qo'shnisiga qaraydi
                    for ((dx, dy, dz), n, q, l) in faces {
                        if get(x + dx, y + dy, z + dz).is_some() {
                            continue;
                        }
                        let k = |v: u8| (v as f32 * l).min(255.0) as u8;
                        quads.push(Quad { p: q, c: [k(c[0]), k(c[1]), k(c[2])], n });
                    }
                }
            }
        }
        if quads.is_empty() {
            return None;
        }
        Some(Avatar { quads, width: vw as f32 * s })
    }

    pub fn from_png(bytes: &[u8], height_blocks: f32) -> Option<Avatar> {
        let (w, h, rgba) = decode_png(bytes)?;
        Avatar::from_rgba(w, h, &rgba, height_blocks)
    }

    /// Qahramonni `pos` (oyoq) joyga, `fwd` (gorizontal) yo'nalishga qaratib chizish uchun cho'qqilar.
    pub fn vertices(&self, pos: D3, fwd: D3, anchor: D3, out: &mut Vec<Vertex>) {
        let up = d_norm(pos);
        let f = d_norm(d_sub(fwd, d_mul(up, d_dot(fwd, up))));
        if !f.iter().all(|x| x.is_finite()) {
            return;
        }
        let right = d_norm(d_cross(up, f));
        let to_world = |l: [f32; 3]| d_add(pos, d_add(d_mul(right, l[0] as f64), d_add(d_mul(up, l[1] as f64), d_mul(f, l[2] as f64))));
        for q in &self.quads {
            let nd = d_add(d_mul(right, q.n[0] as f64), d_add(d_mul(up, q.n[1] as f64), d_mul(f, q.n[2] as f64)));
            for p in &q.p {
                let w = to_world(*p);
                out.push(Vertex {
                    p: crate::mesh::rel(w, anchor),
                    c: [q.c[0], q.c[1], q.c[2], 255],
                    n: [(nd[0] * 127.0) as i8, (nd[1] * 127.0) as i8, (nd[2] * 127.0) as i8, 0],
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::png::encode_rgba;

    fn sample(w: usize, h: usize) -> Vec<u8> {
        // yashil fon, o'rtada qizil "odam" (bosh + tana + oyoqlar)
        let mut v = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
                let head = ((fx - 0.5).powi(2) + (fy - 0.15).powi(2)).sqrt() < 0.1;
                let body = (0.35..0.65).contains(&fx) && (0.25..0.65).contains(&fy);
                let legs = ((0.38..0.47).contains(&fx) || (0.53..0.62).contains(&fx)) && (0.65..0.95).contains(&fy);
                let c = if head || body || legs { [220, 40, 60, 255] } else { [30, 160, 70, 255] };
                v[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&c);
            }
        }
        v
    }

    #[test]
    fn png_yozish_va_oqish_aylanadi() {
        let (w, h) = (40, 60);
        let img = sample(w, h);
        let png = encode_rgba(w as u32, h as u32, &img);
        let (rw, rh, back) = decode_png(&png).expect("PNG o'qilmadi");
        assert_eq!((rw, rh), (w, h));
        for i in 0..w * h {
            assert_eq!(&back[i * 4..i * 4 + 3], &img[i * 4..i * 4 + 3]);
        }
    }

    #[test]
    fn siqilgan_png_ochiladi() {
        // zlib bilan siqilgan haqiqiy PNG (PIL): 16x16 gradient
        const P: &[u8] = &[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 16, 0, 0, 0, 16, 8, 2, 0, 0, 0, 144, 145, 104, 54, 0, 0, 0, 31, 73, 68, 65, 84, 120, 218, 99, 100, 96, 96, 16, 96, 224, 32, 30, 177, 48, 8, 112, 48, 48, 144, 128, 70, 53, 140, 106, 24, 58, 26, 0, 183, 184, 10, 22, 54, 106, 190, 11, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];
        let (w, h, px) = decode_png(P).expect("siqilgan PNG o'qilmadi");
        assert_eq!((w, h), (16, 16));
        // gradient: (x*16, y*16, (x+y)*8)
        let at = |x: usize, y: usize| &px[(y * 16 + x) * 4..(y * 16 + x) * 4 + 3];
        assert_eq!(at(3, 5), &[48u8, 80, 64][..]);
        assert_eq!(at(15, 15), &[240u8, 240, 240][..]);
    }

    #[test]
    fn dinamik_huffman_png_va_figura() {
        // PIL bilan siqilgan 48x64 rasm: yashil fon, "odam" (bosh, qizil tana, ko'k oyoqlar)
        const P: &[u8] = &[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 48, 0, 0, 0, 64, 8, 2, 0, 0, 0, 211, 66, 99, 17, 0, 0, 0, 206, 73, 68, 65, 84, 120, 218, 237, 218, 177, 17, 130, 48, 20, 198, 241, 36, 103, 197, 16, 214, 86, 76, 96, 237, 8, 214, 22, 14, 225, 8, 14, 65, 65, 237, 28, 78, 96, 229, 36, 214, 182, 28, 119, 230, 94, 190, 132, 227, 225, 253, 211, 193, 203, 145, 31, 47, 33, 9, 28, 113, 63, 158, 130, 167, 146, 130, 179, 178, 171, 191, 196, 235, 112, 157, 30, 246, 239, 97, 53, 208, 140, 50, 61, 41, 179, 82, 91, 141, 49, 218, 30, 100, 105, 79, 51, 165, 133, 52, 178, 201, 221, 83, 150, 150, 75, 143, 86, 127, 251, 25, 2, 180, 57, 80, 233, 20, 92, 90, 255, 47, 186, 204, 126, 211, 194, 138, 38, 102, 200, 210, 146, 182, 190, 234, 93, 150, 111, 79, 94, 237, 163, 125, 199, 248, 184, 127, 106, 6, 199, 249, 214, 49, 15, 1, 2, 4, 8, 16, 32, 64, 128, 0, 1, 2, 4, 8, 16, 160, 226, 82, 246, 225, 252, 18, 142, 191, 66, 99, 120, 230, 163, 237, 51, 148, 127, 23, 174, 137, 50, 134, 0, 1, 2, 4, 8, 16, 32, 64, 128, 28, 131, 162, 183, 223, 117, 190, 116, 191, 44, 118, 184, 37, 127, 72, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];
        let (w, h, px) = decode_png(P).expect("PNG o'qilmadi");
        assert_eq!((w, h), (48, 64));
        assert_eq!(&px[(10 * 48 + 24) * 4..(10 * 48 + 24) * 4 + 3], &[240u8, 200, 170][..], "bosh rangi");
        assert_eq!(&px[(30 * 48 + 24) * 4..(30 * 48 + 24) * 4 + 3], &[200u8, 40, 60][..], "tana rangi");
        let a = Avatar::from_rgba(w, h, &px, 7.0).expect("figura");
        assert!(a.quads.len() > 300, "{}", a.quads.len());
        assert!(a.quads.iter().all(|q| !(q.c[1] > 120 && q.c[0] < 80)), "yashil fon qolgan");
    }

    #[test]
    fn buzuq_fayl_osmaydi() {
        assert!(decode_png(&[]).is_none());
        assert!(decode_png(b"bu PNG emas, shunchaki matn....").is_none());
        let mut png = encode_rgba(8, 8, &vec![200u8; 8 * 8 * 4]);
        let n = png.len();
        png.truncate(n - 30);
        assert!(decode_png(&png).is_none());
    }

    #[test]
    fn rasmdan_3d_figura() {
        let (w, h) = (80, 120);
        let img = sample(w, h);
        let a = Avatar::from_rgba(w, h, &img, 7.0).expect("figura yasalmadi");
        assert!(a.quads.len() > 500 && a.quads.len() < 20_000, "yuzlar {}", a.quads.len());
        // fon (yashil) olib tashlangan: rangli yuzlarda yashil yo'q
        assert!(a.quads.iter().all(|q| !(q.c[1] > q.c[0] && q.c[1] > 100)), "fon qolib ketgan");
        // balandlik 7 blok atrofida
        let top = a.quads.iter().flat_map(|q| q.p.iter()).map(|p| p[1]).fold(0.0f32, f32::max);
        let bot = a.quads.iter().flat_map(|q| q.p.iter()).map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!((top - bot - 7.0).abs() < 0.3, "balandlik {}", top - bot);
        assert!(bot.abs() < 0.2, "oyoq erda turadi: {bot}");
        // orqa tomon ham bor (z manfiy tomonda yuzlar) va old tomon yorqinroq
        assert!(a.quads.iter().any(|q| q.n[2] < -0.5) && a.quads.iter().any(|q| q.n[2] > 0.5));
    }

    #[test]
    fn shaffof_fonli_rasm_va_cho_qqilar() {
        let (w, h) = (50, 80);
        let mut img = sample(w, h);
        for i in 0..w * h {
            if img[i * 4 + 1] > img[i * 4] {
                img[i * 4 + 3] = 0;
            }
        }
        let a = Avatar::from_rgba(w, h, &img, 7.0).unwrap();
        let mut v = Vec::new();
        a.vertices([0.0, 0.0, 42_000_000.0], [1.0, 0.0, 0.0], [0.0, 0.0, 42_000_000.0], &mut v);
        assert_eq!(v.len(), a.quads.len() * 4);
        assert!(v.iter().all(|x| x.p.iter().all(|c| c.is_finite() && c.abs() < 20.0)));
    }

    #[test]
    fn bir_rangli_rasm_figura_bermaydi() {
        // butun rasm fon rangi: figura yo'q
        assert!(Avatar::from_rgba(32, 32, &vec![100u8; 32 * 32 * 4], 7.0).is_none());
    }
}
