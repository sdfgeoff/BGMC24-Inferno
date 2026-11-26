use crate::{
    game::{Game, Screen},
    track::Vertex,
};
use glam::Vec2;
use std::collections::HashMap;

struct Shape {
    vertices: Vec<Vertex>,
    advance: f32,
}
pub struct Cockpit {
    shapes: HashMap<String, Shape>,
}
fn word(data: &mut &[u8]) -> [u8; 4] {
    let (a, b) = data.split_at(4);
    *data = b;
    a.try_into().unwrap()
}
impl Cockpit {
    pub fn load() -> Self {
        let mut data = &include_bytes!("../generated/hud.bin")[..];
        let mut shapes = HashMap::new();
        while !data.is_empty() {
            let n = data[0] as usize;
            let name = String::from_utf8(data[1..1 + n].to_vec()).unwrap();
            data = &data[1 + n..];
            let count = u32::from_le_bytes(word(&mut data));
            let advance = f32::from_le_bytes(word(&mut data));
            let mut f = || f32::from_le_bytes(word(&mut data));
            let vertices = (0..count)
                .map(|_| Vertex {
                    pos: [f(), f(), 0.],
                    normal: [f(), f(), f()],
                    uv: [f(), 1. - f()],
                    material: 0.,
                    noise_uv: [0.; 2],
                    tangent: [0.; 4],
                })
                .collect();
            shapes.insert(name, Shape { vertices, advance });
        }
        Self { shapes }
    }
    fn shape(
        &self,
        out: &mut Vec<Vertex>,
        name: &str,
        offset: Vec2,
        scale: f32,
        angle: f32,
        mode: f32,
    ) {
        let s = &self.shapes[name];
        let rot = Vec2::from_angle(angle);
        out.extend(s.vertices.iter().map(|v| {
            let xy = rot.rotate(Vec2::new(v.pos[0], v.pos[1])) * scale + offset;
            Vertex {
                pos: [xy.x, xy.y, 0.],
                material: mode,
                ..*v
            }
        }));
    }
    pub fn text(
        &self,
        out: &mut Vec<Vertex>,
        mut x: f32,
        y: f32,
        size: f32,
        text: &str,
        color: [f32; 3],
    ) {
        for c in text.bytes() {
            let key = format!("glyph{}", c);
            if let Some(s) = self.shapes.get(&key) {
                // Text takes its color from the BGE font object.
                let start = out.len();
                self.shape(out, &key, Vec2::new(x, y), size, 0., 0.);
                for v in &mut out[start..] {
                    v.normal = color;
                }
                x += s.advance * size;
            }
        }
    }
    pub fn paint(&self, g: &Game, screen: Screen) -> Vec<Vertex> {
        let mut out = Vec::new();
        let intro = screen == Screen::Countdown;
        let local = g.ori.inverse() * g.vel;
        let mut shape = |name: &str, offset: Vec2, angle: f32, mode: f32| {
            self.shape(&mut out, name, offset, 1., angle, mode)
        };
        shape("CenterIndicator", Vec2::ZERO, 0., 0.);
        shape(
            "DirectionIndicator",
            Vec2::new(local.x, local.z) / 3.,
            0.,
            0.,
        );
        for (name, fraction) in [
            ("LeftIndicatorA", g.boost / 5.),
            ("LeftIndicatorB", g.warp / 5.),
            ("RightIndicator", g.shield * 2.),
        ] {
            shape(name, Vec2::ZERO, 0., 2. + (1. - fraction).clamp(0., 0.95));
        }
        if intro {
            for (name, until) in [
                ("HelpTextTimeWarp", 2.8),
                ("HelpTextBoost", 3.),
                ("HelpTextShield", 3.5),
            ] {
                let phase = (g.clock * 60.).floor();
                let flicker = (phase * 19.17).sin().abs();
                if until - g.clock > flicker {
                    shape(name, Vec2::ZERO, 0., 0.);
                }
            }
        } else if g.shield < 0.15 {
            shape("LowShieldWarning", Vec2::ZERO, 0., 0.);
        }
        if g.hit_flash > 0. {
            shape("HitIndicators", Vec2::ZERO, g.hit_angle, 6. + g.hit_flash);
        }
        let cyan = [0., 1., 1.];
        self.text(
            &mut out,
            -0.336,
            0.872,
            0.15,
            &format!("{:7.1}", g.speed),
            cyan,
        );
        self.text(
            &mut out,
            -2.936,
            -1.628,
            0.15,
            &format!("{:06.1}", g.distance),
            cyan,
        );
        self.text(
            &mut out,
            2.064,
            -1.628,
            0.15,
            &format!("  {:06}", g.score()),
            cyan,
        );
        if g.streak >= 1. {
            self.text(
                &mut out,
                2.064,
                -1.428,
                0.15,
                &format!("{:+.0}", g.streak),
                cyan,
            );
        }
        let message = if intro {
            match g.clock as i32 {
                0 => "Run from the Fire",
                1 => "3",
                2 => "2",
                _ => "1",
            }
        } else if g.message_time > 0. {
            &g.message
        } else {
            ""
        };
        let pad = (23i32 - message.len() as i32).max(0) as usize;
        self.text(
            &mut out,
            -2.96,
            1.3,
            0.4,
            &format!("{}{}", " ".repeat(pad), message),
            cyan,
        );
        let fade = if intro {
            (g.clock * 1.8).min(1.)
        } else if screen == Screen::Crash {
            (1. - g.clock * 0.6).max(0.)
        } else {
            1.
        };
        if fade < 1. {
            self.shape(&mut out, "Death", Vec2::ZERO, 1., 0., 4. + fade);
        }
        out
    }
}
