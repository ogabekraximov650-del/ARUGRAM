//! O'yin mantig'i (GL siz): ikki qahramon (yuqoridagi o'ngga yurganda pastdagi chapga yuradi), fizika, o'lim, g'alaba,
//! menyu/raund holati, teginish boshqaruvi va saqlash.
use crate::audio::Sfx;
use crate::levels::*;
use crate::ui::{Btn, Layout};

pub const STEP: f32 = 1.0 / 120.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Hero {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub grounded: bool,
    pub coyote: f32,
    /// Yurish fazasi (oyoq animatsiyasi uchun).
    pub phase: f32,
    pub facing: f32,
}

impl Hero {
    fn new() -> Hero {
        Hero { x: START_X, y: 0.0, vy: 0.0, grounded: true, coyote: 0.0, phase: 0.0, facing: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// -1 chapga, 0 tik, 1 o'ngga (o'yinchi boshqaruvi: yuqori dunyo shu yo'nalishda, pastki dunyo ko'zgu).
    pub dir: f32,
    pub jump: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    None,
    Died,
    Won,
}

/// Bitta raundni o'ynash (aniq, vaqt qadami bilan).
pub struct Play {
    pub level: Level,
    pub a: Hero,
    pub b: Hero,
    pub t: f32,
    jump_buf: f32,
}

fn supported(cl: &[Cluster], x: f32) -> bool {
    // oyoq oralig'i butunlay chuqurlik ichida bo'lmasa — tayanch bor
    let (l, r) = (x - 0.25, x + 0.25);
    !cl.iter().any(|c| c.kind == Kind::Gap && l >= c.x && r <= c.x + c.w)
}

fn step_hero(h: &mut Hero, cl: &[Cluster], speed: f32, dir: f32, jump: bool, dt: f32) {
    // gorizontal
    let mut nx = h.x + dir * speed * dt;
    for c in cl.iter().filter(|c| c.kind == Kind::Block) {
        if h.y < 0.95 {
            let (l, r) = (c.x, c.x + c.w);
            if nx + HERO_HW > l && nx - HERO_HW < r {
                if dir > 0.0 && h.x + HERO_HW <= l + 1e-3 {
                    nx = l - HERO_HW;
                } else if dir < 0.0 && h.x - HERO_HW >= r - 1e-3 {
                    nx = r + HERO_HW;
                }
            }
        }
    }
    if nx != h.x {
        h.facing = if nx > h.x { 1.0 } else { -1.0 };
        h.phase += (nx - h.x).abs() * 3.0;
    }
    h.x = nx.max(0.4);
    // sakrash
    if jump && (h.grounded || h.coyote > 0.0) {
        h.vy = JUMP_V;
        h.grounded = false;
        h.coyote = 0.0;
    }
    // vertikal
    h.vy -= GRAV * dt;
    let ny = h.y + h.vy * dt;
    let mut land: Option<f32> = None;
    if h.y >= -1e-4 && ny <= 0.0 && supported(cl, h.x) {
        land = Some(0.0);
    }
    for c in cl.iter().filter(|c| c.kind == Kind::Block) {
        if h.y >= 1.0 - 1e-4 && ny <= 1.0 && h.x + HERO_HW > c.x && h.x - HERO_HW < c.x + c.w {
            land = Some(land.map_or(1.0, |g: f32| g.max(1.0)));
        }
    }
    let was = h.grounded;
    match land {
        Some(g) if h.vy <= 0.0 => {
            h.y = g;
            h.vy = 0.0;
            h.grounded = true;
        }
        _ => {
            h.y = ny;
            h.grounded = false;
        }
    }
    if h.grounded {
        h.coyote = 0.09;
    } else if was {
        h.coyote = 0.09;
    } else {
        h.coyote = (h.coyote - dt).max(0.0);
    }
}

fn deadly(h: &Hero, cl: &[Cluster]) -> bool {
    if h.y < -1.8 {
        return true;
    }
    for c in cl.iter().filter(|c| matches!(c.kind, Kind::Spike | Kind::Hidden)) {
        let (l, r) = (c.x + 0.12, c.x + c.w - 0.12);
        if h.x + HERO_HW > l && h.x - HERO_HW < r && h.y < 0.55 && h.y + HERO_H > 0.0 {
            return true;
        }
    }
    false
}

impl Play {
    pub fn new(n: usize) -> Play {
        Play { level: level(n), a: Hero::new(), b: Hero::new(), t: 0.0, jump_buf: 0.0 }
    }

    pub fn restart(&mut self) {
        *self = Play::new(self.level.n);
    }

    /// Bir vaqt qadami. `inp.jump` — sakrash bosildi (yangi bosish).
    pub fn step(&mut self, dt: f32, inp: Input) -> Event {
        self.t += dt;
        if inp.jump {
            self.jump_buf = 0.12;
        } else {
            self.jump_buf = (self.jump_buf - dt).max(0.0);
        }
        let jump = self.jump_buf > 0.0;
        let sp = self.level.speed;
        let (la, lb) = (&self.level.a, &self.level.b);
        step_hero(&mut self.a, la, sp, inp.dir, jump, dt);
        step_hero(&mut self.b, lb, sp, inp.dir, jump, dt);
        // sakrash ishlatilgan bo'lsa buferni bo'shatamiz
        if jump && (!self.a.grounded || !self.b.grounded) && (self.a.vy > 10.0 || self.b.vy > 10.0) {
            self.jump_buf = 0.0;
        }
        if deadly(&self.a, la) || deadly(&self.b, lb) {
            return Event::Died;
        }
        if self.a.x >= self.level.goal && self.b.x >= self.level.goal {
            return Event::Won;
        }
        Event::None
    }

    /// Yashirin tikan ko'rinadimi (qahramon yaqinlashganda).
    pub fn hidden_visible(&self, hero_x: f32, c: &Cluster) -> bool {
        c.kind != Kind::Hidden || hero_x >= c.x - 3.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Run,
    /// O'lim: qayta boshlashgacha qolgan vaqt.
    Dying(f32),
    /// Raund tugadi: keyingisigacha qolgan vaqt.
    Winning(f32),
}

pub struct Game {
    pub screen: Screen,
    pub play: Play,
    pub state: State,
    pub w: f32,
    pub h: f32,
    /// Ochilgan raundlar (1..=LEVELS) va tugatilganlar.
    pub unlocked: usize,
    pub done: [bool; LEVELS],
    pub deaths: u32,
    /// Shu raunddagi urinishlar.
    pub attempts: u32,
    /// O'lim chaqnashi va silkinish (0..1).
    pub flash: f32,
    /// Vaqtinchalik xabar.
    pub toast: Option<(String, f32)>,
    pub sfx: Vec<Sfx>,
    pub time: f32,
    touches: Vec<(i32, Btn)>,
    pub dir: f32,
    jump_edge: bool,
    acc: f32,
    pub dirty: bool,
}

impl Game {
    pub fn new() -> Game {
        Game {
            screen: Screen::Menu,
            play: Play::new(1),
            state: State::Run,
            w: 1920.0,
            h: 1080.0,
            unlocked: 1,
            done: [false; LEVELS],
            deaths: 0,
            attempts: 0,
            flash: 0.0,
            toast: None,
            sfx: Vec::new(),
            time: 0.0,
            touches: Vec::new(),
            dir: 0.0,
            jump_edge: false,
            acc: 0.0,
            dirty: false,
        }
    }

    pub fn layout(&self) -> Layout {
        Layout::new(self.w, self.h)
    }

    pub fn say(&mut self, s: &str) {
        self.toast = Some((s.to_string(), 2.0));
    }

    pub fn start(&mut self, n: usize) {
        let n = n.clamp(1, self.unlocked.max(1));
        self.play = Play::new(n);
        self.screen = Screen::Play;
        self.state = State::Run;
        self.attempts = 1;
        self.touches.clear();
        self.recompute();
    }

    pub fn to_menu(&mut self) {
        self.screen = Screen::Menu;
        self.touches.clear();
        self.recompute();
    }

    fn recompute(&mut self) {
        let (mut l, mut r) = (false, false);
        for (_, b) in &self.touches {
            match b {
                Btn::Left => l = true,
                Btn::Right => r = true,
                _ => {}
            }
        }
        self.dir = (r as i32 - l as i32) as f32;
    }

    pub fn touch_down(&mut self, id: i32, x: f32, y: f32) {
        let l = self.layout();
        match self.screen {
            Screen::Menu => {
                if let Some(n) = l.door_at(x, y) {
                    if n <= self.unlocked {
                        self.start(n);
                    } else {
                        self.say("AVVAL OLDINGI RAUNDNI TUGATING");
                    }
                }
            }
            Screen::Play => {
                if l.pause.hit(x, y) {
                    self.to_menu();
                    return;
                }
                if l.restart.hit(x, y) {
                    self.restart();
                    return;
                }
                let b = if l.left.hit(x, y) {
                    Some(Btn::Left)
                } else if l.right.hit(x, y) {
                    Some(Btn::Right)
                } else if l.jump.hit(x, y) || x > self.w * 0.55 && y > self.h * 0.3 {
                    Some(Btn::Jump)
                } else {
                    None
                };
                if let Some(b) = b {
                    if b == Btn::Jump {
                        self.jump_edge = true;
                    }
                    self.touches.push((id, b));
                    self.recompute();
                }
            }
        }
    }

    pub fn touch_up(&mut self, id: i32) {
        self.touches.retain(|(i, _)| *i != id);
        self.recompute();
    }

    pub fn touch_cancel(&mut self) {
        self.touches.clear();
        self.recompute();
    }

    pub fn restart(&mut self) {
        self.play.restart();
        self.state = State::Run;
        self.attempts += 1;
    }

    pub fn is_pressed(&self, b: Btn) -> bool {
        self.touches.iter().any(|(_, x)| *x == b)
    }

    pub fn jump_held(&self) -> bool {
        self.touches.iter().any(|(_, b)| *b == Btn::Jump)
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        self.toast = match self.toast.take() {
            Some((t, left)) if left - dt > 0.0 => Some((t, left - dt)),
            _ => None,
        };
        self.flash = (self.flash - dt * 2.2).max(0.0);
        if self.screen != Screen::Play {
            return;
        }
        match self.state {
            State::Dying(t) => {
                if t - dt <= 0.0 {
                    self.restart();
                } else {
                    self.state = State::Dying(t - dt);
                }
                return;
            }
            State::Winning(t) => {
                if t - dt <= 0.0 {
                    let n = self.play.level.n;
                    if n >= LEVELS {
                        self.to_menu();
                        self.say("HAMMA RAUNDLAR TUGADI! TEZ ORADA YANGILARI");
                    } else {
                        self.start(n + 1);
                    }
                } else {
                    self.state = State::Winning(t - dt);
                }
                return;
            }
            State::Run => {}
        }
        self.acc += dt.min(0.1);
        while self.acc >= STEP {
            self.acc -= STEP;
            let inp = Input { dir: self.dir, jump: std::mem::take(&mut self.jump_edge) };
            match self.play.step(STEP, inp) {
                Event::None => {}
                Event::Died => {
                    self.deaths += 1;
                    self.flash = 1.0;
                    self.sfx.push(Sfx::Hurt);
                    self.state = State::Dying(0.45);
                    self.dirty = true;
                    break;
                }
                Event::Won => {
                    let n = self.play.level.n;
                    self.done[n - 1] = true;
                    self.unlocked = self.unlocked.max((n + 1).min(LEVELS));
                    self.sfx.push(Sfx::Craft);
                    self.state = State::Winning(0.9);
                    self.dirty = true;
                    break;
                }
            }
        }
    }

    // ---- saqlash ----
    pub fn encode(&self) -> Vec<u8> {
        let mut o = b"OY1".to_vec();
        o.push(self.unlocked as u8);
        o.extend_from_slice(&self.deaths.to_le_bytes());
        let mut mask = 0u16;
        for (i, d) in self.done.iter().enumerate() {
            if *d {
                mask |= 1 << i;
            }
        }
        o.extend_from_slice(&mask.to_le_bytes());
        o
    }

    pub fn decode(&mut self, d: &[u8]) -> bool {
        if d.len() < 10 || &d[0..3] != b"OY1" {
            return false;
        }
        let un = d[3] as usize;
        if un == 0 || un > LEVELS {
            return false;
        }
        self.unlocked = un;
        self.deaths = u32::from_le_bytes([d[4], d[5], d[6], d[7]]);
        let mask = u16::from_le_bytes([d[8], d[9]]);
        for i in 0..LEVELS {
            self.done[i] = mask & (1 << i) != 0;
        }
        true
    }
}

impl Default for Game {
    fn default() -> Self {
        Game::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Robot: o'ngga yuradi va har to'siq oynasining markazida (jitter bilan) sakraydi.
    fn bot(n: usize, jitter: f32) -> (Event, usize, f32) {
        let mut p = Play::new(n);
        let mut next = 0;
        let dt = 1.0 / 240.0;
        let mut jumped_for = usize::MAX;
        for _ in 0..(120.0 / dt) as usize {
            let mut jump = false;
            if next < p.level.takeoff.len() {
                let half = p.level.window[next] * 0.5;
                let tx = p.level.takeoff[next] + jitter * half;
                if p.a.x >= tx && p.a.grounded && jumped_for != next {
                    jump = true;
                    jumped_for = next;
                    next += 1;
                }
            }
            let ev = p.step(dt, Input { dir: 1.0, jump });
            if ev != Event::None {
                return (ev, next, p.t);
            }
        }
        (Event::None, next, p.t)
    }

    #[test]
    fn robot_hamma_raundni_yechadi() {
        for n in 1..=LEVELS {
            for j in [0.0, 0.6, -0.6] {
                let (ev, _, t) = bot(n, j);
                assert_eq!(ev, Event::Won, "{n}-raund, jitter {j}: yechilmadi");
                assert!(t < 12.0, "{n}-raund juda uzoq: {t}");
            }
        }
    }

    #[test]
    fn birinchi_raundda_faqat_yurish_yetadi() {
        let mut p = Play::new(1);
        let mut ev = Event::None;
        for _ in 0..(30.0 / STEP) as usize {
            ev = p.step(STEP, Input { dir: 1.0, jump: false });
            if ev != Event::None {
                break;
            }
        }
        assert_eq!(ev, Event::Won);
    }

    #[test]
    fn sakramasdan_yurish_keyingi_raundlarda_oladi() {
        for n in 2..=LEVELS {
            let mut p = Play::new(n);
            let mut ev = Event::None;
            for _ in 0..(40.0 / STEP) as usize {
                ev = p.step(STEP, Input { dir: 1.0, jump: false });
                if ev != Event::None {
                    break;
                }
            }
            // devor to'xtatadi yoki tikan/chuqurlik o'ldiradi: g'alaba yo'q
            assert_ne!(ev, Event::Won, "{n}-raundni sakramasdan yutib bo'lmasligi kerak");
        }
    }

    #[test]
    fn tik_tursa_hech_narsa_bolmaydi() {
        let mut p = Play::new(5);
        for _ in 0..(10.0 / STEP) as usize {
            assert_eq!(p.step(STEP, Input::default()), Event::None);
        }
        assert!((p.a.x - START_X).abs() < 1e-4 && (p.b.x - START_X).abs() < 1e-4);
    }

    #[test]
    fn ikki_dunyo_bir_xil_boshqaruvda() {
        // o'ngga bosilsa ikkala qahramon o'z "oldinga" yo'nalishida yuradi (ekranda: yuqori o'ngga, pastki chapga)
        let mut p = Play::new(1);
        for _ in 0..60 {
            p.step(STEP, Input { dir: 1.0, jump: false });
        }
        assert!(p.a.x > START_X + 2.0 && (p.a.x - p.b.x).abs() < 1e-4);
        let l = Layout::new(1920.0, 1080.0);
        let (ta, tb) = (l.tr(false, 5.0, 3.0), l.tr(true, 5.0, 3.0));
        let (ta2, tb2) = (l.tr(false, 7.0, 3.0), l.tr(true, 7.0, 3.0));
        assert!(ta2.0 > ta.0, "yuqori dunyo o'ngga siljiydi");
        assert!(tb2.0 < tb.0, "pastki dunyo ekranda chapga siljiydi");
        // yuqori qahramon yuqorida, pastki — ko'zgu chizig'idan pastda
        assert!(ta.1 < l.h * 0.5 && tb.1 > l.h * 0.5);
    }

    #[test]
    fn fizika_sakrash_balandligi() {
        let mut p = Play::new(1);
        for _ in 0..30 {
            p.step(STEP, Input::default());
        }
        let mut apex = 0.0f32;
        let mut air = 0.0;
        p.step(STEP, Input { dir: 0.0, jump: true });
        for _ in 0..(2.0 / STEP) as usize {
            apex = apex.max(p.a.y);
            if !p.a.grounded {
                air += STEP;
            } else {
                break;
            }
            p.step(STEP, Input::default());
        }
        assert!((apex - 3.0).abs() < 0.1, "balandlik {apex}");
        assert!((air - airtime()).abs() < 0.06, "havoda {air}");
    }

    #[test]
    fn teginish_boshqaruvi_chap_yurish_ong_sakrash() {
        let mut g = Game::new();
        g.start(1);
        let l = g.layout();
        // chap tomondagi "o'ng" tugma bosilsa — yuradi
        g.touch_down(1, l.right.x + 10.0, l.right.y + 10.0);
        assert_eq!(g.dir, 1.0);
        // ayni paytda o'ng tomondagi sakrash tugmasi (ko'p barmoq)
        g.touch_down(2, l.jump.x + 10.0, l.jump.y + 10.0);
        assert_eq!(g.dir, 1.0, "sakrash yurishni to'xtatmasligi kerak");
        assert!(g.jump_held());
        g.touch_up(1);
        assert_eq!(g.dir, 0.0);
        g.touch_down(3, l.left.x + 10.0, l.left.y + 10.0);
        assert_eq!(g.dir, -1.0);
        // chap tugmalar ekranning chap yarmida, sakrash — o'ng yarmida
        assert!(l.left.x + l.left.w < g.w * 0.5 && l.right.x + l.right.w < g.w * 0.5);
        assert!(l.jump.x > g.w * 0.5);
    }

    #[test]
    fn olim_va_qayta_boshlash_va_tugatish() {
        let mut g = Game::new();
        g.unlocked = 3;
        g.start(2);
        // sakramasdan tikanga yuramiz
        g.touches.push((1, Btn::Right));
        g.recompute();
        let mut died = false;
        for _ in 0..(20.0 / STEP) as usize {
            g.update(STEP);
            if matches!(g.state, State::Dying(_)) {
                died = true;
                break;
            }
        }
        assert!(died && g.deaths == 1 && g.flash > 0.9);
        g.touches.clear();
        g.recompute();
        for _ in 0..(1.0 / STEP) as usize {
            g.update(STEP);
        }
        assert_eq!(g.state, State::Run);
        assert_eq!(g.attempts, 2);
        assert!((g.play.a.x - START_X).abs() < 1e-3, "qahramon boshiga qaytdi");
        // 1-raundni oxirigacha yurib tugatish: keyingisi ochiladi va boshlanadi
        g.start(1);
        g.touches.push((1, Btn::Right));
        g.recompute();
        for _ in 0..(20.0 / STEP) as usize {
            g.update(STEP);
            if matches!(g.state, State::Winning(_)) {
                break;
            }
        }
        assert!(g.done[0] && g.unlocked >= 2);
        for _ in 0..(2.0 / STEP) as usize {
            g.update(STEP);
        }
        assert_eq!(g.play.level.n, 2, "keyingi raund boshlandi");
    }

    #[test]
    fn menyu_eshiklari_va_qulf() {
        let mut g = Game::new();
        let l = g.layout();
        let (x, y) = l.door_center(5);
        g.touch_down(1, x, y);
        assert_eq!(g.screen, Screen::Menu, "ochilmagan raund qulflangan");
        g.unlocked = 5;
        g.touch_down(1, x, y);
        assert_eq!(g.screen, Screen::Play);
        assert_eq!(g.play.level.n, 5);
        // pauza tugmasi menyuga qaytaradi
        g.touch_down(2, l.pause.x + 5.0, l.pause.y + 5.0);
        assert_eq!(g.screen, Screen::Menu);
    }

    #[test]
    fn saqlash_aylanadi() {
        let mut g = Game::new();
        g.unlocked = 7;
        g.deaths = 123;
        g.done[0] = true;
        g.done[5] = true;
        let b = g.encode();
        let mut h = Game::new();
        assert!(h.decode(&b));
        assert_eq!((h.unlocked, h.deaths, h.done[0], h.done[5], h.done[1]), (7, 123, true, true, false));
        assert!(!h.decode(b"xx"));
    }
}
