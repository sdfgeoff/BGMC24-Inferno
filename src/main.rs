mod audio;
use audio::Audio;
mod cockpit;
mod game;
mod render;
mod track;
use game::{Game, Screen, DT};
use glam::Vec2;
use miniquad::*;

use std::collections::HashSet;

#[derive(Clone)]
struct Settings {
    music: bool,
    sounds: bool,
    fx: bool,
    shading: bool,
    invert: bool,
    sx: u8,
    sy: u8,
    best: u32,
}
#[cfg(target_arch = "wasm32")]
extern "C" {
    fn inferno_read(slot: i32) -> i32;
    fn inferno_write(slot: i32, value: i32);
}
#[cfg(not(target_arch = "wasm32"))]
fn prefs_path() -> std::path::PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        })
        .join("bgmc-inferno/settings")
}
impl Settings {
    fn load() -> Self {
        #[cfg(target_arch = "wasm32")]
        let v: Vec<i32> = (0..8).map(|i| unsafe { inferno_read(i) }).collect();
        #[cfg(not(target_arch = "wasm32"))]
        let v: Vec<i32> = std::fs::read_to_string(prefs_path())
            .unwrap_or_default()
            .split_whitespace()
            .map(|s| s.parse().unwrap_or(-1))
            .collect();
        let read = |i, default| v.get(i).copied().filter(|n| *n >= 0).unwrap_or(default);
        Self {
            music: read(0, 1) > 0,
            sounds: read(1, 1) > 0,
            fx: read(2, 1) > 0,
            shading: read(3, 1) > 0,
            invert: read(4, 0) > 0,
            sx: read(5, 50).clamp(5, 100) as u8,
            sy: read(6, 50).clamp(5, 100) as u8,
            best: read(7, 0) as u32,
        }
    }
    fn save(&self) {
        let v = [
            self.music as i32,
            self.sounds as i32,
            self.fx as i32,
            self.shading as i32,
            self.invert as i32,
            self.sx as i32,
            self.sy as i32,
            self.best as i32,
        ];
        #[cfg(target_arch = "wasm32")]
        for (i, n) in v.iter().enumerate() {
            unsafe { inferno_write(i as i32, *n) }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let p = prefs_path();
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(p, v.map(|n| n.to_string()).join(" "));
        }
    }
}
struct App {
    g: Game,
    r: render::Renderer,
    s: Settings,
    a: Audio,
    keys: HashSet<KeyCode>,
    look: Vec2,
    boost: bool,
    warp: bool,
    time: f64,
    carry: f32,
    resume: Screen,

    seed: u32,
    preview: bool,
    replay_tick: Option<usize>,
    drive_replay: bool,
}
impl App {
    fn new(audio: Audio) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let drive_replay = std::env::args().any(|v| v == "--reference-drives");
        #[cfg(target_arch = "wasm32")]
        let drive_replay = false;
        let mut s = Settings::load();
        if drive_replay {
            s.music = false;
        }
        let seed = (date::now() * 1000.) as u64 as u32;
        #[cfg(not(target_arch = "wasm32"))]
        let tick = std::env::args().find_map(|s| {
            s.strip_prefix("--reference-tick=")
                .and_then(|s| s.parse::<usize>().ok())
        });
        #[cfg(target_arch = "wasm32")]
        let tick: Option<usize> = None;
        let g = if let Some(tick) = tick {
            Game::reference(tick)
        } else {
            Game::new(seed, s.best)
        };
        Self {
            g,
            drive_replay,
            preview: tick.is_some(),
            #[cfg(not(target_arch = "wasm32"))]
            replay_tick: std::env::args()
                .any(|v| v == "--reference-run" || v == "--reference-drives")
                .then_some(0),
            #[cfg(target_arch = "wasm32")]
            replay_tick: None,
            r: render::Renderer::new(),
            s,
            a: audio,
            keys: HashSet::new(),
            look: Vec2::ZERO,
            boost: false,
            warp: false,
            time: date::now(),
            carry: 0.,
            resume: Screen::Flight,

            seed,
        }
    }
    fn grab(&mut self, yes: bool) {
        window::set_cursor_grab(yes);
        window::show_mouse(!yes);
        self.look = Vec2::ZERO;
        self.boost = false;
        self.warp = false;
        self.keys.clear();
    }
    fn start(&mut self) {
        self.seed = self.seed.wrapping_add(7919) % 1000;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(seed) = std::env::var("INFERNO_SEED")
            .ok()
            .and_then(|s| s.parse().ok())
        {
            self.seed = seed;
        }
        if self.replay_tick.is_some() {
            self.replay_tick = Some(0);
            self.seed = 42;
        }
        self.g = Game::new(self.seed, self.s.best);
        self.g.screen = Screen::Countdown;
        self.grab(true);
    }
    fn quit(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        window::quit();
        #[cfg(target_arch = "wasm32")]
        {
            self.g.screen = Screen::Title;
            self.grab(false);
        }
    }
    fn pause(&mut self) {
        if self.g.screen == Screen::Pause {
            self.g.screen = self.resume;
            self.grab(matches!(self.resume, Screen::Flight | Screen::Countdown));
        } else if matches!(
            self.g.screen,
            Screen::Title | Screen::Flight | Screen::Countdown | Screen::Score
        ) {
            self.resume = self.g.screen;
            self.g.screen = Screen::Pause;
            self.grab(false);
        }
    }
}
impl EventHandler for App {
    fn update(&mut self) {
        if self.preview {
            return;
        }
        let now = date::now();
        self.carry += ((now - self.time) as f32).clamp(0., 0.15);
        self.time = now;
        let n = (self.carry / DT) as usize;
        if n == 0 {
            return;
        }
        let arrows = Vec2::new(
            self.keys.contains(&KeyCode::Right) as i32 as f32
                - self.keys.contains(&KeyCode::Left) as i32 as f32,
            self.keys.contains(&KeyCode::Up) as i32 as f32
                - self.keys.contains(&KeyCode::Down) as i32 as f32,
        );
        let motion = std::mem::take(&mut self.look) / n as f32;
        let (_, height) = window::screen_size();
        let mut delta = Vec2::new(-motion.x, -motion.y) / height.max(1.);
        if delta.x.abs() < 0.002 {
            delta.x = 0.;
        }
        if delta.y.abs() < 0.002 {
            delta.y = 0.;
        }
        let turn = Vec2::new(-arrows.x, arrows.y)
            + delta
                * Vec2::new(
                    self.s.sx as f32,
                    self.s.sy as f32 * if self.s.invert { -1. } else { 1. },
                );

        let before = self.g.screen;
        for _ in 0..n {
            self.carry -= DT;
            let scripted = self
                .replay_tick
                .filter(|_| self.drive_replay && self.g.screen == Screen::Flight);
            let turn = if let Some(t) = &mut self.replay_tick {
                let v = Game::reference_input(*t);
                if self.g.screen == Screen::Flight {
                    *t += 1;
                }
                v
            } else {
                turn
            };
            let hit = self.g.tick(
                turn.clamp(Vec2::splat(-5.), Vec2::splat(5.)),
                scripted.is_some_and(|t| (12..48).contains(&t))
                    || self.boost
                    || self.keys.contains(&KeyCode::Space),
                scripted.is_some_and(|t| (60..96).contains(&t))
                    || self.warp
                    || self.keys.contains(&KeyCode::LeftShift),
            );
            self.a.tick(&self.g, &self.s, hit);
        }
        if self.g.screen == Screen::Score && before != Screen::Score {
            self.grab(false);
            self.s.best = self.g.best;
            self.s.save();
        }
    }
    fn draw(&mut self) {
        self.r.draw(&self.g, &self.s, self.resume);
    }
    fn raw_mouse_motion(&mut self, dx: f32, dy: f32) {
        if self.g.screen == Screen::Flight {
            self.look += Vec2::new(dx, dy);
        }
    }
    fn mouse_button_down_event(&mut self, b: MouseButton, x: f32, y: f32) {
        let (w, h) = window::screen_size();
        let width = w.min(h * 16. / 9.);
        let (x, y) = ((x - w / 2.) * 10. / width, (h / 2. - y) * 10. / width);
        match self.g.screen {
            Screen::Title => self.start(),
            Screen::Score if y < -2.15 && x < -1.65 => self.start(),
            Screen::Score if y < -2.15 && x.abs() < 1.8 => self.pause(),
            Screen::Score if y < -2.15 && x > 2.9 => self.quit(),
            Screen::Pause => {
                if b != MouseButton::Left {
                    return;
                }
                if (y + 2.038).abs() < 0.27 {
                    if (x + 1.598).abs() < 1.14 {
                        self.pause();
                    } else if (x - 1.482).abs() < 0.86 {
                        self.quit();
                    }
                } else if (y - 0.794).abs() < 0.22 && (-2.74..2.27).contains(&x) {
                    if x < -0.23 {
                        self.s.music ^= true;
                    } else {
                        self.s.fx ^= true;
                    }
                } else if (y - 0.357).abs() < 0.22 && (-2.74..2.27).contains(&x) {
                    if x < -0.23 {
                        self.s.sounds ^= true;
                    } else {
                        self.s.shading ^= true;
                    }
                } else if (y + 1.338).abs() < 0.27 && (x + 0.701).abs() < 2.08 {
                    self.s.invert ^= true;
                } else if (y + 0.606).abs() < 0.23 {
                    for (cx, value, step) in [
                        (-2.022, 0, -1),
                        (-0.892, 0, 1),
                        (0.708, 1, -1),
                        (1.879, 1, 1),
                    ] {
                        if (x - cx).abs() < 0.165 {
                            let v = if value == 0 {
                                &mut self.s.sx
                            } else {
                                &mut self.s.sy
                            };
                            *v = (*v as i32 + step).clamp(1, 100) as u8;
                        }
                    }
                }
                self.s.save();
            }
            Screen::Flight => match b {
                MouseButton::Left => self.boost = true,
                MouseButton::Right => self.warp = true,
                _ => (),
            },
            _ => (),
        }
    }
    fn mouse_button_up_event(&mut self, b: MouseButton, _: f32, _: f32) {
        match b {
            MouseButton::Left => self.boost = false,
            MouseButton::Right => self.warp = false,
            _ => (),
        }
    }
    fn key_down_event(&mut self, k: KeyCode, _: KeyMods, repeat: bool) {
        self.keys.insert(k);
        if repeat {
            return;
        }
        if k == KeyCode::Escape {
            self.pause();
            return;
        }
        if k == KeyCode::Enter {
            match self.g.screen {
                Screen::Pause => self.pause(),
                Screen::Title | Screen::Score => self.start(),
                _ => (),
            }
            return;
        }
        if self.g.screen == Screen::Pause {
            match k {
                KeyCode::M => self.s.music ^= true,
                KeyCode::S => self.s.sounds ^= true,
                KeyCode::F => self.s.fx ^= true,
                KeyCode::L => self.s.shading ^= true,
                KeyCode::I => self.s.invert ^= true,
                KeyCode::Key1 => self.s.sx = self.s.sx.saturating_sub(5).max(5),
                KeyCode::Key2 => self.s.sx = (self.s.sx + 5).min(100),
                KeyCode::Key3 => self.s.sy = self.s.sy.saturating_sub(5).max(5),
                KeyCode::Key4 => self.s.sy = (self.s.sy + 5).min(100),
                _ => return,
            }
            self.s.save();
        }
    }
    fn key_up_event(&mut self, k: KeyCode, _: KeyMods) {
        self.keys.remove(&k);
    }
    fn window_minimized_event(&mut self) {
        if matches!(self.g.screen, Screen::Countdown | Screen::Flight) {
            self.pause();
        }
    }
}
fn main() {
    let audio = Audio::new();
    miniquad::start(
        conf::Conf {
            window_title: "INFERNO".into(),
            window_width: 960,
            window_height: 540,
            platform: conf::Platform {
                webgl_version: conf::WebGLVersion::WebGL2,
                ..Default::default()
            },
            ..Default::default()
        },
        move || Box::new(App::new(audio)),
    );
}
