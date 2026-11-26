#[derive(Clone, Copy)]
pub(crate) enum Haze {
    Off,
    Low,
    Medium,
    High,
}

impl Haze {
    pub(crate) fn next(self) -> Self {
        match self {
            Self::Off => Self::Low,
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Off,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
        }
    }

    pub(crate) fn scattering(self) -> f32 {
        match self {
            Self::Off => 0.0,
            Self::Low => 0.005,
            Self::Medium => 0.012,
            Self::High => 0.025,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Settings {
    pub(crate) music: bool,
    pub(crate) sounds: bool,
    pub(crate) fx: bool,
    pub(crate) shading: bool,
    pub(crate) haze: Haze,
    pub(crate) invert: bool,
    pub(crate) sx: u8,
    pub(crate) sy: u8,
    pub(crate) best: u32,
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
    pub(crate) fn load() -> Self {
        #[cfg(target_arch = "wasm32")]
        let v: Vec<i32> = (0..9).map(|i| unsafe { inferno_read(i) }).collect();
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
            haze: match read(8, 2) {
                0 => Haze::Off,
                1 => Haze::Low,
                3 => Haze::High,
                _ => Haze::Medium,
            },
            invert: read(4, 0) > 0,
            sx: read(5, 50).clamp(5, 100) as u8,
            sy: read(6, 50).clamp(5, 100) as u8,
            best: read(7, 0) as u32,
        }
    }
    pub(crate) fn save(&self) {
        let v = [
            self.music as i32,
            self.sounds as i32,
            self.fx as i32,
            self.shading as i32,
            self.invert as i32,
            self.sx as i32,
            self.sy as i32,
            self.best as i32,
            self.haze as i32,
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
