use glam::{Mat4, Vec3};
use std::collections::VecDeque;

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub material: f32,
}
struct Tile {
    entry: u8,
    next: u8,
    exit: Mat4,
    mesh: Vec<Vertex>,
}
fn word(bytes: &mut &[u8]) -> [u8; 4] {
    let (value, rest) = bytes.split_at(4);
    *bytes = rest;
    value.try_into().unwrap()
}
fn load() -> Vec<Tile> {
    let mut data = &include_bytes!("../assets/track.bin")[..];
    let n = u32::from_le_bytes(word(&mut data));
    (0..n)
        .map(|_| {
            let (entry, next) = (data[0], data[1]);
            data = &data[2..];
            let exit = Mat4::from_cols_array(&std::array::from_fn(|_| {
                f32::from_le_bytes(word(&mut data))
            }));
            let count = u32::from_le_bytes(word(&mut data));
            let mut f = || f32::from_le_bytes(word(&mut data));
            let mesh = (0..count)
                .map(|_| Vertex {
                    pos: [f(), f(), f()],
                    normal: [f(), f(), f()],
                    uv: [f(), f()],
                    material: f(),
                })
                .collect();
            Tile {
                entry,
                next,
                exit,
                mesh,
            }
        })
        .collect()
}
pub struct Segment {
    pub start: Mat4,
    pub exit: Mat4,
    pub mesh: Vec<Vertex>,
    next: u8,
}
impl Segment {
    fn new(tile: &Tile, start: Mat4) -> Self {
        let mesh = tile
            .mesh
            .iter()
            .map(|v| Vertex {
                pos: start.transform_point3(v.pos.into()).into(),
                normal: start.transform_vector3(v.normal.into()).into(),
                ..*v
            })
            .collect();
        Self {
            start,
            exit: start * tile.exit,
            mesh,
            next: tile.next,
        }
    }
}
pub struct Track {
    tiles: Vec<Tile>,
    pub segments: VecDeque<Segment>,
    pub current: usize,
    seed: u32,
}
impl Track {
    pub fn new(seed: u32) -> Self {
        let tiles = load();
        let segments = VecDeque::from([Segment::new(&tiles[0], Mat4::IDENTITY)]);
        let mut t = Self {
            tiles,
            segments,
            current: 0,
            seed,
        };
        t.extend();
        t
    }
    fn extend(&mut self) {
        while self.segments.len() <= self.current + 35 {
            let prev = self.segments.back().unwrap();
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let mut choices = self.tiles.iter().skip(1).filter(|t| t.entry == prev.next);
            let index = ((self.seed as u64 * choices.clone().count() as u64) >> 32) as usize;
            self.segments
                .push_back(Segment::new(choices.nth(index).unwrap(), prev.exit));
        }
    }
    pub fn advance(&mut self, pos: Vec3) -> bool {
        let s = &self.segments[self.current];
        let forward = (pos - s.exit.w_axis.truncate()).dot(s.exit.y_axis.truncate()) > 0.;
        let reverse = self.current > 0
            && (pos - s.start.w_axis.truncate()).dot(s.start.y_axis.truncate()) < 0.;
        if forward {
            self.current += 1;
            if self.current > 35 {
                self.segments.pop_front();
                self.current -= 1;
            }
            self.extend();
        } else if reverse {
            self.current -= 1;
        }
        reverse
    }
    pub fn collide(&self, pos: &mut Vec3, velocity: &mut Vec3) -> bool {
        let mut hit = false;
        for s in self
            .segments
            .iter()
            .skip(self.current.saturating_sub(2))
            .take(if self.current >= 2 {
                5
            } else {
                self.current + 3
            })
        {
            for face in s.mesh.chunks_exact(3) {
                let [a, b, c] = std::array::from_fn(|i| Vec3::from(face[i].pos));
                let n = (b - a).cross(c - a).normalize_or_zero();
                if n == Vec3::ZERO {
                    continue;
                }
                let dist = (*pos - a).dot(n);
                if dist.abs() >= 0.25 {
                    continue;
                }
                let projection = *pos - dist * n;
                let inside = [(a, b), (b, c), (c, a)]
                    .iter()
                    .all(|&(u, v)| (v - u).cross(projection - u).dot(n) >= -1e-5);
                let nearest = if inside {
                    projection
                } else {
                    [(a, b), (b, c), (c, a)]
                        .iter()
                        .map(|&(u, v)| {
                            let e = v - u;
                            u + e
                                * (((*pos - u).dot(e) / e.length_squared().max(1e-9)).clamp(0., 1.))
                        })
                        .min_by(|u, v| {
                            u.distance_squared(*pos)
                                .total_cmp(&v.distance_squared(*pos))
                        })
                        .unwrap()
                };
                let delta = *pos - nearest;
                let len = delta.length();
                if len >= 0.25 {
                    continue;
                }
                let normal = if len > 1e-6 { delta / len } else { n };
                *pos += normal * (0.251 - len);
                *velocity -= normal * velocity.dot(normal).min(0.) * 1.25;
                hit = true;
            }
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_tiles_join_and_course_stays_bounded() {
        let mut track = Track::new(123);
        assert_eq!(track.tiles.len(), 13);
        for _ in 0..250 {
            let i = track.current;
            let exit = track.segments[i].exit;
            assert_eq!(exit, track.segments[i + 1].start);
            track.advance(exit.transform_point3(Vec3::Y * 0.01));
            assert_eq!(exit, track.segments[track.current].start);
            assert!(track.segments.len() <= 71);
        }
    }
}
