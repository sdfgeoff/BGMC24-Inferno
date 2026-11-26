use glam::{Mat4, Vec2, Vec3, Vec4};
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
// xyz is the emitting surface centre; w scales intensity by its area.
fn surface_fixtures(mesh: &[Vertex]) -> Vec<Vec4> {
    let mut triangles = mesh.chunks_exact(3).peekable();
    let mut fixtures = Vec::new();
    while let Some(face) = triangles.next() {
        if face[0].material as u8 & 23 != 22 {
            continue;
        }
        let measure = |tri: &[Vertex]| {
            let [a, b, c] = std::array::from_fn(|i| Vec3::from(tri[i].pos));
            let area = (b - a).cross(c - a).length() * 0.5;
            ((a + b + c) * (area / 3.), area)
        };
        let (mut moment, mut area) = measure(face);
        // The Blender exporter emits quads as (a,b,c), (a,c,d).
        if let Some(other) = triangles.next_if(|t| {
            t[0].material == face[0].material && t[0].pos == face[0].pos && t[1].pos == face[2].pos
        }) {
            let (m, a) = measure(other);
            moment += m;
            area += a;
        }
        if area > 1e-6 {
            fixtures.push((moment / area).extend(area));
        }
    }
    fixtures
}

struct Tile {
    fixtures: Vec<Vec4>,
    entry: &'static str,
    gates: Vec<Gate>,
    mesh: Vec<Vertex>,
}

#[derive(Clone)]
struct Gate {
    profile: &'static str,
    frame: Mat4,
    inverse: Mat4,
    polygon: Vec<Vec2>,
}
impl Gate {
    fn new(profile: &'static str, frame: Mat4, polygon: Vec<Vec2>) -> Self {
        Self {
            profile,
            frame,
            inverse: frame.inverse(),
            polygon,
        }
    }
    // Sweep the ship center against the authored convex face. The winding
    // may be clockwise or counterclockwise. The local forward axis is +Y.
    fn crossing(&self, from: Vec3, to: Vec3) -> Option<f32> {
        let a = self.inverse.transform_point3(from);
        let b = self.inverse.transform_point3(to);
        if a.y > 0.00001 || b.y <= 0. || b.y - a.y <= 0.000001 {
            return None;
        }
        let t = (-a.y / (b.y - a.y)).clamp(0., 1.);
        let hit = a.lerp(b, t);
        let point = Vec2::new(hit.x, hit.z);
        let mut positive = false;
        let mut negative = false;
        for (&u, &v) in self.polygon.iter().zip(self.polygon.iter().cycle().skip(1)) {
            let side = (v - u).perp_dot(point - u);
            positive |= side > 0.00001;
            negative |= side < -0.00001;
            if positive && negative {
                return None;
            }
        }
        Some(t)
    }
}
fn word(bytes: &mut &[u8]) -> [u8; 4] {
    let (value, rest) = bytes.split_at(4);
    *bytes = rest;
    value.try_into().unwrap()
}
fn interface(data: &mut &'static [u8]) -> &'static str {
    let (name, rest) = data[1..].split_at(data[0] as usize);
    *data = rest;
    std::str::from_utf8(name).expect("exported interface name")
}

fn load() -> Vec<Tile> {
    let mut data = &include_bytes!("../generated/track.bin")[..];
    let n = u32::from_le_bytes(word(&mut data));
    (0..n)
        .map(|_| {
            let entry = interface(&mut data);
            let exits = data[0];
            data = &data[1..];
            let gates = (0..exits)
                .map(|_| {
                    let profile = interface(&mut data);
                    let frame = Mat4::from_cols_array(&std::array::from_fn(|_| {
                        f32::from_le_bytes(word(&mut data))
                    }));
                    let points = data[0];
                    data = &data[1..];
                    let polygon = (0..points)
                        .map(|_| {
                            Vec2::new(
                                f32::from_le_bytes(word(&mut data)),
                                f32::from_le_bytes(word(&mut data)),
                            )
                        })
                        .collect();
                    Gate::new(profile, frame, polygon)
                })
                .collect();
            let count = u32::from_le_bytes(word(&mut data));
            let mut f = || f32::from_le_bytes(word(&mut data));
            let mesh: Vec<Vertex> = (0..count)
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
                fixtures: surface_fixtures(&mesh),
                entry,
                gates,
                mesh,
            }
        })
        .collect()
}
pub struct Segment {
    pub fixtures: Vec<Vec4>,
    pub start: Mat4,
    gates: Vec<Gate>,
    active_exit: usize,
    alternatives: Vec<Segment>,
    lineage: u32,
    depth: u32,
    min: Vec3,
    max: Vec3,
    pub mesh: Vec<Vertex>,
}
impl Segment {
    fn deck_below(&self, position: Vec3, direction: Vec3, mut nearest: f32) -> Option<(f32, Vec3)> {
        if !self.near(position, nearest) {
            return None;
        }
        let mut result = None;
        for f in self
            .mesh
            .chunks_exact(3)
            .filter(|f| f[0].material as u8 & 8 != 0)
        {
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
        result.map(|normal| (nearest, normal))
    }
    pub fn in_frustum(&self, clip: Mat4) -> bool {
        let center = (self.min + self.max) * 0.5;
        let half = (self.max - self.min) * 0.5;
        let rows = clip.transpose();
        [rows.x_axis, rows.y_axis, rows.z_axis].iter().all(|axis| {
            [rows.w_axis + *axis, rows.w_axis - *axis]
                .iter()
                .all(|plane| {
                    let n = plane.truncate();
                    n.dot(center) + plane.w + n.abs().dot(half) >= 0.
                })
        })
    }
    fn near(&self, p: Vec3, radius: f32) -> bool {
        p.cmpge(self.min - Vec3::splat(radius)).all()
            && p.cmple(self.max + Vec3::splat(radius)).all()
    }
    fn visible(&self) -> impl Iterator<Item = &Segment> {
        std::iter::once(self).chain(self.alternatives.iter())
    }
    fn new(tile: &Tile, start: Mat4) -> Self {
        let mesh: Vec<Vertex> = tile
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
            fixtures: tile
                .fixtures
                .iter()
                .map(|f| start.transform_point3(f.truncate()).extend(f.w))
                .collect(),
            gates: tile
                .gates
                .iter()
                .map(|g| Gate::new(g.profile, start * g.frame, g.polygon.clone()))
                .collect(),
            active_exit: 0,
            alternatives: Vec::new(),
            lineage: 0,
            depth: 0,
            min: mesh
                .iter()
                .fold(Vec3::splat(f32::INFINITY), |v, p| v.min(p.pos.into())),
            max: mesh
                .iter()
                .fold(Vec3::splat(f32::NEG_INFINITY), |v, p| v.max(p.pos.into())),
            mesh,
        }
    }
}
const PREVIEW_DISTANCE: f32 = 125.;

pub struct Track {
    tiles: Vec<Tile>,
    pub segments: VecDeque<Segment>,
    pub current: usize,
    seed: u32,
}
impl Track {
    pub fn new(seed: u32) -> Self {
        Self::with_tiles(seed, load())
    }
    pub fn reference() -> Self {
        let mut original = load();
        original.truncate(13); // Historical Blender course used by telemetry fixtures.
        Self::with_tiles(42, original)
    }
    fn with_tiles(seed: u32, tiles: Vec<Tile>) -> Self {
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
    fn child(&self, parent: &Segment, slot: usize) -> Segment {
        let gate = &parent.gates[slot];
        let depth = parent.depth.wrapping_add(1);
        // Linear courses retain the original seed + offset mapping. At a
        // fork, the stable author-assigned exit slot creates a new sequence.
        let lineage = if parent.gates.len() == 1 {
            parent.lineage
        } else {
            (parent.lineage ^ depth.wrapping_mul(0x9e3779b9) ^ slot as u32)
                .wrapping_mul(0x85ebca6b)
                .rotate_left(13)
        };
        let mut choices = self
            .tiles
            .iter()
            .skip(1)
            .filter(|t| t.entry == gate.profile);
        let roll = seeded_fraction((self.seed ^ lineage).wrapping_add(depth));
        let index = (roll * choices.clone().count() as f64) as usize;
        let mut next = Segment::new(
            choices.nth(index).expect("validated portal profile"),
            gate.frame,
        );
        next.depth = depth;
        next.lineage = lineage;
        next
    }
    // The camera far plane is 100. Preview every reachable exit, including
    // nested forks, until its travel distance exceeds the visible corridor.
    fn preview_arm(&self, parent: &Segment, slot: usize, remaining: f32, out: &mut Vec<Segment>) {
        let next = self.child(parent, slot);
        let origin = next.start.w_axis.truncate();
        for (slot, gate) in next.gates.iter().enumerate() {
            let length = gate.frame.w_axis.truncate().distance(origin);
            if length < remaining {
                self.preview_arm(&next, slot, remaining - length.max(0.1), out);
            }
        }
        out.push(next);
    }
    fn extend(&mut self) {
        let mut distance: f32 = self
            .segments
            .iter()
            .skip(self.current + 1)
            .map(|s| {
                s.gates[s.active_exit]
                    .frame
                    .w_axis
                    .truncate()
                    .distance(s.start.w_axis.truncate())
            })
            .sum();
        while self.segments.len() <= self.current + 35 || distance < PREVIEW_DISTANCE {
            let parent = self.segments.back().unwrap();
            let active = parent.active_exit;
            let next = self.child(parent, active);
            distance += next.gates[0]
                .frame
                .w_axis
                .truncate()
                .distance(next.start.w_axis.truncate());
            let mut others = Vec::new();
            for slot in 0..parent.gates.len() {
                if slot != active {
                    self.preview_arm(parent, slot, PREVIEW_DISTANCE, &mut others);
                }
            }
            self.segments.back_mut().unwrap().alternatives = others;
            self.segments.push_back(next);
        }
    }
    pub fn level_seed(&self) -> u32 {
        self.seed
    }
    pub fn visible_segments(&self) -> impl Iterator<Item = &Segment> {
        self.segments.iter().flat_map(Segment::visible)
    }
    pub fn advance(&mut self, mut from: Vec3, to: Vec3) -> bool {
        let mut reversed = false;
        loop {
            let here = &self.segments[self.current];
            if let Some((slot, t)) = here
                .gates
                .iter()
                .enumerate()
                .filter_map(|(i, g)| g.crossing(from, to).map(|t| (i, t)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
            {
                if slot != here.active_exit {
                    self.segments.truncate(self.current + 1);
                    self.segments[self.current].active_exit = slot;
                    self.extend();
                }
                from = from.lerp(to, t);
                self.current += 1;
                if self.current > 35 {
                    self.segments.pop_front();
                    self.current -= 1;
                }
                self.extend();
            } else if self.current > 0 {
                let previous = &self.segments[self.current - 1];
                let gate = &previous.gates[previous.active_exit];
                if let Some(t) = gate.crossing(to, from) {
                    // The reverse intersection is parameterised from 'to'.
                    from = to.lerp(from, t);
                    self.current -= 1;
                    reversed = true;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        reversed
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
                .flat_map(Segment::visible)
            {
                if let Some((distance, normal)) = seg.deck_below(position, direction, nearest) {
                    nearest = distance;
                    result = Some(normal);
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
        for s in self
            .segments
            .iter()
            .skip(self.current.saturating_sub(2))
            .take(self.current.min(2) + 3)
            .flat_map(Segment::visible)
        {
            if !s.near(pos, 0.255) {
                continue;
            }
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
                let group = (face[0].material as u8 & 8 != 0) as usize;
                if deepest[group].is_none_or(|(_, d)| len < d) {
                    deepest[group] = Some((normal, len));
                }
            }
            let offset = (s.depth ^ s.lineage.rotate_left(9)) as usize;
            contacts.extend(
                deepest
                    .into_iter()
                    .enumerate()
                    .filter_map(|(k, val)| val.map(|(n, d)| (offset.wrapping_mul(2) + k, n, d))),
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
    fn gallery_fixtures_follow_rotated_tiles() {
        let tiles = load();
        let gallery = &tiles[15];
        assert!(!gallery.fixtures.is_empty());
        let transform = Mat4::from_translation(Vec3::new(9., 4., -2.)) * Mat4::from_rotation_z(0.7);
        let placed = Segment::new(gallery, transform);
        for (local, world) in gallery.fixtures.iter().zip(placed.fixtures) {
            assert_eq!(
                world.truncate(),
                transform.transform_point3(local.truncate())
            );
            assert!(world.w > 0. && world.w == local.w);
        }
    }

    fn isolated_tile(index: usize) -> Track {
        let tiles = load();
        let segments = VecDeque::from([Segment::new(&tiles[index], Mat4::IDENTITY)]);
        Track {
            tiles,
            segments,
            current: 0,
            seed: 0,
        }
    }

    #[test]
    fn industrial_routes_clear_the_player_and_guide_the_bridge() {
        // The documented showcase seeds must reach the promised tile after
        // the opening adapter, using the normal generator and placement.
        for (seed, index) in [(193, 17), (22, 21)] {
            let generated = Track::new(seed);
            let expected = &generated.tiles[index];
            let reached = &generated.segments[2];
            assert_eq!(reached.mesh.len(), expected.mesh.len());
            assert_eq!(reached.gates[0].profile, expected.gates[0].profile);
        }
        let fork = isolated_tile(17);
        let room = isolated_tile(21);
        let mut routes = vec![];
        for side in [-1., 1.] {
            routes.push((
                &fork,
                vec![
                    (0., 0.),
                    (2.55 * side, 9.),
                    (3.1 * side, 12.),
                    (4.35 * side, 16.),
                    (6.6 * side, 21.),
                ],
            ));
        }
        let pump = isolated_tile(25);
        let fan = isolated_tile(26);
        for (track, sway) in [(&room, 0.), (&pump, 0.85), (&fan, -0.85)] {
            routes.push((track, vec![(0., 0.), (sway, 5.), (0., 10.)]));
        }
        for (track, route) in routes {
            for leg in route.windows(2) {
                let [(ax, ay), (bx, by)] = [leg[0], leg[1]];
                for step in 0..=20 {
                    let t = step as f32 / 20.;
                    let center = Vec3::new(ax + (bx - ax) * t, ay + (by - ay) * t, 0.);
                    for dx in [-0.8, 0., 0.8] {
                        for dz in [-0.5, 0., 0.5] {
                            let position = center + Vec3::new(dx, 0., dz);
                            assert!(
                                track.contacts(position).is_empty(),
                                "obstruction at {position}"
                            );
                        }
                    }
                }
            }
        }

        for index in [15, 16, 20] {
            let track = isolated_tile(index);
            let exit = track.segments[0].gates[0].frame;
            assert!(exit.y_axis.x.abs() > 0.4 && exit.z_axis.x.abs() > 0.2);
        }
    }
    #[test]
    fn fork_selection_is_bounded_and_repeatable_when_revisited() {
        let mut track = isolated_tile(17);
        track.extend();
        for slot in [1, 0, 1] {
            let gate = track.segments[0].gates[slot].clone();
            let p = |x, y| gate.frame.transform_point3(Vec3::new(x, y, 0.));
            assert!(gate.crossing(p(3., -0.5), p(3., 0.5)).is_none());
            assert!(gate.crossing(p(0., -0.5), p(0., 0.5)).is_some());
            track.advance(p(0., -0.5), p(0., 0.5));
            assert_eq!(track.current, 1);
            assert_eq!(track.segments[1].start, gate.frame);
            let expected = track.child(&track.segments[0], slot);
            assert_eq!(track.segments[1].lineage, expected.lineage);
            assert_eq!(track.segments[1].mesh.len(), expected.mesh.len());
            assert!(track.advance(p(0., 0.5), p(0., -0.5)));
            assert_eq!(track.current, 0);
        }
        for (left, right) in [(15, 23), (16, 24), (20, 22), (4, 5), (6, 7)] {
            let a = track.tiles[left].gates[0].frame.y_axis;
            let b = track.tiles[right].gates[0].frame.y_axis;
            assert!((a.x + b.x).abs() < 0.0001 && (a.z + b.z).abs() < 0.0001);
        }
    }

    #[test]
    fn preview_reaches_past_the_camera_on_both_arms() {
        let mut track = isolated_tile(17);
        track.extend();
        let fork = &track.segments[0];
        let mut parent = fork;
        let mut slot = 1;
        let mut length = 0.;
        while length < PREVIEW_DISTANCE {
            let expected = track.child(parent, slot);
            parent = fork
                .alternatives
                .iter()
                .find(|s| {
                    s.depth == expected.depth
                        && s.lineage == expected.lineage
                        && s.start == expected.start
                })
                .expect("preview ended within camera range");
            slot = 0;
            length += parent.gates[slot]
                .frame
                .w_axis
                .truncate()
                .distance(parent.start.w_axis.truncate());
        }
    }

    #[test]
    fn authored_tiles_join_and_course_stays_bounded() {
        let mut track = Track::new(123);
        assert!(track.tiles.len() > 1);
        for _ in 0..250 {
            let i = track.current;
            let exit = track.segments[i].gates[0].frame;
            assert_eq!(exit, track.segments[i + 1].start);
            track.advance(
                exit.transform_point3(-Vec3::Y * 0.01),
                exit.transform_point3(Vec3::Y * 0.01),
            );
            assert_eq!(exit, track.segments[track.current].start);
            assert!(track.segments.len() <= 71);
        }
    }
}
