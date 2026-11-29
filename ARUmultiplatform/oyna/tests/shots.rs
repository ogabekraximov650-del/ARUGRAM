//! Ko'rinmas (pbuffer) OpenGL ES kontekstida haqiqiy kadrlarni chizadi va rasmga oladi (CI'da Mesa llvmpipe).
use oyna::{app::App, egl::Egl, game::State, png::encode_rgba, ui::Layout};

const W: i32 = 1280;
const H: i32 = 576;

fn save(name: &str, px: &[u8]) {
    if let Ok(d) = std::env::var("GIGA_SNAP_DIR") {
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(format!("{d}/{name}.png"), encode_rgba(W as u32, H as u32, px)).unwrap();
    }
}

fn px(img: &[u8], x: i32, y: i32) -> [i32; 3] {
    let i = ((y.clamp(0, H - 1) * W + x.clamp(0, W - 1)) * 4) as usize;
    [img[i] as i32, img[i + 1] as i32, img[i + 2] as i32]
}

fn shot(app: &mut App, name: &str) -> Vec<u8> {
    app.draw(W, H);
    let img = app.read_pixels(W, H);
    save(name, &img);
    img
}

fn dark(c: [i32; 3]) -> bool {
    c[0] < 60 && c[1] < 40 && c[2] < 40
}

#[test]
fn ekran_rasmlari() {
    let mut egl = match Egl::new(true) {
        Ok(e) => e,
        Err(e) => {
            if std::env::var("GIGA_REQUIRE_GL").is_ok() {
                panic!("EGL ishga tushmadi: {e}");
            }
            eprintln!("EGL yo'q ({e}) — rasm testi o'tkazib yuborildi");
            return;
        }
    };
    egl.make_pbuffer(W, H).expect("pbuffer");
    let mut app = App::new("").expect("ilova");
    app.game.w = W as f32;
    app.game.h = H as f32;
    let l = Layout::new(W as f32, H as f32);

    // 1. Menyu: to'q qizil fon, to'q sariq orol
    let m = shot(&mut app, "1_menyu");
    let bg = px(&m, 6, 6);
    assert!(bg[0] > 80 && bg[0] < 140 && bg[1] < 40, "menyu foni: {bg:?}");
    let (cx, cy) = l.door_center(1);
    let d = px(&m, cx as i32, (cy + 40.0 * l.s) as i32);
    assert!(d[0] > 200 && d[1] > 200, "1-eshik yorqin bo'lishi kerak: {d:?}");
    let (lx, ly) = l.door_center(10);
    let lk = px(&m, lx as i32, (ly + 40.0 * l.s) as i32);
    assert!(lk[0] < 190, "qulflangan eshik xira: {lk:?}");

    // 2. 1-raund: tepa — sariq-to'q sariq, pastki — qizil; ikkita qora qahramon
    app.touch(oyna::app::TouchEv::Down(1, cx, cy));
    app.touch(oyna::app::TouchEv::Up(1));
    for _ in 0..10 {
        app.step(W, H, 0.016);
    }
    assert_eq!(app.game.play.level.n, 1);
    let p = shot(&mut app, "2_raund1");
    let top = px(&p, W / 2, (l.hh * 0.45) as i32);
    let bot = px(&p, W / 2, (l.hh * 1.55) as i32);
    assert!(top[0] > 200 && top[1] > 150, "tepa dunyo sariq: {top:?}");
    assert!(bot[0] > 180 && bot[1] < 130, "pastki dunyo qizil: {bot:?}");
    let a = &app.game.play.a;
    let (ax, ay) = l.tr_cam(false, 0.0, a.x, a.y + 0.45);
    assert!(dark(px(&p, ax as i32, ay as i32)), "tepa qahramon qora");
    let b = &app.game.play.b;
    let (bx, by) = l.tr_cam(true, 0.0, b.x, b.y + 0.45);
    assert!(dark(px(&p, bx as i32, by as i32)), "pastki qahramon qora");
    // pastki qahramon ekranning O'NG tomonida (ko'zgu), tepasi chapda
    assert!(ax < W as f32 * 0.5 && bx > W as f32 * 0.5);

    // 3. O'ngga yursak tepa o'ngga, pastki chapga yuradi
    app.touch(oyna::app::TouchEv::Down(2, l.right.x + 20.0, l.right.y + 20.0));
    let (a0, b0) = (app.game.play.a.x, app.game.play.b.x);
    for _ in 0..60 {
        app.step(W, H, 0.016);
    }
    assert!(app.game.play.a.x > a0 + 1.0 && app.game.play.b.x > b0 + 1.0, "ikkala dunyo bir xil yo'nalishda");
    shot(&mut app, "3_yurish");
    app.touch(oyna::app::TouchEv::Up(2));

    // 4. Keyingi raundlar (tikan, chuqurlik, to'siq)
    app.game.unlocked = 10;
    for n in [4usize, 7, 10] {
        app.game.start(n);
        for _ in 0..4 {
            app.step(W, H, 0.016);
        }
        let s = shot(&mut app, &format!("4_raund{n}"));
        let mut dark_px = 0;
        for y in (0..H).step_by(3) {
            for x in (0..W).step_by(3) {
                if dark(px(&s, x, y)) {
                    dark_px += 1;
                }
            }
        }
        assert!(dark_px > 150, "raund {n}: qora shakllar (qahramon/tikan) ko'rinmayapti: {dark_px}");
    }

    // 5. O'lim chaqnashi
    app.game.start(2);
    app.game.state = State::Dying(0.3);
    app.game.flash = 1.0;
    let f = shot(&mut app, "5_olim");
    assert!(px(&f, W / 2, (l.hh * 0.45) as i32)[0] > 150);
}
