//! OYNA — ikki dunyo, bitta barmoq: qiyin platformer. Rust + OpenGL ES, tashqi kutubxonasiz.
//!
//! `levels` (raundlar) -> `game` (fizika va holat) -> `ui` (tartib va chizish) -> `app` (hammasini birlashtiradi); `android` — qobiq.
pub mod app;
pub mod audio;
pub mod egl;
pub mod font;
pub mod game;
pub mod gfx;
pub mod gl;
pub mod hud;
pub mod png;
pub mod levels;
pub mod text;
pub mod ui;

#[cfg(target_os = "android")]
mod android;
