use crate::track::Track;
use glam::{Quat, Vec2, Vec3};
pub const DT: f32 = 1. / 60.;
#[derive(Clone, Copy, PartialEq)]
pub enum Screen {
    Title,
    Countdown,
    Flight,
    Pause,
    Crash,
    Score,
}
pub struct Game {
    pub track: Track,
    pub pos: Vec3,
    pub ori: Quat,
    pub vel: Vec3,
    angular: Vec3,
    bounce: Vec3,
    friction_cache: Vec<(usize, f32)>,
    pub hit_angle: f32,
    base: f32,
    pub shield: f32,
    pub boost: f32,
    pub warp: f32,
    pub speed: f32,
    pub distance: f32,
    pub bonus: f32,
    pub streak: f32,
    min_shield: f32,
    awarded: u16,
    pub achievements: Vec<&'static str>,
    pub message: String,
    pub message_time: f32,
    pub screen: Screen,
    pub clock: f32,
    pub streak_noise: u32,
    pub hit_flash: f32,
    pub boosting: bool,
    pub slowing: bool,
    pub best: u32,
}
impl Game {
    pub fn new(seed: u32, best: u32) -> Self {
        Self {
            track: Track::new(seed),
            pos: Vec3::ZERO,
            ori: Quat::IDENTITY,
            vel: Vec3::ZERO,
            angular: Vec3::ZERO,
            bounce: Vec3::ZERO,
            friction_cache: Vec::new(),
            hit_angle: 0.,
            base: 6.,
            shield: 0.5,
            boost: 5.,
            warp: 5.,
            speed: 0.,
            distance: 0.,
            bonus: 0.,
            streak: 0.,
            min_shield: 1.,
            awarded: 0,
            achievements: Vec::new(),
            message: "RUN FROM THE FIRE".into(),
            message_time: 2.,
            screen: Screen::Title,
            clock: 0.,
            streak_noise: seed,
            hit_flash: 0.,
            boosting: false,
            slowing: false,
            best,
        }
    }
    pub fn reference_input(t: usize) -> Vec2 {
        Vec2::new(if (60..68).contains(&t) { 0.12 } else { 0. }, 0.)
    }
    pub fn reference(tick: usize) -> Self {
        let mut g = Self::new(42, 0);
        g.track = Track::reference();
        g.screen = Screen::Flight;
        g.message = "GO".into();
        for t in 0..tick {
            g.tick(Self::reference_input(t), false, false);
        }
        g
    }
    pub fn score(&self) -> u32 {
        (self.distance + self.bonus) as u32
    }
    pub fn tick(&mut self, look: Vec2, boost: bool, warp: bool) -> bool {
        if matches!(self.screen, Screen::Title | Screen::Pause | Screen::Score) {
            return false;
        }
        self.clock += DT;
        self.streak_noise = self
            .streak_noise
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        match self.screen {
            Screen::Countdown => {
                self.boost = ((self.clock - 0.1) * 5.).clamp(0., 5.);
                self.warp = ((self.clock - 0.4) * 5.).clamp(0., 5.);
                self.shield = ((self.clock - 0.7) * 0.25).clamp(0., 0.5);
                if self.clock >= 4. {
                    self.screen = Screen::Flight;
                    self.clock = 0.;
                    self.message = "GO".into();
                    self.message_time = 2.;
                }
                return false;
            }
            Screen::Crash => {
                if self.clock >= 2. {
                    self.screen = Screen::Score;
                    self.best = self.best.max(self.score());
                }
                return false;
            }
            _ => (),
        }
        self.message_time -= DT;
        self.hit_flash = (self.hit_flash - DT * 3.).max(0.);
        let charge = |v: &mut f32, pressed: bool, regen: f32| {
            if pressed {
                let amount = v.min(DT);
                *v -= amount;
                amount / DT
            } else {
                *v = (*v + DT * 5. / regen).min(5.);
                0.
            }
        };
        let b = charge(&mut self.boost, boost, 6.);
        let w = charge(&mut self.warp, warp, 15.);
        self.boosting = b > 0.;
        self.slowing = w > 0.;
        if !self.boosting {
            self.base += DT / 15.;
        }
        let level = self.track.ground(self.pos, self.ori).map_or(0., |up| {
            (self.ori.inverse() * up.cross(self.ori * Vec3::Z)).y
        });
        let torque = 60. * Vec3::new(look.y, -look.x * 0.5, look.x)
            - 30. * self.angular
            - Vec3::Y * (100. * level);
        let forward = self.ori * Vec3::Y;
        self.distance += self.vel.length() / 100.;
        self.speed = self.vel.dot(forward) * 10.;
        // Bullet's sphere inertia is 2mr²/5, r = 0.25, m = 1.
        self.angular = self.angular * 0.9f32.powf(DT) + torque * (DT * DT / 0.025);
        let contact_angular = self.ori * self.angular;
        self.ori = (self.ori * Quat::from_scaled_axis(self.angular * DT)).normalize();
        self.vel = self.vel * 0.96f32.powf(DT)
            + (forward * self.base * (1. + 2. * b) * (1. - 0.5 * w) - self.vel) * (300. * DT * DT);
        // The BGE collision callback is delivered on the following logic tick.
        let hit = self.bounce != Vec3::ZERO;
        self.vel += self.bounce * (1000. * DT * DT);
        self.bounce = Vec3::ZERO;
        let contact_velocity = self.vel;
        let previous_friction = std::mem::take(&mut self.friction_cache);
        for (key, normal, separation) in self.track.contacts(self.pos) {
            let gap = separation - 0.25;
            let desired = if gap > 0. { -gap / DT } else { -0.2 * gap / DT };
            let impulse = (desired - self.vel.dot(normal)).max(0.);
            self.vel += impulse * normal;
            let surface = contact_velocity + contact_angular.cross(-normal * 0.25);
            let tangent = surface - normal * surface.dot(normal);
            let friction = if impulse > 0. {
                impulse * 0.25
            } else {
                previous_friction
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map_or(0., |(_, f)| f * 0.85)
            };
            self.vel -= tangent.normalize_or_zero() * friction.min(tangent.length());
            self.friction_cache.push((key, friction));
            self.bounce += normal;
            let dir = self.ori.inverse() * normal;
            self.hit_angle = dir.z.atan2(dir.x);
        }
        let previous_position = self.pos;
        self.pos += self.vel * DT;
        if self.track.advance(previous_position, self.pos) {
            self.shield -= 0.1;
        }
        self.shield = (self.shield + DT / 60.).min(0.5);
        if self.track.outside_guided_deck(self.pos) {
            self.shield -= 0.35 * DT;
            self.hit_flash = 0.45;
            if self.message != "RETURN TO CATWALK" {
                self.message = "RETURN TO CATWALK".into();
            }
            self.message_time = 0.4;
        }
        if hit {
            self.shield -= DT;
            self.hit_flash = 1.;
        }
        self.min_shield = self.min_shield.min(self.shield * 2.);
        if self.speed > 150. {
            self.streak += (self.speed - 150.) / 50.;
        } else {
            self.bonus += self.streak;
            self.streak = 0.;
        }
        let awards = [
            (self.distance > 200., 2000, "200 METERS"),
            (self.distance > 500., 8000, "500 METERS"),
            (self.distance > 1000., 15000, "1000 METERS"),
            (self.distance > 1500., 30000, "1500 METERS"),
            (self.distance > 2000., 40000, "2000 METERS"),
            (self.speed > 200., 2000, "JNR BOOSTER"),
            (self.speed > 250., 4000, "SNR BOOSTER"),
            (self.speed > 300., 10000, "SPEED FREAK"),
            (self.speed > 400., 20000, "SPEED DEMON"),
            (self.speed > 500., 30000, "WARP GOD"),
            (
                self.min_shield < 0.3 && self.shield > 0.45,
                15000,
                "RECOVERY",
            ),
            (self.min_shield < 0.1 && self.shield > 0.4, 30000, "PHOENIX"),
            (
                self.min_shield < 0.01 && self.shield > 0.15,
                30000,
                "FROM THE ASHES",
            ),
        ];
        for (i, (earned, points, name)) in awards.into_iter().enumerate() {
            if earned && self.awarded & (1 << i) == 0 {
                self.achievements.push(name);
                self.awarded |= 1 << i;
                self.bonus += points as f32;
                self.message = name.into();
                self.message_time = 2.;
            }
        }
        if self.shield <= 0. {
            self.shield = 0.;
            self.screen = Screen::Crash;
            self.clock = 0.;
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_pause_boost_and_score() {
        let mut g = Game::new(42, 12);
        g.screen = Screen::Countdown;
        for _ in 0..241 {
            g.tick(Vec2::ZERO, false, false);
        }
        assert!(g.screen == Screen::Flight);
        g.tick(Vec2::ZERO, true, false);
        g.tick(Vec2::ZERO, true, false);
        assert!(g.boost < 5. && g.distance > 0.);
        g.screen = Screen::Pause;
        let pos = g.pos;
        g.tick(Vec2::ONE, true, true);
        assert_eq!(pos, g.pos);
        g.screen = Screen::Flight;
        g.distance = 201.;
        g.shield = -1.;
        g.tick(Vec2::ZERO, false, false);
        assert!(g.screen == Screen::Crash);
        for _ in 0..122 {
            g.tick(Vec2::ZERO, false, false);
        }
        assert!(g.screen == Screen::Score);
        assert_eq!(g.best, g.score());
        assert!(g.best >= 2201);
    }
}

#[cfg(test)]
mod parity {
    use super::*;
    #[test]
    fn flight_matches_seed42_blender_trace() {
        for (tick, pos, speed, distance) in [
            (30, [0., 1.976561, 0.], 55.0522, 1.130482),
            (60, [0., 4.899327, 0.], 59.70922, 2.879848),
            (90, [-0.045022, 7.904824, -0.000289], 60.34723, 4.682819),
            (250, [-0.560420, 24.235752, -0.003947], 62.13837, 14.48447),
            (300, [-0.458636, 29.046007, 0.392339], 55.92138, 17.41773),
        ] {
            let g = Game::reference(tick);
            assert!(g.pos.distance(pos.into()) < 0.001, "position at {tick}");
            assert!((g.speed - speed).abs() < 0.01, "speed at {tick}");
            assert!((g.distance - distance).abs() < 0.001, "distance at {tick}");
        }
    }

    #[test]
    fn boost_and_warp_match_blender_reference() {
        let mut g = Game::reference(0);
        for t in 0..96 {
            g.tick(
                Game::reference_input(t),
                (12..48).contains(&t),
                (60..96).contains(&t),
            );
            if t == 47 || t == 95 {
                let (y, speed, boost, warp) = if t == 47 {
                    (8.784634, 172.44328, 4.4, 5.)
                } else {
                    (14.322276, 33.23728, 5., 4.4)
                };
                assert!((g.pos.y - y).abs() < 0.001);
                assert!((g.speed - speed).abs() < 0.01);
                assert!((g.boost - boost).abs() < 0.001 && (g.warp - warp).abs() < 0.001);
            }
        }
    }
}
