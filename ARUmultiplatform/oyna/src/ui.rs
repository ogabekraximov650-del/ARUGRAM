//! Interfeys: tartib (tugmalar, eshiklar, dunyo o'lchamlari) va chizish. Uslub — Level Devil kabi: tekis, to'q sariq-sariq-to'q qizil ranglar,
//! qora siluet qahramon, kulrang eshik, piksel shakllar.
use crate::game::{Game, Screen, State};
use crate::hud::*;
use crate::levels::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Btn {
    Left,
    Right,
    Jump,
}

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn hit(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

pub struct Layout {
    pub w: f32,
    pub h: f32,
    pub s: f32,
    /// Bir blok (piksel) va bitta dunyo balandligi, pol qalinligi.
    pub t: f32,
    pub hh: f32,
    pub g: f32,
    pub left: Rect,
    pub right: Rect,
    pub jump: Rect,
    pub pause: Rect,
    pub restart: Rect,
}

impl Layout {
    pub fn new(w: f32, h: f32) -> Layout {
        let s = h / 1080.0;
        let hh = h * 0.5;
        let t = (w / 20.0).min(hh / 4.6);
        let r = |x: f32, y: f32, ww: f32, hh: f32| Rect { x, y, w: ww, h: hh };
        Layout {
            w,
            h,
            s,
            t,
            hh,
            g: 0.8 * t,
            left: r(36.0 * s, h - 236.0 * s, 200.0 * s, 200.0 * s),
            right: r(264.0 * s, h - 236.0 * s, 200.0 * s, 200.0 * s),
            jump: r(w - 460.0 * s, h - 256.0 * s, 424.0 * s, 220.0 * s),
            pause: r(24.0 * s, 24.0 * s, 84.0 * s, 84.0 * s),
            restart: r(124.0 * s, 24.0 * s, 84.0 * s, 84.0 * s),
        }
    }

    /// Dunyo nuqtasi (x, y — blok) -> ekran. `bottom` — pastki (ko'zgu) dunyo: 180° burilgan.
    pub fn tr_cam(&self, bottom: bool, cam: f32, x: f32, y: f32) -> (f32, f32) {
        if bottom {
            (self.w - (x - cam) * self.t, self.hh + self.g + y * self.t)
        } else {
            ((x - cam) * self.t, self.hh - self.g - y * self.t)
        }
    }

    pub fn tr(&self, bottom: bool, x: f32, y: f32) -> (f32, f32) {
        self.tr_cam(bottom, 0.0, x, y)
    }

    /// Menyu: raund eshigining markazi (n = 1..=10).
    pub fn door_center(&self, n: usize) -> (f32, f32) {
        let s = self.s;
        let i = (n - 1) % 5;
        let row = (n - 1) / 5;
        let x0 = (self.w - 5.0 * 250.0 * s) * 0.5 + 125.0 * s;
        (x0 + i as f32 * 250.0 * s, (500.0 + row as f32 * 250.0) * s)
    }

    pub fn door_at(&self, x: f32, y: f32) -> Option<usize> {
        (1..=LEVELS).find(|&n| {
            let (cx, cy) = self.door_center(n);
            (x - cx).abs() <= 95.0 * self.s && (y - cy).abs() <= 105.0 * self.s
        })
    }
}

// ---- ranglar (Level Devil palitrasi) ----
const A_FRAME: Col = rgba(201, 135, 6, 255);
const A_ROOM: Col = rgba(248, 198, 82, 255);
const A_LINE: Col = rgba(160, 98, 0, 255);
const B_FRAME: Col = rgba(104, 16, 8, 255);
const B_ROOM: Col = rgba(222, 92, 62, 255);
const B_LINE: Col = rgba(70, 8, 4, 255);
const INK: Col = rgba(22, 10, 6, 255);
const DOOR: Col = rgba(176, 176, 188, 255);

fn snap(v: f32, p: f32) -> f32 {
    (v / p).round() * p
}

/// 5x7 harflar (sarlavha) va 3x5 raqamlar.
fn glyph(c: char) -> &'static [&'static str] {
    match c {
        'O' => &[".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'Y' => &["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
        'N' => &["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#"],
        'A' => &[".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        '0' => &["###", "#.#", "#.#", "#.#", "###"],
        '1' => &[".#.", "##.", ".#.", ".#.", "###"],
        '2' => &["###", "..#", "###", "#..", "###"],
        '3' => &["###", "..#", "###", "..#", "###"],
        '4' => &["#.#", "#.#", "###", "..#", "..#"],
        '5' => &["###", "#..", "###", "..#", "###"],
        '6' => &["###", "#..", "###", "#.#", "###"],
        '7' => &["###", "..#", "..#", "..#", "..#"],
        '8' => &["###", "#.#", "###", "#.#", "###"],
        '9' => &["###", "#.#", "###", "..#", "###"],
        _ => &[],
    }
}

/// Piksel matn: har katak `cell` piksel. Kenglikni qaytaradi.
pub fn bits(h: &mut Hud, x: f32, y: f32, cell: f32, text: &str, col: Col) -> f32 {
    let mut cx = x;
    for ch in text.chars() {
        let g = glyph(ch);
        for (r, row) in g.iter().enumerate() {
            for (c, b) in row.chars().enumerate() {
                if b == '#' {
                    h.rect(cx + c as f32 * cell, y + r as f32 * cell, cell, cell, col);
                }
            }
        }
        cx += (g.first().map_or(2, |r| r.len()) as f32 + 1.0) * cell;
    }
    cx - x - cell
}

pub fn bits_width(text: &str, cell: f32) -> f32 {
    let mut w = 0.0;
    for ch in text.chars() {
        w += (glyph(ch).first().map_or(2, |r| r.len()) as f32 + 1.0) * cell;
    }
    w - cell
}

struct View<'a> {
    l: &'a Layout,
    cam: f32,
}

impl View<'_> {
    /// Dunyo to'rtburchagi -> ekran to'rtburchagi (piksellarga yaxlitlangan).
    fn rect(&self, h: &mut Hud, bottom: bool, x0: f32, y0: f32, x1: f32, y1: f32, c: Col) {
        let p = (self.l.t / 12.0).max(1.0);
        let (ax, ay) = self.l.tr_cam(bottom, self.cam, x0, y0);
        let (bx, by) = self.l.tr_cam(bottom, self.cam, x1, y1);
        let (l, r) = (snap(ax.min(bx), p), snap(ax.max(bx), p));
        let (t, b) = (snap(ay.min(by), p), snap(ay.max(by), p));
        if r > l && b > t {
            h.rect(l, t, r - l, b - t, c);
        }
    }

    fn tri(&self, h: &mut Hud, bottom: bool, pts: [(f32, f32); 3], c: Col) {
        let p = (self.l.t / 12.0).max(1.0);
        let m = |q: (f32, f32)| {
            let (x, y) = self.l.tr_cam(bottom, self.cam, q.0, q.1);
            (snap(x, p), snap(y, p))
        };
        h.tri([m(pts[0]), m(pts[1]), m(pts[2])], c);
    }
}

fn draw_world(h: &mut Hud, g: &Game, l: &Layout, cam: f32, bottom: bool) {
    let lv = &g.play.level;
    let (frame, room, line) = if bottom { (B_FRAME, B_ROOM, B_LINE) } else { (A_FRAME, A_ROOM, A_LINE) };
    let cl = if bottom { &lv.b } else { &lv.a };
    let hero = if bottom { &g.play.b } else { &g.play.a };
    let v = View { l, cam };
    // ramka va xona
    if bottom {
        h.rect(0.0, l.hh, l.w, l.h - l.hh, frame);
    } else {
        h.rect(0.0, 0.0, l.w, l.hh, frame);
    }
    v.rect(h, bottom, 0.0, 0.0, lv.length, 9.0, room);
    // chuqurliklar: xona rangi ko'zgu chizig'igacha
    for c in cl.iter().filter(|c| c.kind == Kind::Gap) {
        v.rect(h, bottom, c.x, -l.g / l.t, c.x + c.w, 0.0, room);
    }
    // pol ustidagi chiziq (qirra)
    for c in cl.iter().filter(|c| c.kind == Kind::Block) {
        v.rect(h, bottom, c.x, 0.0, c.x + c.w, 1.0, frame);
        v.rect(h, bottom, c.x, 0.9, c.x + c.w, 1.0, line);
    }
    // tikanlar
    for c in cl.iter().filter(|c| matches!(c.kind, Kind::Spike | Kind::Hidden)) {
        if !g.play.hidden_visible(hero.x, c) {
            continue;
        }
        let n = (c.w * 2.0).round() as i32;
        for k in 0..n {
            let x = c.x + k as f32 * 0.5;
            v.tri(h, bottom, [(x, 0.0), (x + 0.5, 0.0), (x + 0.25, 0.6)], INK);
        }
    }
    // eshik
    let gx = lv.goal;
    let outline = if bottom { rgba(150, 40, 20, 255) } else { rgba(222, 150, 22, 255) };
    v.rect(h, bottom, gx - 0.42, 0.0, gx + 0.42, 1.1, outline);
    v.rect(h, bottom, gx - 0.32, 0.0, gx + 0.32, 1.0, DOOR);
    v.rect(h, bottom, gx - 0.22, 1.0, gx + 0.22, 1.08, DOOR);
    // qahramon (qora siluet) yoki o'lim parchalari
    match g.state {
        State::Dying(left) => {
            let el = 0.45 - left;
            for k in 0..9 {
                let a = k as f32 * 0.7;
                let (vx, vy) = (a.cos() * 3.0, 3.0 + (a * 1.7).sin() * 2.0);
                let (px, py) = (hero.x + vx * el, 0.4 + vy * el - 14.0 * el * el);
                v.rect(h, bottom, px - 0.1, py - 0.1, px + 0.1, py + 0.1, INK);
            }
        }
        _ => {
            let (x, y) = (hero.x, hero.y);
            let moving = g.dir != 0.0;
            let sw = if moving { ((hero.phase * 2.5).sin() * 0.06) as f32 } else { 0.0 };
            v.rect(h, bottom, x - 0.2, y + 0.3, x + 0.2, y + 0.62, INK);
            v.rect(h, bottom, x - 0.16, y + 0.62, x + 0.16, y + HERO_H, INK);
            let air = if hero.grounded { 0.0 } else { 0.06 };
            v.rect(h, bottom, x - 0.2, y + 0.0 + air, x - 0.04 + sw, y + 0.3, INK);
            v.rect(h, bottom, x + 0.04 - sw, y + 0.0 + air, x + 0.2, y + 0.3, INK);
            // kichik ko'z (oldinga qaragan tomonda)
            let ex = x + hero.facing * 0.08;
            v.rect(h, bottom, ex - 0.03, y + 0.68, ex + 0.03, y + 0.74, if bottom { B_ROOM } else { A_ROOM });
        }
    }
}

fn button(h: &mut Hud, r: Rect, on: bool) {
    let a = if on { 130 } else { 70 };
    h.rect(r.x, r.y, r.w, r.h, rgba(40, 6, 2, a));
    h.rect(r.x, r.y, r.w, 6.0, rgba(250, 200, 80, a + 40));
}

fn draw_play(h: &mut Hud, g: &Game, l: &Layout) {
    let lv = &g.play.level;
    let cam = (g.play.a.x - 6.0).clamp(0.0, (lv.length - l.w / l.t).max(0.0));
    draw_world(h, g, l, cam, false);
    draw_world(h, g, l, cam, true);
    // o'rtadagi chiziq
    h.rect(0.0, l.hh - 3.0, l.w, 6.0, rgba(24, 6, 2, 255));
    let s = l.s;
    // raund ko'rsatkichi: kvadratchalar
    let q = 34.0 * s;
    let x0 = (l.w - LEVELS as f32 * (q + 10.0 * s)) * 0.5;
    for i in 0..LEVELS {
        let x = x0 + i as f32 * (q + 10.0 * s);
        let y = 26.0 * s;
        if g.done[i] {
            h.rect(x, y, q, q, INK);
        } else {
            h.rect(x, y, q, 5.0 * s, INK);
            h.rect(x, y + q - 5.0 * s, q, 5.0 * s, INK);
            h.rect(x, y, 5.0 * s, q, INK);
            h.rect(x + q - 5.0 * s, y, 5.0 * s, q, INK);
            if i + 1 == lv.n {
                h.rect(x + 11.0 * s, y + 11.0 * s, q - 22.0 * s, q - 22.0 * s, rgba(200, 40, 20, 255));
            }
        }
    }
    // pauza va qayta boshlash
    for (r, restart) in [(l.pause, false), (l.restart, true)] {
        h.rect(r.x, r.y, r.w, r.h, B_FRAME);
        h.rect(r.x, r.y + r.h - 8.0 * s, r.w, 8.0 * s, B_LINE);
        let (cx, cy) = (r.x + r.w * 0.5, r.y + r.h * 0.5 - 3.0 * s);
        if restart {
            h.ring(cx, cy, 24.0 * s, 8.0 * s, A_ROOM);
            h.rect(cx + 4.0 * s, cy - 36.0 * s, 24.0 * s, 20.0 * s, B_FRAME);
            h.tri([(cx + 2.0 * s, cy - 44.0 * s), (cx + 2.0 * s, cy - 14.0 * s), (cx + 26.0 * s, cy - 29.0 * s)], A_ROOM);
        } else {
            h.rect(cx - 16.0 * s, cy - 22.0 * s, 11.0 * s, 44.0 * s, A_ROOM);
            h.rect(cx + 5.0 * s, cy - 22.0 * s, 11.0 * s, 44.0 * s, A_ROOM);
        }
    }
    // hisoblagichlar
    let t = format!("O'LIM {}", g.deaths);
    let tw = h.text_width(&t, 34.0 * s);
    h.text(l.w - tw - 30.0 * s, 24.0 * s, 34.0 * s, &t, rgba(110, 56, 0, 255));
    let t = format!("RAUND {}   URINISH {}", lv.n, g.attempts);
    let tw = h.text_width(&t, 28.0 * s);
    h.text((l.w - tw) * 0.5, 74.0 * s, 28.0 * s, &t, rgba(120, 70, 0, 255));
    // maslahat
    if !lv.hint.is_empty() && g.attempts <= 3 {
        let tw = h.text_width(lv.hint, 36.0 * s);
        h.text((l.w - tw) * 0.5, l.hh * 0.42, 36.0 * s, lv.hint, rgba(120, 70, 0, 255));
    }
    // boshqaruv tugmalari: chapda yurish, o'ngda sakrash
    let pressed = |b: Btn| g.is_pressed(b);
    button(h, l.left, pressed(Btn::Left));
    button(h, l.right, pressed(Btn::Right));
    button(h, l.jump, pressed(Btn::Jump));
    let (c1, c2) = ((l.left.x + l.left.w * 0.5, l.left.y + l.left.h * 0.5), (l.right.x + l.right.w * 0.5, l.right.y + l.right.h * 0.5));
    let a = 52.0 * s;
    h.tri([(c1.0 - a, c1.1), (c1.0 + a * 0.7, c1.1 - a), (c1.0 + a * 0.7, c1.1 + a)], rgba(250, 214, 110, 255));
    h.tri([(c2.0 + a, c2.1), (c2.0 - a * 0.7, c2.1 - a), (c2.0 - a * 0.7, c2.1 + a)], rgba(250, 214, 110, 255));
    let cj = (l.jump.x + l.jump.w * 0.5, l.jump.y + l.jump.h * 0.5 - 14.0 * s);
    h.tri([(cj.0, cj.1 - a), (cj.0 - a, cj.1 + a * 0.6), (cj.0 + a, cj.1 + a * 0.6)], rgba(250, 214, 110, 255));
    let tw = h.text_width("SAKRASH", 30.0 * s);
    h.text(cj.0 - tw * 0.5, cj.1 + a * 0.75, 30.0 * s, "SAKRASH", rgba(250, 214, 110, 255));
    // o'lim chaqnashi va g'alaba
    if g.flash > 0.0 {
        h.rect(0.0, 0.0, l.w, l.h, rgba(220, 20, 10, (g.flash * 70.0) as u8));
    }
    if let State::Winning(_) = g.state {
        let tw = bits_width("OYNA", 10.0 * s);
        let _ = tw;
        let t = if lv.n >= LEVELS { "HAMMASI TUGADI!" } else { "AFARIN!" };
        let tw = h.text_width(t, 88.0 * s);
        h.rect((l.w - tw) * 0.5 - 30.0 * s, l.hh - 70.0 * s, tw + 60.0 * s, 140.0 * s, rgba(40, 6, 2, 210));
        h.text((l.w - tw) * 0.5, l.hh - 48.0 * s, 88.0 * s, t, rgba(250, 214, 110, 255));
    }
}

fn draw_menu(h: &mut Hud, g: &Game, l: &Layout) {
    let s = l.s;
    h.rect(0.0, 0.0, l.w, l.h, rgba(108, 16, 6, 255));
    // sarlavha
    let cell = 22.0 * s;
    let tw = bits_width("OYNA", cell);
    let (tx, ty) = ((l.w - tw) * 0.5, 56.0 * s);
    bits(h, tx + cell * 0.45, ty + cell * 0.45, cell, "OYNA", rgba(56, 6, 2, 255));
    bits(h, tx, ty, cell, "OYNA", rgba(212, 76, 42, 255));
    let sub = "Yuqori dunyo o'ngga, pastki chapga yuradi!";
    let sw = h.text_width(sub, 34.0 * s);
    h.text((l.w - sw) * 0.5, ty + 7.0 * cell + 34.0 * s, 34.0 * s, sub, rgba(240, 160, 70, 255));
    // orol (to'q sariq, pog'onali chekkalar)
    let (ix, iy, iw, ih) = (l.w * 0.07, 330.0 * s, l.w * 0.86, 640.0 * s);
    let edge = rgba(200, 125, 10, 255);
    let top = rgba(253, 168, 48, 255);
    h.rect(ix + 40.0 * s, iy + 30.0 * s, iw - 80.0 * s, ih, edge);
    h.rect(ix, iy + 70.0 * s, iw, ih - 80.0 * s, edge);
    h.rect(ix + 40.0 * s, iy, iw - 80.0 * s, ih - 22.0 * s, top);
    h.rect(ix, iy + 40.0 * s, iw, ih - 100.0 * s, top);
    h.rect(ix + 90.0 * s, iy - 28.0 * s, iw * 0.5, 40.0 * s, top);
    // eshiklar
    let mut cur = 0;
    for n in 1..=LEVELS {
        let (cx, cy) = l.door_center(n);
        let (w, hgt) = (120.0 * s, 150.0 * s);
        let (col, rim, num) = if g.done[n - 1] {
            (rgba(252, 218, 116, 255), rgba(222, 150, 22, 255), rgba(150, 80, 8, 255))
        } else if n <= g.unlocked {
            cur = n;
            (rgba(255, 244, 96, 255), rgba(255, 200, 40, 255), rgba(150, 80, 8, 255))
        } else {
            (rgba(150, 92, 14, 255), rgba(120, 70, 8, 255), rgba(100, 56, 6, 255))
        };
        h.rect(cx - w * 0.5 - 8.0 * s, cy - hgt * 0.5 + 12.0 * s, w + 16.0 * s, hgt - 4.0 * s, rim);
        h.rect(cx - w * 0.5 + 10.0 * s, cy - hgt * 0.5 - 4.0 * s, w - 20.0 * s, 24.0 * s, rim);
        h.rect(cx - w * 0.5, cy - hgt * 0.5 + 12.0 * s, w, hgt - 12.0 * s, col);
        h.rect(cx - w * 0.5 + 14.0 * s, cy - hgt * 0.5, w - 28.0 * s, 16.0 * s, col);
        let t = n.to_string();
        let c = 11.0 * s;
        let tw = bits_width(&t, c);
        bits(h, cx - tw * 0.5, cy - 8.0 * s, c, &t, num);
    }
    if cur > 0 {
        let (cx, cy) = l.door_center(cur);
        let bob = (g.time * 5.0).sin() * 8.0 * s;
        let y = cy - 112.0 * s + bob;
        h.tri([(cx - 22.0 * s, y - 26.0 * s), (cx + 22.0 * s, y - 26.0 * s), (cx, y)], rgba(255, 240, 80, 255));
    }
    // pastki yozuv
    let t = format!("O'LIM: {}", g.deaths);
    h.text(ix + 50.0 * s, iy + ih - 120.0 * s, 40.0 * s, &t, rgba(120, 66, 0, 255));
    let t2 = format!("OCHILGAN RAUNDLAR: {} / {}", g.unlocked, LEVELS);
    let tw = h.text_width(&t2, 40.0 * s);
    h.text(ix + iw - tw - 50.0 * s, iy + ih - 120.0 * s, 40.0 * s, &t2, rgba(120, 66, 0, 255));
}

pub fn draw(h: &mut Hud, g: &Game, w: f32, hgt: f32) {
    let l = Layout::new(w, hgt);
    match g.screen {
        Screen::Menu => draw_menu(h, g, &l),
        Screen::Play => draw_play(h, g, &l),
    }
    if let Some((t, _)) = &g.toast {
        let s = l.s;
        let tw = h.text_width(t, 40.0 * s);
        h.rect((l.w - tw) * 0.5 - 30.0 * s, l.h - 130.0 * s, tw + 60.0 * s, 76.0 * s, rgba(40, 6, 2, 230));
        h.text((l.w - tw) * 0.5, l.h - 116.0 * s, 40.0 * s, t, rgba(250, 214, 110, 255));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Atlas;

    fn atlas() -> Atlas {
        Atlas::build(include_bytes!("../assets/font.ttf"), 48.0).unwrap()
    }

    #[test]
    fn tugmalar_ekranga_sigadi_va_tegishmaydi() {
        for &(w, h) in &[(2400.0f32, 1080.0f32), (1920.0, 1080.0), (1600.0, 720.0), (2340.0, 1080.0), (1280.0, 576.0)] {
            let l = Layout::new(w, h);
            for r in [l.left, l.right, l.jump, l.pause, l.restart] {
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= w + 0.5 && r.y + r.h <= h + 0.5, "{w}x{h}: {r:?}");
            }
            assert!(l.left.x + l.left.w <= l.right.x, "chap/o'ng tugma ustma-ust");
            assert!(l.right.x + l.right.w < l.jump.x, "yurish va sakrash tugmalari ustma-ust");
            // dunyo ekranga sig'adi: sakrash cho'qqisi (3 blok + qahramon) tepada ham, pastda ham
            let top = l.tr(false, 0.0, 3.0 + HERO_H).1;
            assert!(top >= -1.0, "{w}x{h}: sakrash tepadan chiqib ketadi ({top})");
            let bot = l.tr(true, 0.0, 3.0 + HERO_H).1;
            assert!(bot <= h + 1.0, "{w}x{h}: pastki dunyoda sakrash chiqib ketadi ({bot})");
        }
    }

    #[test]
    fn eshiklar_ekranda_va_aniqlanadi() {
        for &(w, h) in &[(2400.0f32, 1080.0f32), (1280.0, 576.0)] {
            let l = Layout::new(w, h);
            for n in 1..=LEVELS {
                let (x, y) = l.door_center(n);
                assert_eq!(l.door_at(x, y), Some(n));
                assert!(x > 0.0 && x < w && y > 0.0 && y < h);
            }
            assert_eq!(l.door_at(5.0, 5.0), None);
        }
    }

    #[test]
    fn piksel_matn_va_chizish_ishlaydi() {
        let a = atlas();
        let mut h = Hud::new(&a);
        let w = bits(&mut h, 0.0, 0.0, 4.0, "OYNA", WHITE);
        assert!((w - bits_width("OYNA", 4.0)).abs() < 1e-3);
        assert!(h.v.len() > 100);
        let mut g = Game::new();
        for scr in [Screen::Menu, Screen::Play] {
            g.screen = scr;
            let mut h = Hud::new(&a);
            draw(&mut h, &g, 1920.0, 1080.0);
            assert!(h.v.len() > 200 && h.v.len() % 3 == 0, "{scr:?}: {}", h.v.len());
            assert!(h.v.iter().all(|v| v.x.is_finite() && v.y.is_finite()));
        }
        // har bir raund va holat chizilganda tushib qolmaydi
        for n in 1..=LEVELS {
            g.unlocked = LEVELS;
            g.start(n);
            for st in [State::Run, State::Dying(0.2), State::Winning(0.5)] {
                g.state = st;
                let mut h = Hud::new(&a);
                draw(&mut h, &g, 1280.0, 576.0);
                assert!(h.v.len() > 200);
            }
        }
    }
}
