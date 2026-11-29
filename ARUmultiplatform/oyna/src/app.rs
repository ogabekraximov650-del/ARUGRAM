//! Ilova: o'yin + chizish + saqlash. Platformadan mustaqil (Android'da ham, testlarda ham shu).
use crate::audio;
use crate::game::Game;
use crate::gfx::Gfx;
use crate::hud::Hud;
use crate::text::Atlas;
use crate::ui;

const FONT: &[u8] = include_bytes!("../assets/font.ttf");

pub enum TouchEv {
    Down(i32, f32, f32),
    Move(i32, f32, f32),
    Up(i32),
    Cancel,
}

pub struct App {
    pub game: Game,
    gfx: Gfx,
    atlas: Atlas,
    dir: String,
}

fn save_path(dir: &str) -> String {
    format!("{dir}/oyna.bin")
}

impl App {
    /// GL konteksti joriy bo'lishi shart. `dir` — saqlash papkasi (bo'sh bo'lsa saqlanmaydi).
    pub fn new(dir: &str) -> Result<App, String> {
        audio::start();
        audio::set_music(false);
        let atlas = Atlas::build(FONT, 48.0).ok_or("shrift atlasi qurilmadi")?;
        let gfx = Gfx::new(&atlas)?;
        let mut game = Game::new();
        if !dir.is_empty() {
            if let Ok(b) = std::fs::read(save_path(dir)) {
                game.decode(&b);
            }
        }
        Ok(App { game, gfx, atlas, dir: dir.to_string() })
    }

    pub fn touch(&mut self, e: TouchEv) {
        match e {
            TouchEv::Down(id, x, y) => self.game.touch_down(id, x, y),
            TouchEv::Move(..) => {}
            TouchEv::Up(id) => self.game.touch_up(id),
            TouchEv::Cancel => self.game.touch_cancel(),
        }
    }

    /// Orqaga tugmasi: raunddan menyuga qaytadi. Har doim ishlatiladi (`true`).
    pub fn back(&mut self) -> bool {
        if self.game.screen == crate::game::Screen::Play {
            self.game.to_menu();
        }
        true
    }

    pub fn save(&mut self) {
        if self.dir.is_empty() {
            return;
        }
        let path = save_path(&self.dir);
        let tmp = format!("{path}.tmp");
        if std::fs::write(&tmp, self.game.encode()).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
        self.game.dirty = false;
    }

    /// Toza chiqish belgisi.
    pub fn mark(&self, running: bool) {
        if self.dir.is_empty() {
            return;
        }
        let flag = format!("{}/running.flag", self.dir);
        if running {
            let _ = std::fs::write(&flag, b"1");
        } else {
            let _ = std::fs::remove_file(&flag);
        }
    }

    pub fn step(&mut self, w: i32, h: i32, dt: f32) {
        self.game.w = w as f32;
        self.game.h = h as f32;
        self.game.update(dt);
        for s in self.game.sfx.drain(..) {
            audio::play(s);
        }
        if self.game.dirty {
            self.save();
        }
    }

    pub fn draw(&mut self, w: i32, h: i32) {
        let mut hud = Hud::new(&self.atlas);
        ui::draw(&mut hud, &self.game, w as f32, h as f32);
        self.gfx.draw(&hud, w, h, [0, 0, 0, 255]);
    }

    /// Bitta kadr: mantiq + chizish.
    pub fn frame(&mut self, w: i32, h: i32, dt: f32) {
        self.step(w, h, dt);
        self.draw(w, h);
    }

    pub fn read_pixels(&self, w: i32, h: i32) -> Vec<u8> {
        self.gfx.read_pixels(w, h)
    }
}
