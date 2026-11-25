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
    vel: Vec3,
    turn: Vec2,
    roll: f32,
    base: f32,
    pub shield: f32,
    pub boost: f32,
    pub warp: f32,
    pub speed: f32,
    pub distance: f32,
    pub bonus: f32,
    streak: f32,
    min_shield: f32,
    awarded: u16,
    pub message: String,
    pub message_time: f32,
    pub screen: Screen,
    pub clock: f32,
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
            turn: Vec2::ZERO,
            roll: 0.,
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
            message: "RUN FROM THE FIRE".into(),
            message_time: 2.,
            screen: Screen::Title,
            clock: 0.,
            hit_flash: 0.,
            boosting: false,
            slowing: false,
            best,
        }
    }
    pub fn score(&self) -> u32 {
        (self.distance + self.bonus) as u32
    }
    pub fn tick(&mut self, look: Vec2, boost: bool, warp: bool) -> bool {
        if matches!(self.screen, Screen::Title | Screen::Pause | Screen::Score) {
            return false;
        }
        self.clock += DT;
        match self.screen {
            Screen::Countdown => {
                if self.clock >= 4. {
                    self.screen = Screen::Flight;
                    self.clock = 0.;
                    self.message = "GO".into();
                    self.message_time = 1.;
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
        self.turn = self.turn * 0.80 + look * 0.20;
        let up = self.track.segments[self.track.current]
            .start
            .z_axis
            .truncate();
        let level_error = up.dot(self.ori * Vec3::X);
        self.roll += DT * (-self.turn.x * 2. + level_error * 8. - self.roll * 4.);
        self.ori = (self.ori
            * Quat::from_rotation_z(-self.turn.x * DT)
            * Quat::from_rotation_x(self.turn.y * DT)
            * Quat::from_rotation_y(self.roll * DT))
        .normalize();
        let forward = self.ori * Vec3::Y;
        self.vel += (forward * self.base * (1. + 2. * b) * (1. - 0.5 * w) - self.vel) * (5. * DT);
        let steps = (self.vel.length() * DT / 0.12).ceil().max(1.) as usize;
        let mut hit = false;
        for _ in 0..steps {
            self.pos += self.vel * (DT / steps as f32);
            hit |= self.track.collide(&mut self.pos, &mut self.vel);
            if self.track.advance(self.pos) {
                self.shield -= 0.1;
            }
        }
        self.distance += self.vel.length() / 100.;
        self.speed = self.vel.dot(forward) * 10.;
        self.shield = (self.shield + DT / 60.).min(0.5);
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
