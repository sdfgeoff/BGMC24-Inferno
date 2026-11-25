mod game;
mod render;
mod track;
use game::{Game, Screen, DT};
use glam::Vec2;
use miniquad::*;
use quad_snd::{AudioContext, PlaySoundParams, Sound};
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
    fn lines(&self) -> Vec<String> {
        let flag = |v| if v { "ON" } else { "OFF" };
        vec![
            format!("M   MUSIC     {}", flag(self.music)),
            format!("S   SOUND     {}", flag(self.sounds)),
            format!("F   POST FX   {}", flag(self.fx)),
            format!("L   LIGHTING  {}", flag(self.shading)),
            format!("I   INVERT Y  {}", flag(self.invert)),
            format!("1 / 2   X SENSITIVITY   {}", self.sx),
            format!("3 / 4   Y SENSITIVITY   {}", self.sy),
        ]
    }
}
struct Audio {
    ctx: AudioContext,
    loops: [Sound; 3],
    hit: Sound,
    started: bool,
}
impl Audio {
    fn new() -> Self {
        let ctx = AudioContext::new();
        let load = |data: &[u8]| Sound::load(&ctx, data);
        let loops = [
            load(include_bytes!("../Game/Data/Music/TheFatRat - Unity.ogg")),
            load(include_bytes!("../Game/Data/Music/air.wav")),
            load(include_bytes!("../Game/Data/Music/booster.wav")),
        ];
        let hit = load(include_bytes!("../Game/Data/Music/collide.wav"));
        Self {
            ctx,
            loops,
            hit,
            started: false,
        }
    }
    fn update(&mut self, g: &Game, s: &Settings, hit: bool) {
        let live = matches!(g.screen, Screen::Countdown | Screen::Flight | Screen::Crash);
        if live && !self.started {
            #[cfg(target_arch = "wasm32")]
            if self.loops.iter().any(|l| !l.is_loaded()) {
                return;
            }
            for l in &self.loops {
                l.play(
                    &self.ctx,
                    PlaySoundParams {
                        looped: true,
                        volume: 0.,
                    },
                );
            }
            self.started = true;
        }
        if self.started {
            let gains = [
                if live && s.music { 0.45 } else { 0. },
                if g.screen == Screen::Flight && s.sounds {
                    (g.speed / 400.).clamp(0., 0.35)
                } else {
                    0.
                },
                if live && g.boosting && s.sounds {
                    0.45
                } else {
                    0.
                },
            ];
            for (l, volume) in self.loops.iter().zip(gains) {
                l.set_volume(&self.ctx, volume);
            }
            if g.screen == Screen::Score {
                for l in &self.loops {
                    l.stop(&self.ctx);
                }
                self.started = false;
            }
        }
        if hit && s.sounds {
            self.hit.play(
                &self.ctx,
                PlaySoundParams {
                    looped: false,
                    volume: 0.55,
                },
            );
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
    last_hit: f64,
    seed: u32,
}
impl App {
    fn new() -> Self {
        let s = Settings::load();
        let seed = (date::now() * 1000.) as u64 as u32;
        Self {
            g: Game::new(seed, s.best),
            r: render::Renderer::new(),
            s,
            a: Audio::new(),
            keys: HashSet::new(),
            look: Vec2::ZERO,
            boost: false,
            warp: false,
            time: date::now(),
            carry: 0.,
            resume: Screen::Flight,
            last_hit: 0.,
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
        self.seed = self.seed.wrapping_add(7919);
        self.g = Game::new(self.seed, self.s.best);
        self.g.screen = Screen::Countdown;
        self.grab(true);
    }
    fn pause(&mut self) {
        if self.g.screen == Screen::Pause {
            self.g.screen = self.resume;
            self.grab(matches!(self.resume, Screen::Flight | Screen::Countdown));
        } else if matches!(
            self.g.screen,
            Screen::Title | Screen::Flight | Screen::Countdown
        ) {
            self.resume = self.g.screen;
            self.g.screen = Screen::Pause;
            self.grab(false);
        }
    }
}
impl EventHandler for App {
    fn update(&mut self) {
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
        let turn = arrows * 2.1
            + Vec2::new(
                motion.x * self.s.sx as f32,
                -motion.y * self.s.sy as f32 * if self.s.invert { -1. } else { 1. },
            ) * 0.004;
        let mut hit = false;
        let before = self.g.screen;
        for _ in 0..n {
            self.carry -= DT;
            hit |= self.g.tick(
                turn.clamp(Vec2::splat(-5.), Vec2::splat(5.)),
                self.boost || self.keys.contains(&KeyCode::Space),
                self.warp || self.keys.contains(&KeyCode::LeftShift),
            );
        }
        if self.g.screen == Screen::Score && before != Screen::Score {
            self.grab(false);
            self.s.best = self.g.best;
            self.s.save();
        }
        let sound_hit = hit && now - self.last_hit > 0.20;
        if sound_hit {
            self.last_hit = now;
        }
        self.a.update(&self.g, &self.s, sound_hit);
    }
    fn draw(&mut self) {
        self.r.draw(&self.g, &self.s);
    }
    fn raw_mouse_motion(&mut self, dx: f32, dy: f32) {
        if self.g.screen == Screen::Flight {
            self.look += Vec2::new(dx, dy);
        }
    }
    fn mouse_button_down_event(&mut self, b: MouseButton, _: f32, _: f32) {
        match self.g.screen {
            Screen::Title | Screen::Score => self.start(),
            Screen::Pause => self.pause(),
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
    miniquad::start(
        conf::Conf {
            window_title: "INFERNO".into(),
            window_width: 1100,
            window_height: 700,
            platform: conf::Platform {
                webgl_version: conf::WebGLVersion::WebGL2,
                ..Default::default()
            },
            ..Default::default()
        },
        || Box::new(App::new()),
    );
}
