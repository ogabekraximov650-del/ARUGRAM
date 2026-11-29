//! O'yin mantig'i (GL siz): teginish boshqaruvi, o'yinchi, blok qo'yish/buzish, pauza va sozlamalar, saqlash.
use crate::audio::Sfx;
use crate::blocks::*;
use crate::entity::{self, Mob, Particle};
use crate::items::{self, Inventory, Item, Stack};
use crate::net::Net;
use crate::math::*;
use crate::mesh::Vertex;
use crate::planet::*;
use crate::player::{Input, Player, FLY_MULT};
use crate::ray::{raycast, Hit};
use crate::sky::{self, DAY_SECS};
use crate::ui::*;
use crate::vitals::Vitals;
use crate::world::World;
use std::collections::HashMap;
use std::sync::Arc;

pub const DEEP_NAMES: [&str; 6] = ["YUZA", "YER QOBIG'I", "YUQORI MANTIYA", "PASTKI MANTIYA", "TASHQI YADRO", "ICHKI YADRO"];
/// Har bir bosqichdagi radius ulushi (yuza — joyida, qobiq ~10 km chuqurlikda).
const DEEP_F: [f64; 6] = [1.0, 0.9990, 0.95, 0.75, 0.37, 0.15];

/// Blok qo'yish/buzish masofasi (blok): 28 blok = 7 m.
pub const REACH: f64 = 28.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Joy { c: (f32, f32), k: (f32, f32) },
    Look,
    Btn(Btn),
}

/// Ilova (App) bajarishi kerak bo'lgan so'rovlar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Req {
    /// O'lchamni almashtirish (0 — Yer, 1 — Oy).
    Dim(u8),
    /// Saqlash o'rnini almashtirish (1..=3).
    Slot(u8),
}

#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub id: i32,
    pub role: Role,
    pub last: (f32, f32),
}

pub struct Game {
    pub world: Arc<World>,
    pub player: Player,
    pub hotbar: [u8; 9],
    pub sel: usize,
    pub mode: Mode,
    pub time: f32,
    pub quality: usize,
    pub sens: f32,
    pub w: f32,
    pub h: f32,
    pub touches: Vec<Touch>,
    pub target: Option<Hit>,
    /// Qayta qurish kerak bo'lgan ustunlar (yuz, cu, cv).
    pub dirty: Vec<(u8, i32, i32)>,
    pub toast: Option<(String, f32)>,
    pub fps: f32,
    pub loading: f32,
    act_t: f32,
    /// Omon qolish rejimi (hayot, ochlik, buzish vaqti, uchish yo'q).
    pub survival: bool,
    pub vitals: Vitals,
    /// Qayta tug'ilish joyi.
    pub spawn: D3,
    airborne: bool,
    peak_r: f64,
    break_t: f32,
    break_cell: Option<Cell>,
    was_ground: bool,
    prev_pos: D3,
    /// Omon qolish inventari (0..9 — tez panel).
    pub inv: Inventory,
    pub cursor: Stack,
    pub grid: [Stack; 9],
    pub station: Station,
    fuel_left: u32,
    pub mobs: Vec<Mob>,
    pub parts: Vec<Particle>,
    crops: Vec<(Cell, f32)>,
    rng: u32,
    pub rain: f32,
    rain_to: f32,
    weather_t: f32,
    /// Chalinishi kerak bo'lgan tovushlar (ilova bo'shatadi).
    pub sfx: Vec<Sfx>,
    step_d: f32,
    step_pos: D3,
    hit_cd: f32,
    spawn_t: f32,
    cursor_pos: (f32, f32),
    recipes: Vec<items::Recipe>,
    /// Atrofdagi blok ustunlari tayyormi (yo'q bo'lsa yurish to'xtaydi: o'yinchi hali chizilmagan yerga kirib ketmasin).
    pub ground_ready: bool,
    wait_t: f32,
    pub chests: HashMap<ChestKey, [Stack; 27]>,
    chest_cell: Option<Cell>,
    speed_t: f32,
    jump_t: f32,
    pub dim: u8,
    pub request: Option<Req>,
    pub slot: u8,
    /// Yer qatlami bosqichi: 0 yuza, 1 qobiq, 2 yuqori mantiya, 3 pastki mantiya, 4 tashqi yadro, 5 ichki yadro.
    pub deep_stage: u8,
    /// Uchinchi shaxs ko'rinishi (PUBG kabi): kamera orqada, qahramon ko'rinadi.
    pub third: bool,
    /// Rasmdan yasalgan qahramon (yo'q bo'lsa — oddiy odam modeli).
    pub avatar: Option<std::sync::Arc<crate::avatar::Avatar>>,
    pub net: Option<Net>,
    /// O'lchamlar bo'yicha oxirgi joy (boshqa o'lchamga o'tib, qaytganda tiklanadi).
    pub dim_pos: [Option<D3>; 2],
    /// Yil fasli [0,1): 0 — 1-yanvar. Boshlanishda haqiqiy sana bo'yicha.
    pub season: f32,
    /// Muhit tovushlari: (shamol, suv, qushlar, chirildoq).
    pub ambient: [f32; 4],
    amb_t: f32,
    water_d: f32,
}

/// O'yin sessiyalari orasida saqlanadigan holat.
pub struct Saved {
    pub pos: D3,
    pub heading: D3,
    pub pitch: f32,
    pub flying: bool,
    pub hotbar: [u8; 9],
    pub sel: usize,
    pub time: f32,
    pub quality: usize,
    pub sens: f32,
    pub survival: bool,
    pub health: f32,
    pub hunger: f32,
    pub inv: Inventory,
    pub chests: Vec<(ChestKey, [Stack; 27])>,
    /// O'lcham: 0 — Yer, 1 — Oy.
    pub dim: u8,
}

/// Sandiq kaliti: (yuz, u, v, r).
pub type ChestKey = (u8, i64, i64, i64);

pub fn chest_key(c: &Cell) -> ChestKey {
    (c.f, c.u, c.v, c.r)
}

/// O'lchamga bog'langan sandiq kaliti (Oy sandiqlari Yernikiga aralashmasin).
pub fn chest_key_dim(c: &Cell, dim: u8) -> ChestKey {
    (c.f + 8 * dim, c.u, c.v, c.r)
}

/// Zamin turiga mos qadam tovushi.
pub fn step_sfx(b: u8) -> Sfx {
    match b {
        SAND => Sfx::StepSand,
        SNOW => Sfx::StepSnow,
        STONE | COBBLE | COAL_ORE | IRON_ORE | GOLD_ORE | DIAMOND_ORE | REDSTONE_ORE | BRICK | FURNACE | GLASS | CRYSTAL => Sfx::StepStone,
        PLANK | LOG | CRAFTING | CHEST | LOOTCHEST | ENCHANT => Sfx::StepWood,
        _ => Sfx::StepGrass,
    }
}

/// Yer turi va iqlimga qarab hayvon tanlaydi: o'rmonda kiyik, cho'lda tuya, qor/tundrada ayiq, dalada sigir-qo'y-tovuq.
pub fn pick_animal(surface: u8, bio: u8, r: f32) -> Option<u8> {
    use crate::earth;
    match surface {
        SAND if bio == earth::DESERT => Some(entity::CAMEL),
        SNOW => Some(entity::BEAR),
        GRASS if bio == earth::FOREST => Some(if r < 0.6 { entity::DEER } else if r < 0.8 { entity::COW } else { entity::SHEEP }),
        GRASS => Some(if r < 0.3 { entity::COW } else if r < 0.6 { entity::SHEEP } else if r < 0.85 { entity::CHICKEN } else { entity::DEER }),
        DRYGRASS => Some(if r < 0.6 { entity::DEER } else { entity::SHEEP }),
        _ => None,
    }
}

/// Haqiqiy sana bo'yicha yil fasli [0,1).
pub fn real_season() -> f32 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    (((secs / 86400.0) % 365.2425) / 365.2425) as f32
}

/// Fasl nomi (shimoliy yarim shar) va keyingi faslning o'rtasi.
pub fn season_name(f: f32) -> &'static str {
    match f {
        x if (0.17..0.42).contains(&x) => "BAHOR",
        x if (0.42..0.67).contains(&x) => "YOZ",
        x if (0.67..0.92).contains(&x) => "KUZ",
        _ => "QISH",
    }
}

fn bump(x: f32, c: f32, w: f32) -> f32 {
    let d = (x - c).abs().min((x - c + 1.0).abs()).min((x - c - 1.0).abs());
    (1.0 - d / w).clamp(0.0, 1.0)
}

/// Boshlanish joyi: Toshkent (41.3° sh.k., 69.28° sh.u.) yoki eng yaqin quruqlik.
pub fn find_spawn(world: &World) -> D3 {
    let g = &world.gen;
    for k in 0..200 {
        let (dla, dlo) = if k == 0 { (0.0, 0.0) } else { ((k as f64 * 0.37).sin() * k as f64 * 0.05, (k as f64 * 0.37).cos() * k as f64 * 0.05) };
        let d = crate::earth::latlon_dir(41.3 + dla, 69.28 + dlo);
        let (f, a, b) = dir_to_face(d);
        let (u, v) = (a as i64, b as i64);
        if u < 300 || v < 300 || u > N - 300 || v > N - 300 {
            continue;
        }
        let (s, kind) = g.surf_at(f, u, v);
        if s > SEA_R + 2 && kind != SNOW {
            let mut p = d_mul(dir(f, u as f64 + 0.5, v as f64 + 0.5), s as f64 + 1.0 + 0.01);
            let pl = Player::new(p);
            let mut tries = 0;
            while pl.collides(world, p) && tries < 120 {
                p = d_add(p, d_mul(d_norm(p), 1.0));
                tries += 1;
            }
            return p;
        }
    }
    d_mul([0.0, 1.0, 0.0], SEA_R as f64 + 80.0)
}

impl Game {
    pub fn new(world: Arc<World>, saved: Option<Saved>) -> Game {
        let spawn = find_spawn(&world);
        let mut g = Game {
            world,
            player: Player::new(spawn),
            hotbar: [GRASS, DIRT, STONE, SAND, LOG, LEAF, PLANK, WHITE, CRYSTAL],
            sel: 0,
            mode: Mode::Play,
            time: sky::PHASE_DAY,
            quality: 1,
            sens: 1.0,
            w: 1920.0,
            h: 1080.0,
            touches: Vec::new(),
            target: None,
            dirty: Vec::new(),
            toast: None,
            fps: 0.0,
            loading: 0.0,
            act_t: 0.0,
            survival: false,
            vitals: Vitals::new(),
            spawn,
            airborne: false,
            peak_r: 0.0,
            break_t: 0.0,
            break_cell: None,
            was_ground: false,
            prev_pos: spawn,
            inv: Inventory::default(),
            cursor: Stack::EMPTY,
            grid: [Stack::EMPTY; 9],
            station: Station::Hand,
            fuel_left: 0,
            mobs: Vec::new(),
            parts: Vec::new(),
            crops: Vec::new(),
            rng: 0x2545_F491,
            rain: 0.0,
            rain_to: 0.0,
            weather_t: 120.0,
            sfx: Vec::new(),
            step_d: 0.0,
            step_pos: spawn,
            hit_cd: 0.0,
            spawn_t: 1.0,
            cursor_pos: (0.0, 0.0),
            recipes: items::recipes(),
            ground_ready: true,
            wait_t: 0.0,
            chests: HashMap::new(),
            chest_cell: None,
            speed_t: 0.0,
            jump_t: 0.0,
            dim: 0,
            request: None,
            slot: 1,
            deep_stage: 0,
            third: false,
            avatar: None,
            net: None,
            dim_pos: [None, None],
            season: real_season(),
            ambient: [0.0; 4],
            amb_t: 5.0,
            water_d: 0.0,
        };
        if let Some(s) = saved {
            g.player.pos = s.pos;
            g.player.heading = s.heading;
            g.player.pitch = s.pitch;
            g.player.flying = s.flying;
            g.hotbar = s.hotbar;
            g.sel = s.sel.min(8);
            g.time = s.time;
            g.quality = s.quality.min(2);
            g.sens = s.sens.clamp(0.4, 2.5);
            g.survival = s.survival;
            g.vitals.health = s.health.clamp(0.0, crate::vitals::MAX_HP);
            g.vitals.hunger = s.hunger.clamp(0.0, crate::vitals::MAX_FOOD);
            g.prev_pos = g.player.pos;
            g.step_pos = g.player.pos;
            g.inv = s.inv;
            g.chests = s.chests.into_iter().collect();
            g.dim = s.dim;
            if g.survival {
                g.player.flying = false;
            }
            if g.vitals.health <= 0.0 {
                g.vitals.health = crate::vitals::MAX_HP;
            }
        }
        g
    }

    pub fn resize(&mut self, w: f32, h: f32) {
        self.w = w;
        self.h = h;
    }

    fn layout(&self) -> Layout {
        Layout::new(self.w, self.h)
    }

    pub fn say(&mut self, s: &str) {
        self.toast = Some((s.to_string(), 2.2));
    }

    fn has(&self, f: impl Fn(&Role) -> bool) -> bool {
        self.touches.iter().any(|t| f(&t.role))
    }

    fn held(&self, b: Btn) -> bool {
        self.has(|r| *r == Role::Btn(b))
    }

    pub fn touch_down(&mut self, id: i32, x: f32, y: f32) {
        let l = self.layout();
        match self.mode {
            Mode::Pause => {
                if let Some(a) = l.pause_at(x, y) {
                    self.pause_action(a);
                }
            }
            Mode::Inv => {
                let c = l.inv_close();
                let (px, py, pw, ph) = l.inv_panel();
                if c.hit(x, y) || x < px || x > px + pw || y < py || y > py + ph {
                    self.mode = Mode::Play;
                } else if let Some(i) = l.inv_at(x, y) {
                    self.hotbar[self.sel] = PLACEABLE[i];
                    self.mode = Mode::Play;
                }
            }
            Mode::Craft => {
                self.cursor_pos = (x, y);
                let (px, py, pw, ph) = l.craft_panel();
                match l.craft_at(x, y, self.station) {
                    Some(CraftHit::Close) => self.close_craft(),
                    Some(CraftHit::Inv(i)) => items::click_slot(&mut self.inv.s[i], &mut self.cursor),
                    Some(CraftHit::Grid(i)) => {
                        if self.station == Station::Chest {
                            if let Some(ch) = self.chest_cell.and_then(|c| self.chests.get_mut(&chest_key_dim(&c, self.dim))) {
                                items::click_slot(&mut ch[i], &mut self.cursor);
                            }
                        } else {
                            items::click_slot(&mut self.grid[i], &mut self.cursor);
                        }
                    }
                    Some(CraftHit::Result) => self.take_result(),
                    None => {
                        if self.cursor.is_empty() && (x < px || x > px + pw || y < py || y > py + ph) {
                            self.close_craft();
                        }
                    }
                }
            }
            Mode::Dead => {
                let (bx, by, bw, bh) = l.respawn_btn();
                if x >= bx && x <= bx + bw && y >= by && y <= by + bh {
                    self.respawn();
                }
            }
            Mode::Play => {
                if let Some(b) = l.button_at(x, y, self.player.flying, self.survival) {
                    match b {
                        Btn::Pause => self.mode = Mode::Pause,
                        Btn::Inv => self.open_inv(),
                        Btn::Fly => {
                            self.player.flying = !self.player.flying;
                            self.player.vel = [0.0; 3];
                            let t = if self.player.flying { "UCHISH YOQILDI" } else { "UCHISH O'CHIRILDI" };
                            self.say(t);
                        }
                        Btn::Speed => {
                            self.player.fly_level = (self.player.fly_level + 1) % FLY_MULT.len();
                        }
                        Btn::Break | Btn::Place => {
                            self.touches.push(Touch { id, role: Role::Btn(b), last: (x, y) });
                            if b == Btn::Break {
                                if !self.survival {
                                    self.break_block();
                                }
                            } else {
                                self.place_block();
                            }
                            self.act_t = 0.32;
                        }
                        _ => self.touches.push(Touch { id, role: Role::Btn(b), last: (x, y) }),
                    }
                } else if let Some(i) = l.slot_at(x, y) {
                    if i == self.sel {
                        self.open_inv();
                    }
                    self.sel = i;
                } else if x < self.w * 0.45 && y > self.h * 0.15 && !self.has(|r| matches!(r, Role::Joy { .. })) {
                    self.touches.push(Touch { id, role: Role::Joy { c: (x, y), k: (x, y) }, last: (x, y) });
                } else if !self.has(|r| *r == Role::Look) {
                    self.touches.push(Touch { id, role: Role::Look, last: (x, y) });
                }
            }
        }
    }

    pub fn touch_move(&mut self, id: i32, x: f32, y: f32) {
        self.cursor_pos = (x, y);
        let r = self.layout().joy_r;
        let sens = 3.2 / self.h * self.sens;
        let mut look = (0.0, 0.0);
        for t in self.touches.iter_mut().filter(|t| t.id == id) {
            match &mut t.role {
                Role::Joy { c, k } => {
                    let (dx, dy) = (x - c.0, y - c.1);
                    let d = (dx * dx + dy * dy).sqrt();
                    let f = if d > r { r / d } else { 1.0 };
                    *k = (c.0 + dx * f, c.1 + dy * f);
                }
                Role::Look => look = (x - t.last.0, y - t.last.1),
                Role::Btn(_) => {}
            }
            t.last = (x, y);
        }
        if look != (0.0, 0.0) && self.mode == Mode::Play {
            self.player.look(look.0, look.1, sens);
        }
    }

    pub fn touch_up(&mut self, id: i32) {
        self.touches.retain(|t| t.id != id);
    }

    pub fn touch_cancel_all(&mut self) {
        self.touches.clear();
    }

    pub fn pause_action(&mut self, a: PauseAct) {
        match a {
            PauseAct::Resume => self.mode = Mode::Play,
            PauseAct::Mode => {
                self.survival = !self.survival;
                if self.survival {
                    self.player.flying = false;
                    self.vitals.respawn();
                }
                let t = if self.survival { "OMON QOLISH REJIMI" } else { "IJODIY REJIM" };
                self.say(t);
            }
            PauseAct::Quality => self.quality = (self.quality + 1) % 3,
            PauseAct::Day => self.time = sky::PHASE_DAY,
            PauseAct::Sunset => self.time = sky::PHASE_SUNSET,
            PauseAct::Night => self.time = sky::PHASE_NIGHT,
            PauseAct::Dim => {
                self.request = Some(Req::Dim(1 - self.dim));
                self.mode = Mode::Play;
            }
            PauseAct::Slot => {
                self.request = Some(Req::Slot(self.slot % 3 + 1));
                self.mode = Mode::Play;
            }
            PauseAct::Net => self.toggle_net(),
            PauseAct::Deep => self.go_deep(),
            PauseAct::Camera => {
                self.third = !self.third;
                self.say(if self.third { "3-SHAXS KO'RINISHI" } else { "1-SHAXS KO'RINISHI" });
            }
            PauseAct::Season => {
                self.season = match season_name(self.season) {
                    "BAHOR" => 0.55,
                    "YOZ" => 0.80,
                    "KUZ" => 0.97,
                    _ => 0.30,
                };
            }
            PauseAct::SensDown => self.sens = ((self.sens - 0.2) * 10.0).round() / 10.0,
            PauseAct::SensUp => self.sens = ((self.sens + 0.2) * 10.0).round() / 10.0,
        }
        self.sens = self.sens.clamp(0.4, 2.5);
    }

    /// Yer qatlamlariga tushish (har bosishda keyingi qatlam): o'sha chuqurlikda 3 m li bo'shliq ochiladi va o'yinchi shu yerga qo'yiladi.
    pub fn go_deep(&mut self) {
        if self.dim != 0 {
            self.say("FAQAT YERDA");
            return;
        }
        self.deep_stage = (self.deep_stage + 1) % 6;
        self.mode = Mode::Play;
        self.touches.clear();
        self.player.flying = false;
        self.player.vel = [0.0; 3];
        if self.deep_stage == 0 {
            self.player.pos = self.spawn;
            self.say("YUZADA");
            return;
        }
        let ur = d_norm(self.spawn);
        let r = SEA_R as f64 * DEEP_F[self.deep_stage as usize];
        let (f, a, b) = dir_to_face(ur);
        // Katak (u, v) burchak bo'yicha: radius kichraygan sari ular ingichkalashadi, shuning uchun bo'shliq kengligi kataklarda ko'paytiriladi
        let frac = DEEP_F[self.deep_stage as usize];
        let wc = ((14.0 / frac).ceil() as i64).max(14);
        let (u0, v0) = (a as i64 - wc / 2, b as i64 - wc / 2);
        let r0 = (r as i64).div_euclid(16) * 16;
        let mut d = self.world.fill_box(f, (u0, u0 + wc), (v0, v0 + wc), (r0 + 1, r0 + 13), AIR);
        for (du, dv) in [(2i64, 2i64), (wc - 3, 2), (2, wc - 3), (wc - 3, wc - 3), (wc / 2, wc / 2)] {
            d.extend(self.world.set_block(&Cell { f, u: u0 + du, v: v0 + dv, r: r0 + 12 }, LAMP));
        }
        d.sort_unstable();
        d.dedup();
        self.dirty.extend(d);
        let c = Cell { f, u: u0 + wc / 2, v: v0 + wc / 2, r: r0 + 1 };
        self.player.pos = d_mul(dir(f, c.u as f64 + 0.5, c.v as f64 + 0.5), c.r as f64 + 0.02);
        self.say(DEEP_NAMES[self.deep_stage as usize]);
    }

    /// Tarmoq rejimini yoqadi/o'chiradi.
    pub fn toggle_net(&mut self) {
        if self.net.is_some() {
            self.net = None;
            self.world.set_logging(false);
            self.say("TARMOQ O'CHIRILDI");
        } else {
            match Net::lan() {
                Ok(n) => {
                    self.net = Some(n);
                    self.world.set_logging(true);
                    self.say("TARMOQ YOQILDI: BOSHQA QURILMALAR O'ZI ULANADI");
                }
                Err(_) => self.say("TARMOQNI OCHIB BO'LMADI"),
            }
        }
    }

    /// Tarmoq: holatni yuboradi, kelgan o'zgarishlarni qo'llaydi.
    fn net_tick(&mut self, dt: f32) {
        let Some(net) = self.net.as_mut() else { return };
        for (c, b) in self.world.take_outbox() {
            net.send_edit(self.dim, c, b);
        }
        let inc = net.tick(dt, self.dim, self.player.pos, self.player.camera_basis_flat().2);
        for e in inc {
            if e.dim == self.dim {
                let d = self.world.set_block_remote(&e.cell, e.block);
                self.dirty.extend(d);
            }
        }
    }

    /// O'lchamni almashtirgandan keyin: yangi dunyo, o'yinchi shu o'lchamdagi joyga.
    pub fn enter_world(&mut self, world: Arc<World>, dim: u8) {
        self.dim_pos[self.dim as usize] = Some(self.player.pos);
        self.world = world;
        self.dim = dim;
        self.mobs.clear();
        self.parts.clear();
        self.crops.clear();
        self.touches.clear();
        self.target = None;
        self.dirty.clear();
        let on = self.net.is_some();
        self.world.set_logging(on);
        let spawn = find_spawn(&self.world);
        self.spawn = spawn;
        let pos = self.dim_pos[dim as usize].unwrap_or(spawn);
        self.player = Player::new(pos);
        self.player.flying = false;
        self.prev_pos = pos;
        self.step_pos = pos;
        self.airborne = false;
        self.loading = 0.0;
        self.rain = 0.0;
        self.rain_to = 0.0;
        self.say(if dim == 1 { "OY: OG'IRLIK 6 BARAVAR KAM, HAVO YO'Q" } else { "YERGA QAYTDINGIZ" });
    }

    /// Quyosh og'ishi (hozirgi fasl bo'yicha).
    pub fn decl(&self) -> f32 {
        sky::declination(self.season)
    }

    /// Fasl o'zgarishi bo'yicha rang ko'rsatkichlari: (kuz, qish) [0,1]. Tropiklarda va Oyda fasl yo'q.
    pub fn season_tint(&self) -> [f32; 2] {
        if self.dim == 1 {
            return [0.0, 0.0];
        }
        let up = self.player.up();
        let f = if up[1] >= 0.0 { self.season } else { (self.season + 0.5).fract() };
        let k = (((up[1].abs() as f32) - 0.26) / 0.35).clamp(0.0, 1.0);
        [bump(f, 0.78, 0.10) * k, bump(f, 0.97, 0.10) * k]
    }

    pub fn eye_dir(&self) -> D3 {
        self.player.view_dir()
    }

    fn aim(&mut self) {
        self.target = raycast(&self.world, self.player.eye(), self.eye_dir(), REACH);
    }

    /// 1 m li blokning (4x4x4 mayda blok) boshlang'ich katagi.
    pub fn macro_origin(c: &Cell) -> Cell {
        Cell { f: c.f, u: c.u.div_euclid(4) * 4, v: c.v.div_euclid(4) * 4, r: c.r.div_euclid(4) * 4 }
    }

    fn macro_cells(o: &Cell) -> Vec<Cell> {
        let mut out = Vec::with_capacity(64);
        for dr in 0..4 {
            for dv in 0..4 {
                for du in 0..4 {
                    out.push(Cell { f: o.f, u: o.u + du, v: o.v + dv, r: o.r + dr });
                }
            }
        }
        out
    }

    fn macro_center(o: &Cell) -> D3 {
        d_mul(dir(o.f, o.u as f64 + 2.0, o.v as f64 + 2.0), o.r as f64 + 2.0)
    }

    /// Nishondagi blokning belgilanadigan qutisi: (boshlang'ich katak, tomoni). Katta blok — 1 m, mayda — 1 katak.
    pub fn highlight(&self) -> Option<(Cell, f64)> {
        let t = self.target?;
        if big(self.world.block(&t.cell)) {
            Some((Self::macro_origin(&t.cell), 4.0))
        } else {
            Some((t.cell, 1.0))
        }
    }

    /// Butun 1 m li blokni buzadi (ichidagi suv va havo qoladi). Qaytaradi: nechta mayda blok o'zgardi.
    fn clear_macro(&mut self, o: &Cell) -> usize {
        let mut n = 0;
        let mut d: Vec<(u8, i32, i32)> = Vec::new();
        for c in Self::macro_cells(o) {
            if targetable(self.world.block(&c)) {
                d.extend(self.world.set_block(&c, AIR));
                n += 1;
            }
        }
        d.sort_unstable();
        d.dedup();
        self.dirty.extend(d);
        n
    }

    /// Ijodiy rejimda blokni (yoki jonzotni) darhol buzadi.
    pub fn break_block(&mut self) {
        self.aim();
        if let Some(i) = self.mob_hit() {
            self.hit_mob(i);
            return;
        }
        if let Some(h) = self.target {
            let b = self.world.block(&h.cell);
            if big(b) {
                let o = Self::macro_origin(&h.cell);
                entity::burst(&mut self.parts, Self::macro_center(&o), color(b, 1), 10, &mut self.rng);
                self.sfx.push(Sfx::Break);
                self.clear_macro(&o);
                self.aim();
                return;
            }
            entity::burst(&mut self.parts, center(&h.cell), color(b, 1), 8, &mut self.rng);
            self.sfx.push(Sfx::Break);
            let d = self.world.set_block(&h.cell, AIR);
            self.dirty.extend(d);
            self.after_edit(&h.cell, b, AIR);
            self.aim();
        }
    }

    /// Qo'ldagi katak (omon qolishda inventardan, ijodiyda tez paneldan).
    pub fn held_stack(&self) -> Stack {
        if self.survival {
            self.inv.s[self.sel]
        } else {
            Stack::new(self.hotbar[self.sel] as Item, 1)
        }
    }

    pub fn open_inv(&mut self) {
        if self.survival {
            self.open_craft(Station::Hand);
        } else {
            self.mode = Mode::Inv;
        }
    }

    fn open_craft(&mut self, st: Station) {
        self.station = st;
        self.grid = [Stack::EMPTY; 9];
        self.cursor = Stack::EMPTY;
        self.touches.clear();
        self.mode = Mode::Craft;
    }

    /// Katakchadagi va kursordagi buyumlar inventarga qaytadi.
    pub fn close_craft(&mut self) {
        let mut back: Vec<Stack> = self.grid.to_vec();
        back.push(self.cursor);
        for st in back {
            self.give_stack(st);
        }
        self.grid = [Stack::EMPTY; 9];
        self.cursor = Stack::EMPTY;
        self.mode = Mode::Play;
        self.touches.clear();
    }

    fn give_stack(&mut self, st: Stack) {
        if st.is_empty() {
            return;
        }
        if items::is_tool(st.item) {
            if let Some(slot) = self.inv.s.iter_mut().find(|s| s.is_empty()) {
                *slot = st;
            }
        } else {
            self.inv.add(st.item, st.n as u32);
        }
    }

    fn has_fuel(&self) -> bool {
        self.inv.s.iter().any(|s| !s.is_empty() && items::fuel(s.item) > 0)
    }

    /// Hozirgi katakchalar bo'yicha natija.
    pub fn craft_result(&self) -> Stack {
        match self.station {
            Station::Furnace => {
                let i = self.grid[0];
                if i.is_empty() {
                    return Stack::EMPTY;
                }
                match items::smelt(i.item) {
                    Some(out) if self.fuel_left > 0 || self.has_fuel() => Stack::new(out, 1),
                    _ => Stack::EMPTY,
                }
            }
            Station::Enchant => {
                let t = self.grid[0];
                match items::enchant_cost(&t) {
                    Some(cost) if !t.is_empty() && self.inv.count(items::GOLD_INGOT) >= cost => Stack { ench: t.ench + 1, ..t },
                    _ => Stack::EMPTY,
                }
            }
            Station::Chest => Stack::EMPTY,
            st => {
                let g = st.grid();
                let arr: Vec<Item> = (0..g * g).map(|k| if self.grid[k].is_empty() { items::NONE } else { self.grid[k].item }).collect();
                match items::craft(&arr, g, g, &self.recipes) {
                    Some((o, n)) => Stack::new(o, n),
                    None => Stack::EMPTY,
                }
            }
        }
    }

    fn take_result(&mut self) {
        let r = self.craft_result();
        if r.is_empty() {
            return;
        }
        if !self.cursor.is_empty() && (self.cursor.item != r.item || self.cursor.n as u32 + r.n as u32 > self.cursor.max() as u32) {
            return;
        }
        if self.station == Station::Enchant {
            let cost = items::enchant_cost(&self.grid[0]).unwrap_or(0);
            for _ in 0..cost {
                self.inv.take_one(items::GOLD_INGOT);
            }
            self.grid[0] = Stack::EMPTY;
            self.cursor = r;
            self.sfx.push(Sfx::Craft);
            return;
        }
        if self.station == Station::Furnace {
            if self.fuel_left == 0 {
                if let Some(i) = self.inv.s.iter().position(|s| !s.is_empty() && items::fuel(s.item) > 0) {
                    self.fuel_left += items::fuel(self.inv.s[i].item);
                    self.inv.use_one(i);
                }
            }
            self.fuel_left = self.fuel_left.saturating_sub(1);
            self.grid[0].n -= 1;
            if self.grid[0].n == 0 {
                self.grid[0] = Stack::EMPTY;
            }
        } else {
            for k in 0..9 {
                if !self.grid[k].is_empty() {
                    self.grid[k].n -= 1;
                    if self.grid[k].n == 0 {
                        self.grid[k] = Stack::EMPTY;
                    }
                }
            }
        }
        if self.cursor.is_empty() {
            self.cursor = r;
        } else {
            self.cursor.n += r.n;
        }
        self.sfx.push(Sfx::Craft);
    }

    /// Sandiqni ochadi. Hali ochilmagan o'ljali sandiq birinchi marta ochilganda oddiy sandiqqa aylanadi va o'lja bilan to'ladi.
    fn open_chest(&mut self, cell: Cell) {
        let key = chest_key_dim(&cell, self.dim);
        if self.world.block(&cell) == LOOTCHEST {
            let h = crate::noise::hash3(77, cell.u, cell.r, cell.v);
            let mut loot: Vec<Stack> = vec![
                Stack::new(items::COAL, (3 + h % 6) as u8),
                Stack::new(items::IRON_INGOT, (1 + (h >> 4) % 4) as u8),
                Stack::new(items::BREAD, (1 + (h >> 8) % 3) as u8),
                Stack::new(items::SEEDS, (2 + (h >> 10) % 5) as u8),
                Stack::new(items::REDSTONE, (2 + (h >> 12) % 6) as u8),
            ];
            if (h >> 13) % 4 == 0 {
                loot.push(Stack::new(items::GOLD_INGOT, (1 + (h >> 15) % 3) as u8));
            }
            if (h >> 17) % 8 == 0 {
                loot.push(Stack::new(items::DIAMOND, (1 + (h >> 20) % 2) as u8));
            }
            if (h >> 22) % 5 == 0 {
                loot.push(Stack::new(items::tool(0, 0), 1));
            }
            let mut slots = [Stack::EMPTY; 27];
            for (k, st) in loot.into_iter().enumerate() {
                let at = ((h >> (k % 6)) as usize + k * 5) % 27;
                let mut i = at;
                while !slots[i].is_empty() {
                    i = (i + 1) % 27;
                }
                slots[i] = st;
            }
            self.chests.insert(key, slots);
            let d = self.world.set_block(&cell, CHEST);
            self.dirty.extend(d);
        }
        self.chests.entry(key).or_insert([Stack::EMPTY; 27]);
        self.chest_cell = Some(cell);
        self.open_craft(Station::Chest);
    }

    /// Sandiq buzilganda ichidagi buyumlar inventarga tushadi.
    fn spill_chest(&mut self, cell: &Cell) {
        if let Some(arr) = self.chests.remove(&chest_key(cell)) {
            if self.survival {
                for st in arr {
                    self.give_stack(st);
                }
            }
        }
    }

    /// Buzish/qo'yishdan keyingi qo'shimcha ishlar: sandiq, redstone.
    fn after_edit(&mut self, cell: &Cell, old: u8, new: u8) {
        if matches!(old, CHEST | LOOTCHEST) && !matches!(new, CHEST | LOOTCHEST) {
            self.spill_chest(cell);
        }
        if crate::redstone::related(old) || crate::redstone::related(new) {
            let ch = crate::redstone::settle(&self.world, cell);
            let d = crate::redstone::apply(&self.world, &ch);
            self.dirty.extend(d);
        }
    }

    /// Nishondagi jonzot (blokdan yaqin bo'lsa).
    fn mob_hit(&self) -> Option<usize> {
        let o = self.player.eye();
        let d = self.eye_dir();
        let limit = self.target.map_or(REACH, |t| (t.dist as f64).min(REACH));
        let mut best: Option<(usize, f64)> = None;
        for (i, m) in self.mobs.iter().enumerate() {
            if let Some(t) = entity::ray_hit(m, o, d, limit) {
                if best.map_or(true, |b| t < b.1) {
                    best = Some((i, t));
                }
            }
        }
        best.map(|b| b.0)
    }

    fn hit_mob(&mut self, i: usize) {
        let held = self.held_stack();
        let dmg = items::damage(&held);
        if self.survival && items::is_tool(held.item) && self.inv.wear(self.sel) {
            self.say("ASBOB SINDI");
        }
        let ppos = self.player.pos;
        let Some(m) = self.mobs.get_mut(i) else { return };
        m.hp -= dmg;
        m.hurt = 0.4;
        let up = d_norm(m.pos);
        let away = d_sub(m.pos, ppos);
        let flat = d_sub(away, d_mul(up, d_dot(away, up)));
        if d_len(flat) > 1e-6 {
            m.pos = d_add(m.pos, d_mul(d_norm(flat), 2.5));
        }
        let (kind, dead, at) = (m.kind, m.hp <= 0.0, m.center());
        entity::burst(&mut self.parts, at, [0.85, 0.15, 0.15], 8, &mut self.rng);
        self.sfx.push(Sfx::Hit);
        if dead {
            self.mobs.remove(i);
            if self.survival {
                let r = entity::rnd(&mut self.rng);
                let drop: Option<(Item, u32)> = match kind {
                    entity::COW => Some((items::RAW_MEAT, 1 + (r * 2.0) as u32)),
                    entity::DEER | entity::CAMEL => Some((items::RAW_MEAT, 2)),
                    entity::BEAR => Some((items::RAW_MEAT, 3)),
                    entity::SHEEP | entity::CHICKEN => Some((items::RAW_MEAT, 1)),
                    _ if r < 0.5 => Some((items::COAL, 1)),
                    _ if r < 0.7 => Some((items::IRON_INGOT, 1)),
                    _ => None,
                };
                if let Some((it, n)) = drop {
                    self.inv.add(it, n);
                    self.sfx.push(Sfx::Pickup);
                }
                if kind == entity::CHICKEN {
                    self.inv.add(items::SEEDS, 1);
                }
            }
            self.sfx.push(if kind == entity::ZOMBIE { Sfx::Groan } else { Sfx::Moo });
        }
    }

    pub fn place_block(&mut self) {
        let held = self.held_stack();
        if held.is_empty() {
            return;
        }
        if self.survival && items::is_food(held.item) {
            if self.vitals.hunger < crate::vitals::MAX_FOOD {
                self.vitals.eat(items::food_value(held.item));
                self.inv.use_one(self.sel);
                self.sfx.push(Sfx::Eat);
            }
            return;
        }
        if self.survival && items::is_potion(held.item) {
            match held.item {
                items::POTION_HEAL => self.vitals.health = (self.vitals.health + 10.0).min(crate::vitals::MAX_HP),
                items::POTION_SPEED => self.speed_t = 45.0,
                _ => self.jump_t = 45.0,
            }
            self.inv.use_one(self.sel);
            self.sfx.push(Sfx::Eat);
            return;
        }
        self.aim();
        // Hayvonni bug'doy bilan boqish: ikkita tayyor hayvon bola tug'adi
        if held.item == items::WHEAT {
            if let Some(i) = self.mob_hit() {
                let m = &mut self.mobs[i];
                if !entity::hostile(m.kind) && m.love <= 0.0 && m.baby <= 0.0 {
                    m.love = 20.0;
                    let at = m.center();
                    entity::burst(&mut self.parts, at, [1.0, 0.45, 0.65], 8, &mut self.rng);
                    if self.survival {
                        self.inv.use_one(self.sel);
                    }
                    self.sfx.push(Sfx::Eat);
                }
            }
            return;
        }
        let Some(h) = self.target else { return };
        if self.survival || true {
            match self.world.block(&h.cell) {
                CRAFTING if self.survival => return self.open_craft(Station::Table),
                FURNACE if self.survival => return self.open_craft(Station::Furnace),
                ENCHANT if self.survival => return self.open_craft(Station::Enchant),
                CHEST | LOOTCHEST if self.survival => return self.open_chest(h.cell),
                LEVER_OFF | LEVER_ON => {
                    let d = crate::redstone::toggle_lever(&self.world, &h.cell);
                    self.dirty.extend(d);
                    self.sfx.push(Sfx::Place);
                    self.aim();
                    return;
                }
                _ => {}
            }
        }
        if held.item == items::SEEDS {
            let soil = matches!(self.world.block(&h.cell), GRASS | DIRT | DRYGRASS);
            let above = Cell { r: h.cell.r + 1, ..h.cell };
            if soil && h.place == above && self.world.block(&above) == AIR {
                let d = self.world.set_block(&above, CROP0);
                self.dirty.extend(d);
                self.crops.push((above, 0.0));
                self.inv.use_one(self.sel);
                self.sfx.push(Sfx::Place);
                self.aim();
            }
            return;
        }
        if !items::is_block(held.item) && held.item != items::REDSTONE {
            return;
        }
        let b = if held.item == items::REDSTONE { WIRE_OFF } else { held.item as u8 };
        // O'yinchi ichiga blok qo'ymaymiz
        let (right, up, fwd) = self.player.camera_basis_flat();
        let inside = |c: &Cell, p: D3| {
            let rel = d_sub(center(c), p);
            let (x, y, z) = (d_dot(rel, right), d_dot(rel, up), d_dot(rel, fwd));
            x.abs() < crate::player::HALF_W + 0.5 && z.abs() < crate::player::HALF_W + 0.5 && y > -0.5 && y < crate::player::HEIGHT + 0.5
        };
        // Katta blok: 1 m li (4x4x4) katakning hamma bo'sh joyi to'ldiriladi
        if big(b) {
            let o = Self::macro_origin(&h.place);
            let fill: Vec<Cell> = Self::macro_cells(&o).into_iter().filter(|c| !targetable(self.world.block(c))).collect();
            if fill.is_empty() {
                return;
            }
            if solid(b) && !self.player.ghost() && fill.iter().any(|c| inside(c, self.player.pos)) {
                return;
            }
            let mut d: Vec<(u8, i32, i32)> = Vec::new();
            for c in &fill {
                d.extend(self.world.set_block(c, b));
            }
            d.sort_unstable();
            d.dedup();
            self.dirty.extend(d);
            if self.survival {
                self.inv.use_one(self.sel);
            }
            self.sfx.push(Sfx::Place);
            self.aim();
            return;
        }
        if inside(&h.place, self.player.pos) && !self.player.ghost() && solid(b) {
            return;
        }
        let d = self.world.set_block(&h.place, b);
        self.dirty.extend(d);
        self.after_edit(&h.place, AIR, b);
        if self.survival {
            self.inv.use_one(self.sel);
        }
        self.sfx.push(Sfx::Place);
        self.aim();
    }

    pub fn respawn(&mut self) {
        self.player = Player::new(self.spawn);
        self.vitals.respawn();
        self.touches.clear();
        self.airborne = false;
        self.prev_pos = self.spawn;
        self.step_pos = self.spawn;
        self.mobs.retain(|m| !entity::hostile(m.kind));
        self.mode = Mode::Play;
    }

    pub fn update(&mut self, dt: f32, ready: bool) {
        self.toast = match self.toast.take() {
            Some((t, left)) if left - dt > 0.0 => Some((t, left - dt)),
            _ => None,
        };
        self.net_tick(dt);
        if self.mode != Mode::Play || !ready {
            return;
        }
        self.player.gravity = if self.dim == 1 { 1.0 / 6.0 } else { 1.0 };
        let t1 = self.time + dt / DAY_SECS;
        if t1 >= 1.0 {
            self.season = (self.season + 1.0 / 365.25).fract();
        }
        self.time = t1.fract();
        let r = self.layout().joy_r;
        let mut mv = [0.0f32, 0.0];
        for t in &self.touches {
            if let Role::Joy { c, k } = t.role {
                let (dx, dy) = ((k.0 - c.0) / r, (k.1 - c.1) / r);
                let d = (dx * dx + dy * dy).sqrt();
                if d > 0.12 {
                    let f = ((d - 0.12) / 0.88).min(1.0) / d;
                    mv = [dx * f, -dy * f];
                }
            }
        }
        let mut inp = Input {
            mv,
            jump: self.held(Btn::Jump),
            down: self.held(Btn::Down),
        };
        // Yer hali yuklanmagan bo'lsa joyida turamiz (5 soniyadan ortiq kutmaymiz)
        if self.ground_ready || self.player.flying {
            self.wait_t = 0.0;
        } else if self.wait_t < 5.0 {
            self.wait_t += dt;
            inp.mv = [0.0, 0.0];
            inp.jump = false;
            if self.toast.is_none() {
                self.say("YER YUKLANMOQDA");
            }
        }
        let w = self.world.clone();
        if self.survival {
            self.player.flying = false;
        }
        let was_ground = self.player.on_ground;
        self.player.update(&w, &inp, dt);
        if self.survival {
            self.survival_tick(dt, &inp, was_ground);
        }
        self.aim();
        self.survival_break(dt);
        self.footsteps();
        self.life(dt);
        self.act_t -= dt;
        if self.act_t <= 0.0 {
            if self.held(Btn::Break) && !self.survival {
                self.break_block();
                self.act_t = 0.18;
            } else if self.held(Btn::Place) {
                self.place_block();
                self.act_t = 0.25;
            }
        }
    }

    /// Omon qolish: charchash, tushish zarari, nafas, o'lim.
    fn survival_tick(&mut self, dt: f32, inp: &Input, was_ground: bool) {
        let pl = &self.player;
        let meters = (d_len(d_sub(pl.pos, self.prev_pos)) / 4.0) as f32;
        self.prev_pos = pl.pos;
        if pl.on_ground || pl.in_water {
            self.vitals.exhaust(meters * if pl.running { 0.1 } else if pl.in_water { 0.015 } else { 0.01 });
        }
        if inp.jump && was_ground {
            self.vitals.exhaust(0.05);
        }
        // Tushish: yerdan ajralgan eng baland nuqtadan qo'nish joyigacha
        let r = d_len(pl.pos);
        if pl.on_ground || pl.in_water || pl.flying {
            if self.airborne && pl.on_ground && !pl.in_water {
                let dist = ((self.peak_r - r) / 4.0) as f32;
                self.vitals.fall(dist);
            }
            self.airborne = false;
            self.peak_r = r;
        } else if !self.airborne {
            self.airborne = true;
            self.peak_r = r;
        } else if r > self.peak_r {
            self.peak_r = r;
        }
        let eye_water = self.world.block(&cell_at(self.player.eye())) == WATER;
        self.vitals.tick(dt, eye_water);
        if self.vitals.dead {
            self.mode = Mode::Dead;
            self.touches.clear();
        }
    }

    /// Blokni buzish uchun kerak bo'ladigan vaqt (soniya): asbob tezlatadi, mos asbobsiz sekinroq.
    fn break_need(&self, b: u8) -> f32 {
        let held = self.inv.s[self.sel];
        let mut need = hardness(b) / items::speed_st(&held, b);
        if !items::can_harvest(held.item, b) {
            need *= 3.3;
        }
        need
    }

    /// Omon qolish rejimida blokni ushlab turib buzish (qattiqligiga va asbobga qarab vaqt ketadi); jonzotga zarba.
    fn survival_break(&mut self, dt: f32) {
        self.hit_cd = (self.hit_cd - dt).max(0.0);
        if !self.survival || !self.held(Btn::Break) {
            self.break_t = 0.0;
            self.break_cell = None;
            return;
        }
        if let Some(i) = self.mob_hit() {
            if self.hit_cd <= 0.0 {
                self.hit_mob(i);
                self.hit_cd = 0.5;
                self.vitals.exhaust(0.1);
            }
            self.break_t = 0.0;
            self.break_cell = None;
            return;
        }
        let Some(t) = self.target else {
            self.break_t = 0.0;
            self.break_cell = None;
            return;
        };
        let b = self.world.block(&t.cell);
        // 1 m li blokning istalgan katagiga qaralsa ham bir xil jarayon davom etadi
        let key = if big(b) { Self::macro_origin(&t.cell) } else { t.cell };
        if self.break_cell != Some(key) {
            self.break_cell = Some(key);
            self.break_t = 0.0;
        }
        self.break_t += dt;
        if self.break_t >= self.break_need(b) {
            self.finish_break(t.cell, b);
            self.vitals.exhaust(0.025);
            self.break_t = 0.0;
            self.break_cell = None;
        }
    }

    /// Omon qolishda buzilgan blok: tushgan buyum inventarga, asbob eskiradi, zarrachalar va tovush.
    fn finish_break(&mut self, cell: Cell, b: u8) {
        let held = self.inv.s[self.sel];
        let roll = entity::rnd(&mut self.rng);
        if let Some((it, n)) = items::drop(held.item, b, roll) {
            if self.inv.add(it, n as u32) > 0 {
                self.say("INVENTAR TO'LA");
            } else {
                self.sfx.push(Sfx::Pickup);
            }
        }
        if items::is_tool(held.item) && self.inv.wear(self.sel) {
            self.say("ASBOB SINDI");
        }
        if big(b) {
            let o = Self::macro_origin(&cell);
            entity::burst(&mut self.parts, Self::macro_center(&o), color(b, 1), 12, &mut self.rng);
            self.sfx.push(Sfx::Break);
            self.clear_macro(&o);
            self.aim();
            return;
        }
        entity::burst(&mut self.parts, center(&cell), color(b, 1), 10, &mut self.rng);
        self.sfx.push(Sfx::Break);
        self.crops.retain(|(c, _)| *c != cell);
        let d = self.world.set_block(&cell, AIR);
        self.dirty.extend(d);
        self.after_edit(&cell, b, AIR);
        self.aim();
    }

    /// Qadam tovushi: yer turiga qarab (o't, qum, tosh, qor, yog'och); suvda chayqalish.
    fn footsteps(&mut self) {
        let moved = d_len(d_sub(self.player.pos, self.step_pos));
        self.step_pos = self.player.pos;
        if moved >= 20.0 || self.player.flying {
            return;
        }
        if self.player.in_water {
            self.water_d += moved as f32;
            if self.water_d > 12.0 {
                self.water_d = 0.0;
                self.sfx.push(Sfx::Splash);
            }
            return;
        }
        if self.player.on_ground {
            self.step_d += moved as f32;
            let every = if self.player.running { 7.0 } else { 9.0 };
            if self.step_d > every {
                self.step_d = 0.0;
                let up = self.player.up();
                let under = self.world.block(&cell_at(d_sub(self.player.pos, d_mul(up, 0.3))));
                self.sfx.push(step_sfx(under));
            }
        }
    }

    /// Jonzotlar, zarrachalar, ekinlar va ob-havo.
    fn life(&mut self, dt: f32) {
        let ppos = self.player.pos;
        self.spawn_t -= dt;
        if self.spawn_t <= 0.0 {
            self.spawn_t = 2.0;
            self.try_spawn();
        }
        let w = self.world.clone();
        let target = if self.survival { Some(ppos) } else { None };
        let mut seed = self.rng;
        let mut hits = 0;
        for m in self.mobs.iter_mut() {
            if d_len(d_sub(m.pos, ppos)) > 160.0 {
                continue;
            }
            if entity::step(m, &w, dt, target, &mut seed) {
                hits += 1;
            }
        }
        let night = sky::state(self.time, d_f32(self.player.up())).night;
        self.mobs.retain(|m| {
            let far = d_len(d_sub(m.pos, ppos)) > 260.0;
            let burn = entity::hostile(m.kind) && night < 0.25 && entity::rnd(&mut seed) < dt * 0.15;
            !far && !burn
        });
        self.rng = seed;
        for _ in 0..hits {
            self.vitals.damage(3.0);
            self.sfx.push(Sfx::Hurt);
            if self.vitals.dead {
                self.mode = Mode::Dead;
                self.touches.clear();
            }
        }
        entity::step_particles(&mut self.parts, dt);
        self.amb_t += dt;
        if self.amb_t >= 1.0 {
            self.amb_t = 0.0;
            self.update_ambient();
        }
        let used = self.inv.s.iter().filter(|s| !s.is_empty()).count() as f64;
        self.player.load = if self.survival { used / items::SLOTS as f64 } else { 0.0 };
        self.speed_t = (self.speed_t - dt).max(0.0);
        self.jump_t = (self.jump_t - dt).max(0.0);
        self.player.speed_mult = if self.speed_t > 0.0 { 1.4 } else { 1.0 };
        self.player.jump_mult = if self.jump_t > 0.0 { 1.35 } else { 1.0 };
        // Ko'payish: yaqin turgan ikkita tayyor hayvon
        let n = self.mobs.len();
        'pair: for i in 0..n {
            if self.mobs[i].love <= 0.0 {
                continue;
            }
            for j in (i + 1)..n {
                if self.mobs[j].love > 0.0 && self.mobs[j].kind == self.mobs[i].kind && d_len(d_sub(self.mobs[i].pos, self.mobs[j].pos)) < 14.0 {
                    let (a, b) = (self.mobs[i].pos, self.mobs[j].pos);
                    let mid = d_mul(d_add(a, b), 0.5);
                    let kind = self.mobs[i].kind;
                    let fwd = self.mobs[i].fwd;
                    self.mobs[i].love = 0.0;
                    self.mobs[j].love = 0.0;
                    let mut baby = Mob::new(kind, mid, fwd);
                    baby.baby = 90.0;
                    baby.hp = entity::max_hp(kind) * 0.5;
                    self.mobs.push(baby);
                    entity::burst(&mut self.parts, mid, [1.0, 0.4, 0.6], 14, &mut self.rng);
                    self.sfx.push(Sfx::Pickup);
                    break 'pair;
                }
            }
        }
        // Ekinlar o'sadi: har 25 soniyada bir bosqich
        let mut upd: Vec<(Cell, u8)> = Vec::new();
        for (c, age) in self.crops.iter_mut() {
            *age += dt;
            let stage = ((*age / 25.0) as u8).min(3);
            upd.push((*c, CROP0 + stage));
        }
        for (c, b) in upd {
            let cur = self.world.block(&c);
            if is_crop(cur) && cur != b {
                let d = self.world.set_block(&c, b);
                self.dirty.extend(d);
            }
        }
        // Ob-havo
        self.weather_t -= dt;
        if self.weather_t <= 0.0 {
            self.weather_t = 90.0 + entity::rnd(&mut self.rng) * 200.0;
            self.rain_to = if self.dim == 0 && entity::rnd(&mut self.rng) < 0.3 { 1.0 } else { 0.0 };
        }
        self.rain += (self.rain_to - self.rain) * (dt * 0.15).min(1.0);
    }

    /// Muhit tovushlarini hisoblaydi: shamol (balandlik, yomg'ir), suv (yaqin ko'l/daryo), qushlar (kunduz, o'rmon), chirildoq (tun).
    fn update_ambient(&mut self) {
        if self.dim == 1 {
            self.ambient = [0.0; 4];
            return;
        }
        let ppos = self.player.pos;
        let up = self.player.up();
        let night = sky::state_at(self.time, d_f32(up), self.decl()).night;
        let wind = (0.12 + (self.player.agl / 500.0).clamp(0.0, 0.6) + self.rain as f64 * 0.3).min(1.0) as f32;
        let (right, _, fwd) = self.player.camera_basis_flat();
        let mut water = 0.0;
        for k in 0..6 {
            let a = k as f64 * std::f64::consts::TAU / 6.0;
            let p = d_add(ppos, d_mul(d_add(d_mul(right, a.cos()), d_mul(fwd, a.sin())), 30.0));
            let t = self.world.gen.terrain(d_norm(p));
            if t.wl > t.h {
                water = 0.8;
                break;
            }
        }
        let t0 = self.world.gen.terrain(d_norm(ppos));
        let green = (t0.kind == GRASS || t0.kind == DRYGRASS) && self.player.agl < 150.0;
        let forest = if t0.bio == crate::earth::FOREST { 1.0 } else { 0.6 };
        let birds = if night < 0.3 && self.rain < 0.2 && green { forest } else { 0.0 };
        let crickets = if night > 0.6 && self.rain < 0.3 && green { 0.8 } else { 0.0 };
        self.ambient = [wind, water, birds, crickets];
    }

    fn try_spawn(&mut self) {
        if self.dim == 1 {
            return;
        }
        let ppos = self.player.pos;
        let night = sky::state(self.time, d_f32(self.player.up())).night;
        let (passive, hostile) = (self.mobs.iter().filter(|m| !entity::hostile(m.kind)).count(), self.mobs.iter().filter(|m| entity::hostile(m.kind)).count());
        let want_hostile = self.survival && night > 0.6 && hostile < 4 && entity::rnd(&mut self.rng) < 0.6;
        if !want_hostile && passive >= 7 {
            return;
        }
        let mut kind = if want_hostile { entity::ZOMBIE } else { entity::COW };
        let a = entity::rnd(&mut self.rng) * std::f32::consts::TAU;
        let dist = if want_hostile { 40.0 + entity::rnd(&mut self.rng) as f64 * 40.0 } else { 45.0 + entity::rnd(&mut self.rng) as f64 * 65.0 };
        let (right, _, fwd) = self.player.camera_basis_flat();
        let dirv = d_add(d_mul(right, a.cos() as f64), d_mul(fwd, a.sin() as f64));
        let p = d_mul(d_norm(d_add(ppos, d_mul(dirv, dist))), d_len(ppos));
        let Some(g) = entity::ground(&self.world, p, true) else { return };
        if !want_hostile {
            let below = cell_at(d_sub(g, d_mul(d_norm(g), 0.5)));
            let bio = self.world.gen.terrain(d_norm(g)).bio;
            let r = entity::rnd(&mut self.rng);
            match pick_animal(self.world.block(&below), bio, r) {
                Some(k) => kind = k,
                None => return,
            }
        }
        self.mobs.push(Mob::new(kind, g, dirv));
    }

    /// Jonzotlar va zarrachalar mesh'i (o'yinchi atrofida).
    pub fn dynamic(&self) -> Option<(D3, Vec<Vertex>)> {
        let peers: Vec<(u32, crate::net::Peer)> = self.net.as_ref().map(|n| n.peers.iter().filter(|(_, p)| p.dim == self.dim).map(|(i, p)| (*i, *p)).collect()).unwrap_or_default();
        if self.mobs.is_empty() && self.parts.is_empty() && peers.is_empty() && !self.third {
            return None;
        }
        let anchor = self.player.pos;
        let mut v = Vec::new();
        if self.third {
            self.own_vertices(anchor, &mut v);
        }
        for m in &self.mobs {
            if d_len(d_sub(m.pos, anchor)) < 300.0 {
                entity::mob_vertices(m, anchor, &mut v);
            }
        }
        for (id, p) in &peers {
            if d_len(d_sub(p.pos, anchor)) < 400.0 {
                let h = |k: u32| ((id.wrapping_mul(2654435761).rotate_left(k) >> 8) & 0xFF) as f32 / 255.0;
                entity::peer_vertices(p.pos, p.fwd, [0.25 + 0.7 * h(3), 0.25 + 0.7 * h(11), 0.25 + 0.7 * h(19)], anchor, &mut v);
            }
        }
        entity::particle_vertices(&self.parts, anchor, &mut v);
        v.truncate(65532);
        let n = v.len() / 4 * 4;
        v.truncate(n);
        if v.is_empty() {
            None
        } else {
            Some((anchor, v))
        }
    }

    /// O'z qahramonim (uchinchi shaxs ko'rinishida): rasmdan yasalgan figura yoki oddiy odam modeli.
    fn own_vertices(&self, anchor: D3, v: &mut Vec<Vertex>) {
        let (_, _, fwd) = self.player.camera_basis_flat();
        match &self.avatar {
            Some(a) => a.vertices(self.player.pos, fwd, anchor, v),
            None => entity::peer_vertices(self.player.pos, fwd, [0.25, 0.45, 0.85], anchor, v),
        }
    }

    /// Uchinchi shaxs kamerasining joyi: ko'zdan orqaga va biroz tepaga; relyef yoki blok bo'lsa o'sha joydan oldin to'xtaydi.
    pub fn third_cam(&self, eye: D3, fwd: D3, up: D3) -> D3 {
        const DIST: f64 = 16.0;
        let want = d_add(d_mul(fwd, -DIST), d_mul(up, 3.0));
        let len = d_len(want);
        let dirn = d_mul(want, 1.0 / len);
        let mut t = 0.0;
        while t + 0.5 <= len {
            let p = d_add(eye, d_mul(dirn, t + 0.5));
            if solid(self.world.block(&cell_at(p))) {
                break;
            }
            t += 0.5;
        }
        d_add(eye, d_mul(dirn, (t - 0.5).max(0.0)))
    }

    /// Rasm (PNG) baytlaridan qahramon yasaydi. `true` — muvaffaqiyatli.
    pub fn set_avatar_png(&mut self, bytes: &[u8]) -> bool {
        match crate::avatar::Avatar::from_png(bytes, crate::player::HEIGHT as f32) {
            Some(a) => {
                self.avatar = Some(std::sync::Arc::new(a));
                true
            }
            None => false,
        }
    }

    fn ui_slots(&self) -> [Stack; 9] {
        let mut o = [Stack::EMPTY; 9];
        for (i, st) in o.iter_mut().enumerate() {
            *st = if self.survival { self.inv.s[i] } else { Stack::new(self.hotbar[i] as Item, 1) };
        }
        o
    }

    pub fn ui_state(&self) -> UiState {
        let l = self.layout();
        let _ = &l;
        let joy = self.touches.iter().find_map(|t| match t.role {
            Role::Joy { c, k } => Some((c, k)),
            _ => None,
        });
        let down: Vec<Btn> = self
            .touches
            .iter()
            .filter_map(|t| match t.role {
                Role::Btn(b) => Some(b),
                _ => None,
            })
            .collect();
        let up = self.player.up();
        let (lat, lon0) = crate::earth::lat_lon(up);
        let lon = if lon0 > 180.0 { lon0 - 360.0 } else { lon0 };
        let alt_m = self.player.altitude() / 4.0;
        let underwater = self.world.block(&cell_at(self.player.eye())) == WATER;
        UiState {
            mode: self.mode,
            slots: self.ui_slots(),
            held: self.held_stack().item,
            craft: if self.mode == Mode::Craft {
                Some(CraftView {
                    station: self.station,
                    inv: self.inv.s,
                    grid: self.grid,
                    chest: self.chest_cell.and_then(|c| self.chests.get(&chest_key_dim(&c, self.dim)).copied()).unwrap_or([Stack::EMPTY; 27]),
                    result: self.craft_result(),
                    cursor: self.cursor,
                    fuel: self.fuel_left,
                    cost: if self.station == Station::Enchant { items::enchant_cost(&self.grid[0]).unwrap_or(0) } else { 0 },
                })
            } else {
                None
            },
            cursor_pos: self.cursor_pos,
            dim: self.dim,
            slot: self.slot,
            deep: self.deep_stage,
            third: self.third,
            season: season_name(self.season),
            stamina: self.player.stamina as f32,
            winded: self.player.winded,
            net: self.net.as_ref().map(|n| n.visible(self.dim)),
            rain: self.rain,
            status: {
                let mut v = Vec::new();
                if self.speed_t > 0.0 {
                    v.push(format!("TEZLIK {:.0}", self.speed_t));
                }
                if self.jump_t > 0.0 {
                    v.push(format!("SAKRASH {:.0}", self.jump_t));
                }
                v.join("  ")
            },
            sel: self.sel,
            flying: self.player.flying,
            fly_level: self.player.fly_level,
            joy,
            down,
            info: if alt_m.abs() < 10_000.0 {
                format!("LAT {:.2}  LON {:.2}  ALT {:.0} M  |  {:.0} FPS", lat, lon, alt_m, self.fps)
            } else {
                format!("LAT {:.2}  LON {:.2}  ALT {:.0} KM  |  {:.0} FPS", lat, lon, alt_m / 1000.0, self.fps)
            },
            fps: self.fps,
            quality: self.quality,
            sens: self.sens,
            loading: self.loading,
            toast: self.toast.as_ref().map(|t| t.0.clone()),
            underwater,
            survival: self.survival,
            health: self.vitals.health,
            hunger: self.vitals.hunger,
            air: self.vitals.air,
            flash: self.vitals.flash,
            break_frac: match self.break_cell {
                Some(c) if self.survival => (self.break_t / self.break_need(self.world.block(&c))).clamp(0.0, 1.0),
                _ => 0.0,
            },
        }
    }

    pub fn saved(&self) -> Saved {
        Saved {
            pos: self.player.pos,
            heading: self.player.heading,
            pitch: self.player.pitch,
            flying: self.player.flying,
            hotbar: self.hotbar,
            sel: self.sel,
            time: self.time,
            quality: self.quality,
            sens: self.sens,
            survival: self.survival,
            health: self.vitals.health,
            hunger: self.vitals.hunger,
            inv: self.inv.clone(),
            chests: self.chests.iter().map(|(k, v)| (*k, *v)).collect(),
            dim: self.dim,
        }
    }
}

fn put_stack(o: &mut Vec<u8>, st: &Stack) {
    o.extend_from_slice(&st.item.to_le_bytes());
    o.push(st.n);
    o.extend_from_slice(&st.used.to_le_bytes());
    o.push(st.ench);
}

fn get_stack(d: &[u8], o: &mut usize, ver: u8) -> Option<Stack> {
    let len = if ver >= 6 { 6 } else { 5 };
    let b = d.get(*o..*o + len)?;
    *o += len;
    let item = u16::from_le_bytes([b[0], b[1]]);
    let (n, used) = (b[2], u16::from_le_bytes([b[3], b[4]]));
    let ench = if ver >= 6 { b[5].min(3) } else { 0 };
    if item != 0 && n > 0 && (item as usize) < 256 && n <= items::MAX_STACK {
        Some(Stack { item, n, used, ench })
    } else {
        Some(Stack::EMPTY)
    }
}

/// Saqlash fayli: sarlavha + o'yinchi holati + inventar + sandiqlar + tahrirlar.
pub fn encode_save(s: &Saved, edits: &[u8]) -> Vec<u8> {
    let mut o = b"GCS6".to_vec();
    for v in s.pos.iter().chain(s.heading.iter()) {
        o.extend_from_slice(&v.to_le_bytes());
    }
    o.extend_from_slice(&s.pitch.to_le_bytes());
    o.push(s.flying as u8);
    o.extend_from_slice(&s.hotbar);
    o.push(s.sel as u8);
    o.extend_from_slice(&s.time.to_le_bytes());
    o.push(s.quality as u8);
    o.extend_from_slice(&s.sens.to_le_bytes());
    o.push(s.survival as u8);
    o.extend_from_slice(&s.health.to_le_bytes());
    o.extend_from_slice(&s.hunger.to_le_bytes());
    o.push(s.dim);
    for st in &s.inv.s {
        put_stack(&mut o, st);
    }
    o.extend_from_slice(&(s.chests.len() as u32).to_le_bytes());
    for ((f, u, v, r), arr) in &s.chests {
        o.push(*f);
        for x in [u, v, r] {
            o.extend_from_slice(&x.to_le_bytes());
        }
        for st in arr {
            put_stack(&mut o, st);
        }
    }
    o.extend_from_slice(&(edits.len() as u32).to_le_bytes());
    o.extend_from_slice(edits);
    o
}

pub fn decode_save(d: &[u8]) -> Option<(Saved, &[u8])> {
    if d.len() < 4 + 48 + 4 + 1 + 9 + 1 + 4 + 1 + 4 + 1 + 8 + 4 {
        return None;
    }
    let ver = match &d[0..4] {
        b"GCS6" => 6,
        b"GCS5" => 5,
        b"GCS4" => 4,
        _ => return None,
    };
    let f64_at = |o: usize| f64::from_le_bytes(d[o..o + 8].try_into().unwrap());
    let f32_at = |o: usize| f32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    let mut o = 4;
    let pos = [f64_at(o), f64_at(o + 8), f64_at(o + 16)];
    let heading = [f64_at(o + 24), f64_at(o + 32), f64_at(o + 40)];
    o += 48;
    let pitch = f32_at(o);
    o += 4;
    let flying = d[o] != 0;
    o += 1;
    let mut hotbar = [0u8; 9];
    hotbar.copy_from_slice(&d[o..o + 9]);
    o += 9;
    let sel = d[o] as usize;
    o += 1;
    let time = f32_at(o);
    o += 4;
    let quality = d[o] as usize;
    o += 1;
    let sens = f32_at(o);
    o += 4;
    let survival = d[o] != 0;
    o += 1;
    let (health, hunger) = (f32_at(o), f32_at(o + 4));
    o += 8;
    let mut dim = 0u8;
    if ver >= 6 {
        dim = (*d.get(o)?).min(1);
        o += 1;
    }
    let mut inv = Inventory::default();
    let mut chests = Vec::new();
    if ver >= 5 {
        for st in inv.s.iter_mut() {
            *st = get_stack(d, &mut o, ver)?;
        }
    }
    if ver >= 6 {
        let n = u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize;
        o += 4;
        if n > 100_000 {
            return None;
        }
        for _ in 0..n {
            let f = *d.get(o)?;
            let rd = |k: usize| -> Option<i64> { Some(i64::from_le_bytes(d.get(o + 1 + k * 8..o + 9 + k * 8)?.try_into().ok()?)) };
            let key = (f, rd(0)?, rd(1)?, rd(2)?);
            o += 25;
            let mut arr = [Stack::EMPTY; 27];
            for st in arr.iter_mut() {
                *st = get_stack(d, &mut o, ver)?;
            }
            chests.push((key, arr));
        }
    }
    if d.len() < o + 4 {
        return None;
    }
    let n = u32::from_le_bytes(d[o..o + 4].try_into().unwrap()) as usize;
    o += 4;
    let edits = d.get(o..o + n)?;
    if pos.iter().chain(heading.iter()).any(|v| !v.is_finite()) || !pitch.is_finite() || !time.is_finite() || !sens.is_finite() || !health.is_finite() || !hunger.is_finite() {
        return None;
    }
    if d_len(pos) < 1000.0 || hotbar.iter().any(|&b| b >= COUNT) {
        return None;
    }
    Some((Saved { pos, heading, pitch, flying, hotbar, sel, time, quality, sens, survival, health, hunger, inv, chests, dim }, edits))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIGH: i64 = SEA_R + 9000;

    /// Havodagi qalin tosh maydoncha ustida o'yin: tabiiy relyefga bog'liq emas.
    fn game_on_floor() -> Game {
        let w = Arc::new(World::new(1));
        let (f, u0, v0) = (2u8, 30_000_000i64, 30_000_000i64);
        for du in -60..60 {
            for dv in -60..60 {
                for dr in 1..=10 {
                    w.set_block(&Cell { f, u: u0 + du, v: v0 + dv, r: HIGH - dr }, STONE);
                }
            }
        }
        let mut g = Game::new(w, None);
        g.resize(2400.0, 1080.0);
        g.player = Player::new(d_mul(dir(f, u0 as f64 + 0.5, v0 as f64 + 0.5), HIGH as f64));
        g.player.pitch = -0.9; // pastga, polga qarab
        g.dirty.clear();
        g
    }

    #[test]
    fn qo_yish_va_buzish_tugmalari() {
        let mut g = game_on_floor();
        g.update(0.016, true);
        let t = g.target.expect("pol ko'rinmayapti");
        let l = Layout::new(2400.0, 1080.0);
        g.hotbar[0] = CRYSTAL;
        g.sel = 0;
        g.touch_down(1, l.place.cx, l.place.cy);
        assert_eq!(g.world.block(&t.place), CRYSTAL);
        assert!(!g.dirty.is_empty());
        g.touch_up(1);
        g.update(0.016, true);
        g.touch_down(2, l.brk.cx, l.brk.cy);
        assert_eq!(g.world.block(&t.place), AIR);
        g.touch_up(2);
    }

    #[test]
    fn uchinchi_shaxs_kamera_va_model() {
        let mut g = game_on_floor();
        g.update(0.016, true);
        assert!(g.set_avatar_png(include_bytes!("../assets/avatar.png")), "standart rasm o'qilmadi");
        let (_, _, f) = g.player.camera_basis();
        let up = g.player.up();
        let eye = g.player.eye();
        // 1-shaxs: o'z modeli chizilmaydi
        assert!(g.dynamic().is_none());
        g.pause_action(PauseAct::Camera);
        assert!(g.third);
        let (anchor, v) = g.dynamic().expect("3-shaxs: model chizilishi kerak");
        assert_eq!(anchor, g.player.pos);
        assert!(v.len() >= 400 && v.len() % 4 == 0, "model cho'qqilari {}", v.len());
        // kamera ko'zdan orqada, lekin blok ichida emas
        let cam = g.third_cam(eye, f, up);
        assert!(d_len(d_sub(cam, eye)) > 3.0, "kamera orqaga ketmadi");
        assert!(!solid(g.world.block(&cell_at(cam))), "kamera blok ichida");
        // orqasida devor bo'lsa kamera yaqinlashadi
        let wall = d_add(eye, d_mul(f, -6.0));
        for dy in -4..8 {
            for k in -4..=4 {
                let right = d_norm(d_cross(up, f));
                let p = d_add(d_add(wall, d_mul(up, dy as f64)), d_mul(right, k as f64));
                g.world.set_block(&cell_at(p), STONE);
            }
        }
        let cam2 = g.third_cam(eye, f, up);
        assert!(d_len(d_sub(cam2, eye)) < 6.5, "devor orqasiga o'tib ketdi: {}", d_len(d_sub(cam2, eye)));
        g.pause_action(PauseAct::Camera);
        assert!(!g.third);
    }

    #[test]
    fn yer_qatlamlariga_tushish_va_qaytish() {
        let mut g = game_on_floor();
        let r = SEA_R as f64;
        for (stage, (name, want)) in [("QOBIQ", None), ("YUQORI MANTIYA", Some(MANTLE)), ("PASTKI MANTIYA", Some(HOTMANTLE)), ("TASHQI YADRO", Some(OUTERCORE)), ("ICHKI YADRO", Some(INNERCORE))].into_iter().enumerate() {
            g.pause_action(PauseAct::Deep);
            assert_eq!(g.deep_stage as usize, stage + 1, "{name}");
            let rr = d_len(g.player.pos);
            assert!((rr / r - DEEP_F[stage + 1]).abs() < 0.001, "{name}: radius ulushi {}", rr / r);
            // bo'shliqda turibdi, ichida emas
            assert!(!g.player.collides(&g.world, g.player.pos), "{name}: devor ichida");
            // atrofdagi devor kutilgan qatlamdan
            if let Some(b) = want {
                let c = cell_at(d_add(g.player.pos, d_mul(d_norm(g.player.pos), -1.5)));
                assert_eq!(g.world.block(&c), b, "{name}: pol");
            }
            // bu joyning ustuni chiziladi (bo'sh emas) va tez quriladi
            let (f, cu, cv) = { let c = cell_at(g.player.pos); (c.f, (c.u / 16) as i32, (c.v / 16) as i32) };
            let t0 = std::time::Instant::now();
            let m = crate::mesh::mesh_column(&g.world, f, cu, cv);
            assert!(m.quads() > 100, "{name}: bo'shliq ko'rinmaydi ({})", m.quads());
            assert!(t0.elapsed().as_secs() < 20, "{name}: mesh sekin");
        }
        // keyingi bosish — yuzaga qaytadi
        g.pause_action(PauseAct::Deep);
        assert_eq!(g.deep_stage, 0);
        assert!((d_len(g.player.pos) - d_len(g.spawn)).abs() < 1.0);
    }

    #[test]
    fn bir_metrli_blok_qoyiladi_va_butunlay_buziladi() {
        let mut g = game_on_floor();
        g.update(0.016, true);
        let t = g.target.expect("pol ko'rinmayapti");
        g.hotbar[0] = STONE;
        g.sel = 0;
        g.place_block();
        let o = Game::macro_origin(&t.place);
        let filled = Game::macro_cells(&o).iter().filter(|c| g.world.block(c) == STONE).count();
        let air = Game::macro_cells(&o).iter().filter(|c| g.world.block(c) == AIR).count();
        assert!(filled > 0 && filled + air == 64 - (64 - filled - air), "to'ldirilgan {filled}, havo {air}");
        // butun 1 m li katak to'lgan (zamin tomonida tosh bo'lishi mumkin)
        assert!(Game::macro_cells(&o).iter().all(|c| g.world.block(c) != AIR), "1 m katak to'liq to'lmadi");
        g.update(0.016, true);
        let t2 = g.target.expect("nishon");
        assert!(big(g.world.block(&t2.cell)));
        let o2 = Game::macro_origin(&t2.cell);
        g.break_block();
        assert!(Game::macro_cells(&o2).iter().all(|c| !targetable(g.world.block(c))), "1 m katak to'liq buzilmadi");
        let (c, n) = g.highlight().map_or((o2, 4.0), |x| x);
        assert!(n == 4.0 || n == 1.0);
        let _ = c;
    }

    #[test]
    fn ushlab_turib_takroriy_buzish() {
        let mut g = game_on_floor();
        g.player.pitch = -1.2;
        let l = Layout::new(2400.0, 1080.0);
        g.update(0.016, true);
        g.touch_down(1, l.brk.cx, l.brk.cy);
        let mut n = 0;
        for _ in 0..120 {
            g.update(0.016, true);
            n = g.dirty.len();
        }
        assert!(n >= 6, "takroriy buzish ishlamadi: {n}");
    }

    #[test]
    fn joystik_harakatlantiradi() {
        let mut g = game_on_floor();
        g.player.pitch = 0.0;
        g.update(0.016, true);
        let p0 = g.player.pos;
        g.touch_down(5, 300.0, 800.0);
        g.touch_move(5, 300.0, 800.0 - 150.0);
        for _ in 0..60 {
            g.update(0.016, true);
        }
        assert!(d_len(d_sub(g.player.pos, p0)) > 8.0, "oldinga yurmadi");
        g.touch_up(5);
        assert!(g.touches.is_empty());
    }

    #[test]
    fn qarash_surish_yonalishni_ozgartiradi() {
        let mut g = game_on_floor();
        let h0 = g.player.heading;
        g.touch_down(7, 1700.0, 400.0);
        g.touch_move(7, 1500.0, 400.0);
        let h1 = g.player.heading;
        assert!(d_dot(h0, h1) < 0.99, "yo'nalish o'zgarmadi");
        // chapga surilsa chapga buriladi: (tepa x eski yo'nalish) bo'yicha musbat
        let left = d_cross(g.player.up(), h0);
        assert!(d_dot(h1, left) > 0.0);
        g.touch_up(7);
    }

    #[test]
    fn ikki_barmoq_bir_vaqtda() {
        let mut g = game_on_floor();
        g.touch_down(1, 300.0, 800.0);
        g.touch_down(2, 1700.0, 400.0);
        assert_eq!(g.touches.len(), 2);
        assert!(matches!(g.touches[0].role, Role::Joy { .. }));
        assert_eq!(g.touches[1].role, Role::Look);
        g.touch_down(3, 200.0, 700.0);
        assert_eq!(g.touches.len(), 2);
    }

    #[test]
    fn pauza_va_blok_tanlash() {
        let mut g = game_on_floor();
        let l = Layout::new(2400.0, 1080.0);
        g.touch_down(1, l.pause.cx, l.pause.cy);
        assert_eq!(g.mode, Mode::Pause);
        g.touch_up(1);
        let q0 = g.quality;
        let (x, y, w, h) = l.pause_btn(PauseAct::Quality);
        g.touch_down(1, x + w / 2.0, y + h / 2.0);
        assert_eq!(g.quality, (q0 + 1) % 3);
        let (x, y, w, h) = l.pause_btn(PauseAct::Night);
        g.touch_down(1, x + w / 2.0, y + h / 2.0);
        assert_eq!(g.time, sky::PHASE_NIGHT);
        let (x, y, w, h) = l.pause_btn(PauseAct::Resume);
        g.touch_down(1, x + w / 2.0, y + h / 2.0);
        assert_eq!(g.mode, Mode::Play);
        g.touch_down(1, l.inv.cx, l.inv.cy);
        assert_eq!(g.mode, Mode::Inv);
        let (x, y, w, h) = l.inv_card(3);
        g.touch_down(1, x + w / 2.0, y + h / 2.0);
        assert_eq!(g.mode, Mode::Play);
        assert_eq!(g.hotbar[g.sel], PLACEABLE[3]);
    }

    #[test]
    fn hotbar_tanlash_va_uchish_tugmasi() {
        let mut g = game_on_floor();
        let l = Layout::new(2400.0, 1080.0);
        let (x, y, w, _) = l.slot_rect(4);
        g.touch_down(1, x + w / 2.0, y + w / 2.0);
        assert_eq!(g.sel, 4);
        g.touch_down(1, l.fly.cx, l.fly.cy);
        assert!(g.player.flying);
        g.touch_down(1, l.speed.cx, l.speed.cy);
        assert_eq!(g.player.fly_level, 1);
        for _ in 0..7 {
            g.touch_down(1, l.speed.cx, l.speed.cy);
        }
        assert_eq!(g.player.fly_level, 0, "tezlik darajalari aylanishi kerak");
        g.touch_down(1, l.fly.cx, l.fly.cy);
        assert!(!g.player.flying);
    }

    #[test]
    fn o_yinchi_ichiga_blok_qoyilmaydi() {
        let mut g = game_on_floor();
        g.player.pitch = -1.5; // to'g'ri pastga: o'z oyog'i ostiga
        g.update(0.016, true);
        g.hotbar[0] = STONE;
        g.sel = 0;
        let h = g.target.expect("pol");
        g.place_block();
        assert_eq!(g.world.block(&h.place), AIR, "o'yinchi ichiga blok qo'yildi");
    }

    #[test]
    fn saqlash_aylanadi() {
        let g = game_on_floor();
        let mut s = g.saved();
        s.pos = d_mul(dir(1, 1.0e7, 2.0e7), SEA_R as f64 + 12.5);
        s.hotbar = [3, 4, 5, 6, 7, 8, 10, 11, 12];
        let bytes = encode_save(&s, b"abc");
        let (s2, e) = decode_save(&bytes).unwrap();
        assert_eq!(s2.pos, s.pos);
        assert_eq!(s2.heading, s.heading);
        assert_eq!(s2.survival, s.survival);
        assert_eq!(s2.hotbar, s.hotbar);
        assert_eq!(e, b"abc");
        assert!(decode_save(&bytes[..10]).is_none());
        assert!(decode_save(&[0u8; 120]).is_none());
    }

    #[test]
    fn boshlanish_joyi_yer_ustida() {
        let w = Arc::new(World::new(42));
        let g = Game::new(w.clone(), None);
        assert!(!g.player.collides(&w, g.player.pos), "devor ichida tug'ildi");
        let alt = g.player.altitude();
        assert!(alt > 500.0 && alt < 12000.0, "Toshkent balandligi {alt} blok");
    }

    #[test]
    fn omon_qolishda_uchish_yoq_va_tushish_zarar_beradi() {
        let mut g = game_on_floor();
        let l = Layout::new(2400.0, 1080.0);
        g.mode = Mode::Pause;
        let (x, y, w, h) = l.pause_btn(PauseAct::Mode);
        g.touch_down(1, x + w / 2.0, y + h / 2.0);
        assert!(g.survival);
        g.mode = Mode::Play;
        // uchish tugmasi ishlamaydi
        g.touch_down(1, l.fly.cx, l.fly.cy);
        assert!(!g.player.flying);
        // 10 m (40 blok) balanddan tushish: 7 birlik zarar
        let up = g.player.up();
        g.player.pos = d_add(g.player.pos, d_mul(up, 40.0));
        for _ in 0..200 {
            g.update(0.016, true);
        }
        assert!(g.player.on_ground);
        let lost = crate::vitals::MAX_HP - g.vitals.health;
        assert!(lost >= 5.0 && lost <= 8.0, "tushish zarari {lost}");
    }

    #[test]
    fn ijodiy_rejimda_zarar_yoq() {
        let mut g = game_on_floor();
        let up = g.player.up();
        g.player.pos = d_add(g.player.pos, d_mul(up, 60.0));
        for _ in 0..200 {
            g.update(0.016, true);
        }
        assert_eq!(g.vitals.health, crate::vitals::MAX_HP);
    }

    #[test]
    fn omon_qolishda_buzish_vaqt_oladi() {
        let mut g = game_on_floor();
        g.survival = true;
        g.update(0.016, true);
        let t = g.target.expect("pol");
        let l = Layout::new(2400.0, 1080.0);
        g.touch_down(2, l.brk.cx, l.brk.cy);
        assert_ne!(g.world.block(&t.cell), AIR, "darhol buzilmasligi kerak");
        for _ in 0..300 {
            g.update(0.016, true);
        }
        assert_ne!(g.world.block(&t.cell), AIR, "qo'l bilan 4.8 s da tosh buzilmasligi kerak");
        assert_eq!(g.inv.count(COBBLE as Item), 0, "qo'l bilan tosh buzilsa buyum tushmaydi");
        for _ in 0..600 {
            g.update(0.016, true);
        }
        assert_eq!(g.world.block(&t.cell), AIR, "10 s da buzilishi kerak");
    }

    #[test]
    fn asbob_buzishni_tezlatadi_va_buyum_beradi() {
        let mut g = game_on_floor();
        g.survival = true;
        g.inv.s[0] = Stack::new(items::tool(0, 1), 1); // tosh kurak
        g.sel = 0;
        g.update(0.016, true);
        let t = g.target.expect("pol");
        let l = Layout::new(2400.0, 1080.0);
        g.touch_down(2, l.brk.cx, l.brk.cy);
        for _ in 0..120 {
            g.update(0.016, true);
        }
        assert_eq!(g.world.block(&t.cell), AIR, "tosh kurak bilan 1.9 s da buzilishi kerak");
        let n = g.inv.count(COBBLE as Item);
        assert!(n >= 1);
        assert_eq!(g.inv.s[0].used as u32, n, "asbob har blokda eskirishi kerak");
        assert!(g.sfx.contains(&Sfx::Break));
    }

    #[test]
    fn yasash_ustaxona_va_pech() {
        let mut g = game_on_floor();
        g.survival = true;
        g.inv.add(LOG as Item, 3);
        g.open_inv();
        assert_eq!(g.mode, Mode::Craft);
        // tanani katakka qo'yamiz
        let l = Layout::new(2400.0, 1080.0);
        let (x, y) = l.craft_inv_slot(0);
        g.touch_down(1, x + 10.0, y + 10.0);
        assert_eq!(g.cursor.item, LOG as Item);
        let (gx, gy) = l.craft_grid_slot(Station::Hand, 0);
        g.touch_down(1, gx + 10.0, gy + 10.0);
        assert!(g.cursor.is_empty());
        assert_eq!(g.craft_result(), Stack::new(PLANK as Item, 4));
        let (rx, ry) = l.craft_result_slot();
        g.touch_down(1, rx + 10.0, ry + 10.0);
        assert_eq!(g.cursor, Stack::new(PLANK as Item, 4));
        assert_eq!(g.grid[0].n, 2, "bitta tana sarflanishi kerak");
        // 4 taxtani 2x2 ga: ustaxona
        g.touch_down(1, x + 10.0, y + 10.0); // kursordagini bo'sh katakka (inventar 0 da hozir 0 ta tana yo'q -> almashadi)
        g.close_craft();
        assert_eq!(g.mode, Mode::Play);
        assert!(g.inv.count(PLANK as Item) >= 4);
        assert_eq!(g.inv.count(LOG as Item) + g.inv.count(PLANK as Item) / 4, 3);
        // ustaxona retsepti
        g.inv = Inventory::default();
        g.inv.add(PLANK as Item, 4);
        g.open_inv();
        for k in 0..4 {
            g.grid[k] = Stack::new(PLANK as Item, 1);
        }
        g.inv.s[0].n = 0;
        g.inv.s[0] = Stack::EMPTY;
        assert_eq!(g.craft_result(), Stack::new(CRAFTING as Item, 1));
        g.close_craft();
        // pech: temir rudasini pishirish uchun ko'mir kerak
        g.inv = Inventory::default();
        g.open_craft(Station::Furnace);
        g.grid[0] = Stack::new(IRON_ORE as Item, 2);
        assert_eq!(g.craft_result(), Stack::EMPTY, "yoqilg'isiz pishmaydi");
        g.inv.add(items::COAL, 1);
        assert_eq!(g.craft_result(), Stack::new(items::IRON_INGOT, 1));
        g.take_result();
        assert_eq!(g.cursor, Stack::new(items::IRON_INGOT, 1));
        assert_eq!(g.grid[0].n, 1);
        assert_eq!(g.inv.count(items::COAL), 0, "ko'mir yoqildi");
        assert!(g.fuel_left >= 6, "ko'mir 8 ta pishirishga yetadi");
        g.cursor = Stack::EMPTY;
        g.take_result();
        assert_eq!(g.grid[0].n, 0);
    }

    #[test]
    fn ekin_osadi_va_hosil_beradi() {
        let mut g = game_on_floor();
        g.survival = true;
        g.inv.s[0] = Stack::new(items::SEEDS, 3);
        g.sel = 0;
        g.update(0.016, true);
        let t = g.target.expect("pol");
        // pol toshdan; ekin tuproqqa ekiladi
        g.world.set_block(&t.cell, DIRT);
        g.update(0.016, true);
        g.place_block();
        assert_eq!(g.inv.s[0].n, 2);
        assert_eq!(g.crops.len(), 1);
        let c = g.crops[0].0;
        assert_eq!(g.world.block(&c), CROP0);
        for _ in 0..(80.0 / 0.05) as usize {
            g.update(0.05, true);
        }
        assert_eq!(g.world.block(&c), CROP3, "80 s da pishishi kerak");
        assert!(!solid(CROP3));
    }

    #[test]
    fn ovqat_va_sandiq_ombori() {
        let mut g = game_on_floor();
        g.survival = true;
        g.vitals.hunger = 5.0;
        g.inv.s[0] = Stack::new(items::BREAD, 2);
        g.sel = 0;
        g.place_block();
        assert_eq!(g.inv.s[0].n, 1);
        assert!(g.vitals.hunger >= 9.9);
        // o'ljali sandiq: birinchi ochilganda oddiy sandiqqa aylanadi, ichida o'lja
        g.update(0.016, true);
        let t = g.target.expect("pol");
        g.world.set_block(&t.cell, LOOTCHEST);
        g.update(0.016, true);
        g.inv.s[0] = Stack::new(STONE as Item, 5);
        g.place_block();
        assert_eq!(g.mode, Mode::Craft);
        assert_eq!(g.station, Station::Chest);
        assert_eq!(g.world.block(&t.cell), CHEST);
        let arr = g.chests[&chest_key(&t.cell)];
        assert!(arr.iter().any(|s| s.item == items::COAL) && arr.iter().any(|s| s.item == items::IRON_INGOT));
        assert_eq!(g.inv.s[0].n, 5, "sandiq ochish blok sarflamaydi");
        // sandiqdan buyumni inventarga ko'chiramiz
        let l = Layout::new(2400.0, 1080.0);
        let i = arr.iter().position(|s| s.item == items::COAL).unwrap();
        let (x, y) = l.craft_grid_slot(Station::Chest, i);
        g.touch_down(1, x + 5.0, y + 5.0);
        assert_eq!(g.cursor.item, items::COAL);
        let (x, y) = l.craft_inv_slot(20);
        g.touch_down(1, x + 5.0, y + 5.0);
        assert!(g.cursor.is_empty());
        assert_eq!(g.inv.s[20].item, items::COAL);
        // saqlanadi va qayta o'qiladi
        let bytes = encode_save(&g.saved(), &[]);
        let (s2, _) = decode_save(&bytes).unwrap();
        assert_eq!(s2.chests.len(), 1);
        let g2 = s2.chests[0].1.iter().filter(|s| s.item == items::COAL).count();
        assert_eq!(g2, 0, "ko'mir olib qo'yilgan");
        // buzilganda ichidagisi inventarga tushadi
        g.close_craft();
        let before = g.inv.count(items::IRON_INGOT);
        g.finish_break(t.cell, CHEST);
        assert!(g.inv.count(items::IRON_INGOT) > before);
        assert!(g.chests.is_empty());
    }

    #[test]
    fn sehr_va_iksir() {
        let mut g = game_on_floor();
        g.survival = true;
        g.inv.add(items::GOLD_INGOT, 10);
        g.open_craft(Station::Enchant);
        g.grid[0] = Stack::new(items::tool(3, 3), 1);
        let r = g.craft_result();
        assert_eq!(r.ench, 1);
        g.take_result();
        assert_eq!(g.cursor.ench, 1);
        assert_eq!(g.inv.count(items::GOLD_INGOT), 8, "1-daraja narxi 2 oltin");
        // o'tkirlik zarbani oshiradi
        assert!(items::damage(&g.cursor) > items::damage(&Stack::new(items::tool(3, 3), 1)));
        // yetarli oltin bo'lmasa sehrlanmaydi
        g.inv = Inventory::default();
        g.grid[0] = g.cursor;
        g.cursor = Stack::EMPTY;
        assert_eq!(g.craft_result(), Stack::EMPTY);
        g.close_craft();
        // iksirlar
        g.vitals.health = 4.0;
        g.inv.s[1] = Stack::new(items::POTION_HEAL, 1);
        g.inv.s[2] = Stack::new(items::POTION_SPEED, 1);
        g.sel = 1;
        g.place_block();
        assert!(g.vitals.health >= 14.0);
        g.sel = 2;
        g.place_block();
        g.update(0.016, true);
        assert!(g.player.speed_mult > 1.3 && g.ui_state().status.contains("TEZLIK"));
    }

    #[test]
    fn redstone_tutqich_o_yinda() {
        let mut g = game_on_floor();
        g.survival = false;
        g.update(0.016, true);
        let t = g.target.expect("pol");
        let top = Cell { r: t.cell.r + 1, ..t.cell };
        let (lv, w1, w2, lamp) = (top, Cell { u: top.u + 1, ..top }, Cell { u: top.u + 2, ..top }, Cell { u: top.u + 3, ..top });
        g.world.set_block(&lv, LEVER_OFF);
        for c in [w1, w2] {
            g.world.set_block(&c, WIRE_OFF);
        }
        g.world.set_block(&lamp, RLAMP_OFF);
        for c in [w1, w2, lamp] {
            g.after_edit(&c, AIR, g.world.block(&c));
        }
        assert_eq!(g.world.block(&lamp), RLAMP_OFF);
        let d = crate::redstone::toggle_lever(&g.world, &lv);
        g.dirty.extend(d);
        assert_eq!(g.world.block(&lamp), RLAMP_ON);
        assert_eq!(g.world.block(&w2), WIRE_ON);
        assert!(!g.dirty.is_empty());
    }

    #[test]
    fn hayvon_kopayadi() {
        let mut g = game_on_floor();
        g.survival = true;
        g.update(0.016, true);
        let fwd = g.player.camera_basis_flat().2;
        for k in 0..2 {
            let pos = d_add(g.player.pos, d_add(d_mul(fwd, 8.0), d_mul(g.player.camera_basis_flat().0, k as f64 * 3.0)));
            let mut m = Mob::new(entity::COW, pos, fwd);
            m.t = 100.0;
            g.mobs.push(m);
        }
        g.inv.s[0] = Stack::new(items::WHEAT, 5);
        g.sel = 0;
        // ikkalasini ham boqamiz (to'g'ridan-to'g'ri holat orqali)
        for m in g.mobs.iter_mut() {
            m.love = 20.0;
        }
        for _ in 0..4 {
            g.update(0.05, true);
        }
        assert_eq!(g.mobs.len(), 3, "bola tug'ilmadi");
        let baby = g.mobs.iter().find(|m| m.baby > 0.0).expect("bola");
        assert!(baby.scale() < 1.0 && entity::size(entity::COW).1 * baby.scale() < 5.0);
        assert!(g.mobs.iter().filter(|m| m.love > 0.0).count() == 0);
    }

    #[test]
    fn jonzotga_zarba_va_tushgan_narsa() {
        let mut g = game_on_floor();
        g.survival = true;
        g.update(0.016, true);
        let fwd = g.player.camera_basis_flat().2;
        let pos = d_add(g.player.pos, d_mul(fwd, 8.0));
        let mut m = Mob::new(entity::COW, pos, fwd);
        m.t = 100.0;
        g.mobs.push(m);
        // pastga qaraymiz
        let mut ok = false;
        for k in 0..40 {
            g.player.pitch = -0.02 * k as f32;
            g.aim();
            if g.mob_hit().is_some() {
                ok = true;
                break;
            }
        }
        assert!(ok, "pastga qaraganda ham jonzot topilmadi");
        g.inv.s[0] = Stack::new(items::tool(3, 3), 1); // olmos qilich
        g.sel = 0;
        let l = Layout::new(2400.0, 1080.0);
        g.touch_down(2, l.brk.cx, l.brk.cy);
        for _ in 0..40 {
            g.update(0.016, true);
            if g.mobs.is_empty() {
                break;
            }
        }
        assert!(g.mobs.iter().all(|m| m.kind != entity::COW || m.hp < 10.0), "zarba tegmadi");
    }

    #[test]
    fn zombi_zarar_yetkazadi() {
        let mut g = game_on_floor();
        g.survival = true;
        g.update(0.016, true);
        let pos = d_add(g.player.pos, d_mul(g.player.camera_basis_flat().2, 2.0));
        g.mobs.push(Mob::new(entity::ZOMBIE, pos, [1.0, 0.0, 0.0]));
        let hp0 = g.vitals.health;
        for _ in 0..40 {
            g.update(0.05, true);
        }
        assert!(g.vitals.health < hp0, "zombi urmadi");
    }

    #[test]
    fn oyga_otish_past_ogirlik_va_qaytish() {
        let earth = Arc::new(World::new(1));
        let mut g = Game::new(earth.clone(), None);
        for _ in 0..60 {
            g.update(0.016, true);
        }
        assert!(g.player.on_ground, "Yerda tushib turishi kerak");
        let e_pos = g.player.pos;
        let moon = Arc::new(World::new_dim(1, 1));
        g.enter_world(moon.clone(), 1);
        assert_eq!(g.dim, 1);
        assert!(!Arc::ptr_eq(&g.world, &earth));
        for _ in 0..120 {
            g.update(0.016, true);
        }
        assert!(g.player.on_ground, "Oyda yer ustida turishi kerak");
        assert!((g.player.gravity - 1.0 / 6.0).abs() < 1e-9);
        // sakrash balandligi Yerdagidan ancha katta
        let base = d_len(g.player.pos);
        g.touches.push(Touch { id: 9, role: Role::Btn(Btn::Jump), last: (0.0, 0.0) });
        let mut apex = 0.0f64;
        for _ in 0..100 {
            g.update(0.016, true);
            apex = apex.max(d_len(g.player.pos) - base);
        }
        assert!(apex > 9.0, "Oyda sakrash {apex} blok (Yerda ~2.5)");
        assert!(g.mobs.is_empty(), "Oyda jonzot yo'q");
        // Yerga qaytish: oldingi joy tiklanadi
        g.touches.clear();
        g.enter_world(earth, 0);
        assert!(d_len(d_sub(g.player.pos, e_pos)) < 50.0, "Yerdagi joy tiklanmadi");
        assert_eq!(g.player.gravity, 1.0);
    }

    #[test]
    fn pauza_tugmalari_sorov_beradi() {
        let mut g = game_on_floor();
        g.mode = Mode::Pause;
        g.pause_action(PauseAct::Dim);
        assert_eq!(g.request, Some(Req::Dim(1)));
        g.request = None;
        g.slot = 3;
        g.pause_action(PauseAct::Slot);
        assert_eq!(g.request, Some(Req::Slot(1)));
        assert_eq!(g.ui_state().slot, 3);
    }

    #[test]
    fn tarmoq_jurnali_va_tashqi_ozgarish() {
        let mut g = game_on_floor();
        g.world.set_logging(true);
        g.update(0.016, true);
        let t = g.target.expect("pol");
        g.world.set_block(&t.cell, GLASS);
        let out = g.world.take_outbox();
        assert_eq!(out, vec![(t.cell, GLASS)]);
        // tashqi o'zgarish jurnalga yozilmaydi
        g.world.set_block_remote(&t.cell, BRICK);
        assert!(g.world.take_outbox().is_empty());
        assert_eq!(g.world.block(&t.cell), BRICK);
        g.world.set_logging(false);
        g.world.set_block(&t.cell, STONE);
        assert!(g.world.take_outbox().is_empty());
    }

    #[test]
    fn hayvonlar_iqlimga_qarab_va_qadam_tovushi() {
        use crate::earth;
        assert_eq!(pick_animal(SAND, earth::DESERT, 0.5), Some(entity::CAMEL));
        assert_eq!(pick_animal(SAND, earth::GRASS, 0.5), None, "plyajda hayvon yo'q");
        assert_eq!(pick_animal(SNOW, earth::ICE, 0.5), Some(entity::BEAR));
        assert_eq!(pick_animal(GRASS, earth::FOREST, 0.1), Some(entity::DEER));
        assert_eq!(pick_animal(GRASS, earth::GRASS, 0.1), Some(entity::COW));
        assert_eq!(pick_animal(WATER, earth::GRASS, 0.1), None);
        assert_eq!(step_sfx(SAND), Sfx::StepSand);
        assert_eq!(step_sfx(STONE), Sfx::StepStone);
        assert_eq!(step_sfx(PLANK), Sfx::StepWood);
        assert_eq!(step_sfx(SNOW), Sfx::StepSnow);
        assert_eq!(step_sfx(GRASS), Sfx::StepGrass);
    }

    #[test]
    fn fasl_va_quyosh_ozgaradi() {
        let mut g = game_on_floor();
        g.season = 0.47; // yoz
        let summer = g.decl();
        g.season = 0.97; // qish
        assert!(summer > 0.3 && g.decl() < -0.3);
        assert_eq!(season_name(0.30), "BAHOR");
        assert_eq!(season_name(0.55), "YOZ");
        assert_eq!(season_name(0.80), "KUZ");
        assert_eq!(season_name(0.05), "QISH");
        // pauza tugmasi fasllarni aylantiradi
        g.season = 0.30;
        let mut seen = Vec::new();
        for _ in 0..4 {
            g.pause_action(PauseAct::Season);
            seen.push(season_name(g.season));
        }
        assert_eq!(seen, vec!["YOZ", "KUZ", "QISH", "BAHOR"]);
        // fasl rangi: o'rta kenglikda kuzda kuz ko'rsatkichi katta, Oyda yo'q
        g.player.pos = d_mul(crate::earth::latlon_dir(45.0, 20.0), SEA_R as f64 + 50.0);
        g.season = 0.78;
        assert!(g.season_tint()[0] > 0.6 && g.season_tint()[1] < 0.2);
        g.season = 0.97;
        assert!(g.season_tint()[1] > 0.6);
        g.player.pos = d_mul(crate::earth::latlon_dir(2.0, 20.0), SEA_R as f64 + 50.0);
        assert_eq!(g.season_tint(), [0.0, 0.0], "ekvatorda fasl yo'q");
        g.dim = 1;
        assert_eq!(g.season_tint(), [0.0, 0.0]);
    }

    #[test]
    fn muhit_tovushlari_hisoblanadi() {
        let mut g = game_on_floor();
        g.update_ambient();
        let a = g.ambient;
        assert!(a[0] > 0.1 && a[0] <= 1.0, "shamol {a:?}");
        g.dim = 1;
        g.update_ambient();
        assert_eq!(g.ambient, [0.0; 4], "Oyda havo yo'q");
    }

    #[test]
    fn saqlashda_inventar_saqlanadi() {
        let mut g = game_on_floor();
        g.survival = true;
        g.inv.add(items::DIAMOND, 3);
        g.inv.s[4] = Stack { item: items::tool(0, 2), n: 1, used: 17, ench: 2 };
        let bytes = encode_save(&g.saved(), &[]);
        let (s2, _) = decode_save(&bytes).expect("o'qish");
        assert_eq!(s2.inv, g.inv);
        assert_eq!(s2.inv.s[4].used, 17);
        assert_eq!(s2.inv.s[4].ench, 2);
        // eski GCS4 formati ham o'qiladi
        let mut old = bytes.clone();
        old[3] = b'4';
        let n = 4 + 48 + 4 + 1 + 9 + 1 + 4 + 1 + 4 + 1 + 8;
        // GCS6 da: dim(1) + inventar(36*6) + sandiq soni(4) + sandiqlar; eski formatda bular yo'q
        let chest_bytes = g.chests.len() * (25 + 27 * 6);
        let tail = old.split_off(n + 1 + items::SLOTS * 6 + 4 + chest_bytes);
        old.truncate(n);
        old.extend_from_slice(&tail);
        let (s3, _) = decode_save(&old).expect("eski format");
        assert!(s3.inv.s.iter().all(|s| s.is_empty()));
    }

    #[test]
    fn olim_va_qayta_tugilish() {
        let mut g = game_on_floor();
        g.survival = true;
        let spawn = g.spawn;
        g.vitals.damage(100.0);
        g.update(0.016, true);
        assert_eq!(g.mode, Mode::Dead);
        let l = Layout::new(2400.0, 1080.0);
        let (x, y, w, h) = l.respawn_btn();
        g.touch_down(1, x + w / 2.0, y + h / 2.0);
        assert_eq!(g.mode, Mode::Play);
        assert_eq!(g.vitals.health, crate::vitals::MAX_HP);
        assert!(d_len(d_sub(g.player.pos, spawn)) < 1e-6, "qayta tug'ilish joyi");
    }
}
