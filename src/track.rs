use glam::{Mat4, Vec3};
use std::collections::VecDeque;

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub material: f32,
    pub noise_uv: [f32; 2],
    pub tangent: [f32; 4],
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
                    noise_uv: [f(), f()],
                    tangent: [f(), f(), f(), f()],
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
                tangent: start
                    .transform_vector3(Vec3::from_slice(&v.tangent))
                    .extend(v.tangent[3])
                    .into(),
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
    next_offset: u32,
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
            next_offset: 1,
        };
        t.extend();
        t
    }
    fn extend(&mut self) {
        while self.segments.len() <= self.current + 35 {
            let prev = self.segments.back().unwrap();
            let mut choices = self.tiles.iter().skip(1).filter(|t| t.entry == prev.next);
            let index = (seeded_fraction(self.seed.wrapping_add(self.next_offset))
                * choices.clone().count() as f64) as usize;
            self.next_offset += 1;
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
    pub fn ground(&self, position: Vec3, orientation: glam::Quat) -> Option<Vec3> {
        let mut angle: f32 = 0.;
        for i in 1..=16 {
            let direction = orientation * Vec3::new(angle.sin(), 0., -angle.cos());
            let mut nearest = 10.;
            let mut result = None;
            for seg in self
                .segments
                .iter()
                .skip(self.current.saturating_sub(4))
                .take(10)
            {
                for f in seg.mesh.chunks_exact(3).filter(|f| f[0].material >= 8.) {
                    let [a, b, c] = std::array::from_fn(|i| Vec3::from(f[i].pos));
                    let e = b - a;
                    let q = c - a;
                    let h = direction.cross(q);
                    let det = e.dot(h);
                    if det.abs() < 1e-6 {
                        continue;
                    }
                    let v = position - a;
                    let u = v.dot(h) / det;
                    let cross = v.cross(e);
                    let t = direction.dot(cross) / det;
                    let dist = q.dot(cross) / det;
                    if u >= 0. && t >= 0. && u + t <= 1. && dist > 0. && dist < nearest {
                        nearest = dist;
                        result = Some(e.cross(q).normalize());
                    }
                }
            }
            if result.is_some() {
                return result;
            }
            angle = -(angle + (i % 2) as f32 * std::f32::consts::PI / 16.);
        }
        None
    }
    pub fn contacts(&self, pos: Vec3) -> Vec<(usize, Vec3, f32)> {
        let mut contacts = Vec::new();
        for (index, s) in self
            .segments
            .iter()
            .skip(self.current.saturating_sub(2))
            .take(if self.current >= 2 {
                5
            } else {
                self.current + 3
            })
            .enumerate()
        {
            let mut deepest = [None, None];
            for face in s.mesh.chunks_exact(3) {
                let [a, b, c] = std::array::from_fn(|i| Vec3::from(face[i].pos));
                let n = (b - a).cross(c - a).normalize_or_zero();
                if n == Vec3::ZERO {
                    continue;
                }
                let dist = (pos - a).dot(n);
                if dist.abs() >= 0.255 {
                    continue;
                }
                let projection = pos - dist * n;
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
                                * (((pos - u).dot(e) / e.length_squared().max(1e-9)).clamp(0., 1.))
                        })
                        .min_by(|u, v| u.distance_squared(pos).total_cmp(&v.distance_squared(pos)))
                        .unwrap()
                };
                let delta = pos - nearest;
                let len = delta.length();
                if len >= 0.255 {
                    continue;
                }
                let normal = if len > 1e-6 { delta / len } else { n };
                let group = (face[0].material >= 8.) as usize;
                if deepest[group].is_none_or(|(_, d)| len < d) {
                    deepest[group] = Some((normal, len));
                }
            }
            let offset = self.next_offset as usize - self.segments.len()
                + self.current.saturating_sub(2)
                + index;
            contacts.extend(
                deepest
                    .into_iter()
                    .enumerate()
                    .filter_map(|(k, val)| val.map(|(n, d)| (offset * 2 + k, n, d))),
            );
        }
        contacts
    }
}

// Python random.Random(integer).random() as used for each authored course offset.
// CPython seeds MT19937 with init_by_array, even for a one-word integer.
fn seeded_fraction(seed: u32) -> f64 {
    let mut mt = [0u32; 624];
    mt[0] = 19650218;
    for i in 1..624 {
        let x = mt[i - 1];
        mt[i] = 1812433253u32
            .wrapping_mul(x ^ (x >> 30))
            .wrapping_add(i as u32);
    }
    let mut i = 1;
    for pass in 0..2 {
        let (iterations, factor) = if pass == 0 {
            (624, 1664525u32)
        } else {
            (623, 1566083941u32)
        };
        for _ in 0..iterations {
            let last = mt[i - 1];
            let v = mt[i] ^ factor.wrapping_mul(last ^ (last >> 30));
            mt[i] = if pass == 0 {
                v.wrapping_add(seed)
            } else {
                v.wrapping_sub(i as u32)
            };
            i += 1;
            if i == 624 {
                mt[0] = mt[623];
                i = 1;
            }
        }
    }
    mt[0] = 0x80000000;
    let output = |i: usize| {
        let y = (mt[i] & 0x80000000) | (mt[i + 1] & 0x7fffffff);
        let mut x = mt[i + 397] ^ (y >> 1) ^ if y & 1 != 0 { 0x9908b0df } else { 0 };
        x ^= x >> 11;
        x ^= (x << 7) & 0x9d2c5680;
        x ^= (x << 15) & 0xefc60000;
        x ^ (x >> 18)
    };
    (((output(0) >> 5) as u64 * 67108864 + (output(1) >> 6) as u64) as f64) / 9007199254740992.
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
