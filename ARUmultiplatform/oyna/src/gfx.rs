//! Chizish: faqat HUD shakllari (rangli to'rtburchak/uchburchak va matn) — butun o'yin shu bilan chiziladi.
use crate::gl::*;
use crate::hud::{Col, Hud, HV};
use crate::text::Atlas;
use std::ffi::c_void;

const HUD_VS: &str = "
attribute vec2 a_p; attribute vec2 a_uv; attribute vec4 a_c;
uniform vec2 u_scr; varying vec2 v_uv; varying vec4 v_c;
void main(){ gl_Position = vec4(a_p.x / u_scr.x * 2.0 - 1.0, 1.0 - a_p.y / u_scr.y * 2.0, 0.0, 1.0); v_uv = a_uv; v_c = a_c; }";

const HUD_FS: &str = "
precision mediump float;
varying vec2 v_uv; varying vec4 v_c; uniform sampler2D u_tex;
void main(){ gl_FragColor = vec4(v_c.rgb, v_c.a * texture2D(u_tex, v_uv).a); }";

pub struct Gfx {
    prog: u32,
    scr: i32,
    tex_u: i32,
    vbo: u32,
    tex: u32,
}

impl Gfx {
    pub fn new(atlas: &Atlas) -> Result<Gfx, String> {
        let prog = program(HUD_VS, HUD_FS, &["a_p", "a_uv", "a_c"])?;
        let vbo = gen_buffer();
        let mut tex = 0;
        unsafe {
            glGenTextures(1, &mut tex);
            glBindTexture(TEXTURE_2D, tex);
            glPixelStorei(UNPACK_ALIGNMENT, 1);
            glTexImage2D(TEXTURE_2D, 0, ALPHA as i32, atlas.w as i32, atlas.h as i32, 0, ALPHA, UNSIGNED_BYTE, atlas.px.as_ptr() as *const c_void);
            glTexParameteri(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR);
            glTexParameteri(TEXTURE_2D, TEXTURE_MAG_FILTER, LINEAR);
            glTexParameteri(TEXTURE_2D, TEXTURE_WRAP_S, CLAMP_TO_EDGE);
            glTexParameteri(TEXTURE_2D, TEXTURE_WRAP_T, CLAMP_TO_EDGE);
        }
        let e = unsafe { glGetError() };
        if e != 0 {
            return Err(format!("GL xato {e:#x} (boshlash)"));
        }
        Ok(Gfx { prog, scr: uniform(prog, "u_scr"), tex_u: uniform(prog, "u_tex"), vbo, tex })
    }

    /// Ekranni tozalab, HUD shakllarini chizadi.
    pub fn draw(&mut self, hud: &Hud, w: i32, h: i32, clear: Col) {
        unsafe {
            glViewport(0, 0, w, h);
            glClearColor(clear[0] as f32 / 255.0, clear[1] as f32 / 255.0, clear[2] as f32 / 255.0, 1.0);
            glClear(COLOR_BUFFER_BIT);
            glDisable(DEPTH_TEST);
            glDisable(CULL_FACE);
        }
        if hud.v.is_empty() {
            return;
        }
        unsafe {
            glEnable(BLEND);
            glBlendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
            glUseProgram(self.prog);
            glUniform2f(self.scr, w as f32, h as f32);
            glActiveTexture(TEXTURE0);
            glBindTexture(TEXTURE_2D, self.tex);
            glUniform1i(self.tex_u, 0);
            glBindBuffer(ARRAY_BUFFER, self.vbo);
        }
        buffer_data(ARRAY_BUFFER, &hud.v, DYNAMIC_DRAW);
        let stride = std::mem::size_of::<HV>() as i32;
        unsafe {
            glEnableVertexAttribArray(0);
            glEnableVertexAttribArray(1);
            glEnableVertexAttribArray(2);
            glVertexAttribPointer(0, 2, FLOAT, 0, stride, std::ptr::null());
            glVertexAttribPointer(1, 2, FLOAT, 0, stride, 8usize as *const c_void);
            glVertexAttribPointer(2, 4, UNSIGNED_BYTE, 1, stride, 16usize as *const c_void);
            glDrawArrays(TRIANGLES, 0, hud.v.len() as i32);
            glDisable(BLEND);
        }
    }

    pub fn read_pixels(&self, w: i32, h: i32) -> Vec<u8> {
        let mut px = vec![0u8; (w * h * 4) as usize];
        unsafe {
            glFinish();
            glReadPixels(0, 0, w, h, RGBA, UNSIGNED_BYTE, px.as_mut_ptr() as *mut c_void);
        }
        let row = (w * 4) as usize;
        let mut out = vec![0u8; px.len()];
        for y in 0..h as usize {
            out[y * row..(y + 1) * row].copy_from_slice(&px[(h as usize - 1 - y) * row..(h as usize - y) * row]);
        }
        out
    }
}
