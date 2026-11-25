use crate::{
    game::{Game, Screen},
    Settings,
};

const CLIPS: [&[u8]; 4] = [
    include_bytes!("../Game/Data/Music/TheFatRat - Unity.ogg"),
    include_bytes!("../Game/Data/Music/air.wav"),
    include_bytes!("../Game/Data/Music/booster.wav"),
    include_bytes!("../Game/Data/Music/collide.wav"),
];

#[cfg(not(target_arch = "wasm32"))]
mod backend {
    use std::{ffi::c_void, io::Cursor, ptr};
    #[link(name = "libopenal.so.1", kind = "dylib", modifiers = "+verbatim")]
    extern "C" {
        fn alcOpenDevice(name: *const i8) -> *mut c_void;
        fn alcCloseDevice(device: *mut c_void) -> i8;
        fn alcCreateContext(device: *mut c_void, attrs: *const i32) -> *mut c_void;
        fn alcMakeContextCurrent(ctx: *mut c_void) -> i8;
        fn alcDestroyContext(ctx: *mut c_void);
        fn alGenBuffers(count: i32, ids: *mut u32);
        fn alBufferData(id: u32, format: i32, data: *const c_void, size: i32, rate: i32);
        fn alGenSources(count: i32, ids: *mut u32);
        fn alSourcei(source: u32, param: i32, v: i32);
        fn alSourcef(source: u32, param: i32, v: f32);
        fn alSourcePlay(source: u32);
        fn alSourceStop(source: u32);
    }
    pub struct Device {
        device: *mut c_void,
        ctx: *mut c_void,
        sources: [u32; 35],
        impact: usize,
    }
    impl Device {
        pub fn new() -> Self {
            let mut s = Self {
                device: ptr::null_mut(),
                ctx: ptr::null_mut(),
                sources: [0; 35],
                impact: 0,
            };
            unsafe {
                s.device = alcOpenDevice(ptr::null());
                if s.device.is_null() {
                    eprintln!("Audio unavailable: OpenAL could not open the output device.");
                    return s;
                }
                s.ctx = alcCreateContext(s.device, ptr::null());
                if s.ctx.is_null() || alcMakeContextCurrent(s.ctx) == 0 {
                    return s;
                }
                let mut buffers = [0; 4];
                alGenBuffers(4, buffers.as_mut_ptr());
                for (data, id) in super::CLIPS.iter().zip(buffers) {
                    let mut clip = audrey::read::Reader::new(Cursor::new(*data))
                        .expect("embedded audio asset");
                    let info = clip.description();
                    let samples: Vec<i16> = clip
                        .samples()
                        .collect::<Result<_, _>>()
                        .expect("audio samples");
                    // Blender mixes these unpositioned effects into both stereo
                    // channels. A positional mono source would attenuate the center.
                    let samples = if info.channel_count() == 1 {
                        samples.into_iter().flat_map(|v| [v, v]).collect()
                    } else {
                        samples
                    };
                    alBufferData(
                        id,
                        0x1103, // AL_FORMAT_STEREO16
                        samples.as_ptr().cast(),
                        (samples.len() * 2) as i32,
                        info.sample_rate() as i32,
                    );
                }
                alGenSources(s.sources.len() as i32, s.sources.as_mut_ptr());
                for (i, id) in s.sources.iter().enumerate() {
                    alSourcei(*id, 0x1009, buffers[i.min(3)] as i32);
                    alSourcei(*id, 0x1007, (i < 3) as i32);
                    alSourcei(*id, 0x202, 1); // Listener-relative, unpositioned sound.
                }
            }
            s
        }
        pub fn set(&self, i: usize, gain: f32, rate: f32) {
            if self.sources[i] != 0 {
                unsafe {
                    // The seed-42 capture measures a common stereo mix gain for
                    // Blender's unpositioned effects. Keep music at unity.
                    let level = if i == 0 { gain } else { gain.min(1.) * 0.78 };
                    alSourcef(self.sources[i], 0x100a, level);
                    alSourcef(self.sources[i], 0x1003, rate.max(0.001));
                }
            }
        }
        pub fn play(&mut self, i: usize) {
            if self.sources[i] != 0 {
                unsafe { alSourcePlay(self.sources[i]) }
            }
        }
        pub fn stop(&self) {
            for &id in &self.sources {
                if id != 0 {
                    unsafe { alSourceStop(id) }
                }
            }
        }
        pub fn hit(&mut self, rate: f32) {
            let i = 3 + self.impact % 32;
            self.impact += 1;
            self.set(i, 1., rate);
            self.play(i);
        }
    }
    impl Drop for Device {
        fn drop(&mut self) {
            unsafe {
                if !self.ctx.is_null() {
                    alcMakeContextCurrent(ptr::null_mut());
                    alcDestroyContext(self.ctx);
                }
                if !self.device.is_null() {
                    alcCloseDevice(self.device);
                }
            }
        }
    }
}
#[cfg(target_arch = "wasm32")]
mod backend {
    extern "C" {
        fn inferno_clip(i: i32, p: *const u8, n: usize);
        fn inferno_mix(i: i32, gain: f32, rate: f32);
        fn inferno_play(i: i32);
        fn inferno_stop();
        fn inferno_hit(rate: f32);
    }
    pub struct Device;
    impl Device {
        pub fn new() -> Self {
            for (i, d) in super::CLIPS.iter().enumerate() {
                unsafe { inferno_clip(i as i32, d.as_ptr(), d.len()) }
            }
            Self
        }
        pub fn set(&self, i: usize, gain: f32, rate: f32) {
            unsafe { inferno_mix(i as i32, gain, rate) }
        }
        pub fn play(&mut self, i: usize) {
            unsafe { inferno_play(i as i32) }
        }
        pub fn hit(&mut self, rate: f32) {
            unsafe { inferno_hit(rate) }
        }
        pub fn stop(&self) {
            unsafe { inferno_stop() }
        }
    }
}
pub struct Audio {
    device: backend::Device,
    started: bool,
    boost: f32,
    pitch: f32,
    rng: u32,
}
impl Audio {
    pub fn new() -> Self {
        Self {
            device: backend::Device::new(),
            started: false,
            boost: 0.,
            pitch: 1.,
            rng: 42,
        }
    }
    pub fn tick(&mut self, g: &Game, s: &Settings, hit: bool) {
        let live = matches!(g.screen, Screen::Countdown | Screen::Flight | Screen::Crash);
        if !live {
            if g.screen == Screen::Pause && self.started {
                for i in 0..3 {
                    self.device.set(i, 0., 1.);
                }
            } else if self.started {
                self.device.stop();
                self.started = false;
            }
            return;
        }
        if !self.started {
            self.pitch = 1.;
            self.boost = 0.;
            for i in 0..3 {
                self.device.set(i, 0., 1.);
                self.device.play(i);
            }
            self.started = true;
        }
        if g.screen == Screen::Crash {
            self.pitch = (self.pitch * 0.95).max(0.001);
        }
        self.device
            .set(0, if s.music { 1. } else { 0. }, self.pitch);
        let speed = g.vel.length();
        if g.screen == Screen::Flight {
            self.boost = self.boost * 0.9 + 0.1 * (g.boosting as u8 as f32);
        }
        let enabled = s.sounds as u8 as f32;
        self.device.set(1, enabled * speed / 8., speed / 12. + 0.1);
        self.device
            .set(2, enabled * self.boost.sqrt() * 2., 3. - self.boost * 2.);
        if hit && s.sounds {
            self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
            self.device.hit(0.05 + self.rng as f32 / u32::MAX as f32);
        }
    }
}
