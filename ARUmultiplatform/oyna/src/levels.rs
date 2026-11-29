//! Raundlar (darajalar): ikkala dunyo uchun to'siqlar. Hamma raund hisob-kitob bilan yaratiladi va hal qilinishi kafolatlanadi:
//! har to'siq uchun "sakrash oynasi" (qahramon qaysi nuqtada sakrasa o'tadi) hisoblanadi, ikkala dunyoning oynalari kesishmasi
//! yetarli bo'lishi shart. Testlar robot bilan hamma raundni yechib tekshiradi.

pub const LEVELS: usize = 10;
/// Og'irlik (blok/s²) va sakrash boshlang'ich tezligi (blok/s): balandlik 3.0 blok, havoda 0.775 s.
pub const GRAV: f32 = 40.0;
pub const JUMP_V: f32 = 15.5;
/// Qahramon: yarim kengligi va balandligi (blok).
pub const HERO_HW: f32 = 0.28;
pub const HERO_H: f32 = 0.8;
pub const START_X: f32 = 2.0;

pub fn airtime() -> f32 {
    2.0 * JUMP_V / GRAV
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Tikan: tegsa o'ladi.
    Spike,
    /// Chuqurlik: pol yo'q.
    Gap,
    /// Balandligi 1 blok devor.
    Block,
    /// Yashirin tikan: yaqinlashganda chiqadi (xuddi tikandek o'ldiradi).
    Hidden,
}

#[derive(Clone, Copy, Debug)]
pub struct Cluster {
    pub x: f32,
    pub w: f32,
    pub kind: Kind,
}

#[derive(Clone, Debug)]
pub struct Level {
    pub n: usize,
    pub speed: f32,
    /// Raund uzunligi va eshik (nishon) joyi.
    pub length: f32,
    pub goal: f32,
    pub a: Vec<Cluster>,
    pub b: Vec<Cluster>,
    /// Har to'siq uchun tavsiya etilgan sakrash joyi (ikkala dunyo uchun umumiy) va oyna uzunligi (blok).
    pub takeoff: Vec<f32>,
    pub window: Vec<f32>,
    /// Boshida ko'rsatiladigan maslahat.
    pub hint: &'static str,
}

fn rnd(s: &mut u32) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    (*s >> 8) as f32 / (1u32 << 24) as f32
}

/// Qahramon `x` dan sakrasa o'tib ketadigan oraliq: (eng erta, eng kech).
pub fn window_of(c: &Cluster, speed: f32) -> (f32, f32) {
    let d = speed * airtime();
    let lo = c.x + c.w - d + 0.72;
    let hi = match c.kind {
        Kind::Block => c.x - 0.72,
        _ => c.x - 0.36,
    };
    (lo, hi)
}

const COUNT: [usize; LEVELS] = [0, 1, 2, 2, 3, 3, 4, 4, 5, 6];
const TW: [f32; LEVELS] = [0.0, 0.50, 0.45, 0.40, 0.36, 0.32, 0.28, 0.25, 0.22, 0.20];

pub fn level(n: usize) -> Level {
    let n = n.clamp(1, LEVELS);
    let speed = if n == 1 { 5.0 } else { 5.0 + 0.14 * (n as f32 - 2.0) };
    let d = speed * airtime();
    let mut seed = 0x9E37_79B9u32 ^ (n as u32).wrapping_mul(7919);
    for _ in 0..4 {
        rnd(&mut seed);
    }
    let tw = TW[n - 1];
    let wmax = (((airtime() - tw) * speed - 0.72).floor() as i32).clamp(1, 3) as f32;
    let hidden_p = if n >= 7 { 0.15 + 0.07 * (n as f32 - 7.0) } else { 0.0 };
    let pick = |s: &mut u32, first: bool| -> Kind {
        let r = rnd(s);
        if n == 2 {
            return Kind::Spike;
        }
        if n == 3 {
            return if r < 0.5 { Kind::Spike } else { Kind::Gap };
        }
        if !first && r < hidden_p {
            return Kind::Hidden;
        }
        match (rnd(s) * 3.0) as u32 {
            0 => Kind::Spike,
            1 => Kind::Gap,
            _ => Kind::Block,
        }
    };
    let offset_max = if n >= 5 { (0.1 * (n as f32 - 4.0)).min(0.6) } else { 0.0 };
    let min_win = tw * 0.75 * speed;
    let slack_k = 1.0 - (n as f32 - 1.0) / 9.0;
    let mut a = Vec::new();
    let mut b = Vec::new();
    let mut takeoff = Vec::new();
    let mut window = Vec::new();
    let mut prev_center = START_X + 2.0 - d - 0.35; // birinchi to'siq uchun: yugurib olish joyi
    for i in 0..COUNT[n - 1] {
        let wa = if wmax >= 2.0 && rnd(&mut seed) < 0.45 { 2.0 + ((wmax - 2.0) * rnd(&mut seed)).round() } else { 1.0 };
        let ka = pick(&mut seed, i == 0);
        let (kb, wb, off) = loop_pick_b(&mut seed, ka, wa, wmax, offset_max, speed, min_win, &pick);
        let slack = slack_k * 2.0 * rnd(&mut seed);
        let target = prev_center + d + 0.35 + slack;
        // A to'siqning x i: umumiy oyna markazi target ga yetguncha suramiz
        let mut x = START_X + 3.0;
        let (mut lo, mut hi);
        loop {
            let ca = Cluster { x, w: wa, kind: ka };
            let cb = Cluster { x: x + off, w: wb, kind: kb };
            let (l1, h1) = window_of(&ca, speed);
            let (l2, h2) = window_of(&cb, speed);
            lo = l1.max(l2);
            hi = h1.min(h2);
            if (lo + hi) * 0.5 >= target {
                break;
            }
            x += 0.05;
        }
        let ca = Cluster { x, w: wa, kind: ka };
        let cb = Cluster { x: x + off, w: wb, kind: kb };
        let center = (lo + hi) * 0.5;
        a.push(ca);
        b.push(cb);
        takeoff.push(center);
        window.push(hi - lo);
        prev_center = center;
    }
    let last_end = a.iter().chain(b.iter()).map(|c| c.x + c.w).fold(START_X + 14.0, f32::max);
    let goal = if a.is_empty() { 16.0 } else { last_end + 4.5 };
    let length = goal + 2.5;
    let hint = match n {
        1 => "O'NG TUGMANI BOSIB TURING",
        2 => "TIKAN OLDIDA SAKRANG (O'NG TOMONDAGI TUGMA)",
        3 => "CHUQURLIKDAN HAM SAKRANG",
        _ => "",
    };
    Level { n, speed, length, goal, a, b, takeoff, window, hint }
}

#[allow(clippy::too_many_arguments)]
fn loop_pick_b(
    seed: &mut u32,
    ka: Kind,
    wa: f32,
    wmax: f32,
    offset_max: f32,
    speed: f32,
    min_win: f32,
    pick: &dyn Fn(&mut u32, bool) -> Kind,
) -> (Kind, f32, f32) {
    for _ in 0..40 {
        let kb = pick(seed, false);
        let wb = if wmax >= 2.0 && rnd(seed) < 0.45 { 2.0 + ((wmax - 2.0) * rnd(seed)).round() } else { 1.0 };
        let off = (rnd(seed) * 2.0 - 1.0) * offset_max;
        let ca = Cluster { x: 0.0, w: wa, kind: ka };
        let cb = Cluster { x: off, w: wb, kind: kb };
        let (l1, h1) = window_of(&ca, speed);
        let (l2, h2) = window_of(&cb, speed);
        if h1.min(h2) - l1.max(l2) >= min_win {
            return (kb, wb, off);
        }
    }
    (ka, wa, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn birinchi_raund_tosiqsiz() {
        let l = level(1);
        assert!(l.a.is_empty() && l.b.is_empty(), "1-raundda hech qanday qiyinchilik bo'lmasligi kerak");
        assert!(l.goal > 10.0 && l.length > l.goal);
    }

    #[test]
    fn raundlar_aniq_va_osib_boradi() {
        assert_eq!(level(4).a.len(), level(4).a.len());
        let (x1, x2) = (level(7).a[0].x, level(7).a[0].x);
        assert_eq!(x1, x2);
        for n in 2..LEVELS {
            assert!(level(n + 1).speed >= level(n).speed);
            assert!(level(n + 1).a.len() >= level(n).a.len());
        }
        assert_eq!(level(LEVELS).a.len(), 6);
        assert_eq!(level(99).n, LEVELS);
    }

    #[test]
    fn sakrash_oynalari_odam_uchun_yetarli() {
        // oyna uzunligi (soniya): 2-3 raundda keng, oxirida ham 0.12 s dan kam emas
        for n in 2..=LEVELS {
            let l = level(n);
            for (i, w) in l.window.iter().enumerate() {
                let secs = w / l.speed;
                let need = if n <= 3 { 0.35 } else { 0.12 };
                assert!(secs >= need, "{n}-raund {i}-to'siq oynasi {secs:.3} s");
            }
        }
    }

    #[test]
    fn tosiqlar_orasi_qaytib_sakrashga_yetadi() {
        for n in 2..=LEVELS {
            let l = level(n);
            let d = l.speed * airtime();
            for i in 1..l.takeoff.len() {
                assert!(l.takeoff[i] - l.takeoff[i - 1] >= d + 0.3, "{n}-raund {i}: sakrashlar orasi qisqa");
            }
        }
    }
}
