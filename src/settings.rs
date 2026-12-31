//! Display, sound and controls are shared. The saved difficulty seeds the next pilot.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{io, path::Path};

/// Displays people have on or next to a Mac, by size, with their own number of pixels.
pub const DISPLAYS: [(&str, u32, u32); 8] = [
    ("14″ MacBook Pro", 3024, 1964),
    ("15″ MacBook Air", 2880, 1864),
    ("16″ MacBook Pro", 3456, 2234),
    ("24″ iMac", 4480, 2520),
    ("27″ Studio Display", 5120, 2880),
    ("32″ Pro Display", 6016, 3384),
    ("34″ ultrawide", 3440, 1440),
    ("38″ ultrawide", 3840, 1600),
];

pub const LOUDEST: u8 = 10;
pub const SWIFTEST: u8 = 10;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Easy,
    #[default]
    Normal,
    Hard,
}

/// What a level of difficulty does. Prices, pay and ranks are the same on all of them.
pub struct Rules {
    /// Share of a hit that reaches the player's ship.
    pub harm: f32,
    /// How many raiders come at once, against normal.
    pub raiders: f32,
    /// How long they stay away in between.
    pub peace: f32,
    /// Added to how well they fly and aim, which runs from 0 to 1.
    pub skill: f32,
}

impl Level {
    pub const ALL: [Self; 3] = [Self::Easy, Self::Normal, Self::Hard];

    pub fn name(self) -> &'static str {
        match self {
            Self::Easy => "Easy",
            Self::Normal => "Normal",
            Self::Hard => "Hard",
        }
    }
    pub fn describe(self) -> &'static str {
        match self {
            Self::Easy => "Raiders come less often and in smaller groups, aim worse, and their hits do about half the damage.",
            Self::Normal => "Quiet systems stay quiet. Lawless ones do not, and raiders get better as your name gets around.",
            Self::Hard => "More raiders, more often. They aim better and hit almost half as hard again.",
        }
    }
    pub fn rules(self) -> Rules {
        match self {
            Self::Easy => Rules { harm: 0.55, raiders: 0.6, peace: 1.6, skill: -0.15 },
            Self::Normal => Rules { harm: 1.0, raiders: 1.0, peace: 1.0, skill: 0.0 },
            Self::Hard => Rules { harm: 1.45, raiders: 1.4, peace: 0.65, skill: 0.2 },
        }
    }
}

/// Who speaks for the ship's computer.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    Off,
    #[default]
    Twins,
    Many,
}

impl Speaker {
    pub const ALL: [Self; 3] = [Self::Off, Self::Twins, Self::Many];

    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Twins => "The Twins",
            Self::Many => "The Many",
        }
    }
    pub fn describe(self) -> &'static str {
        match self {
            Self::Off => "The ship keeps quiet. Everything that matters is on the display as well.",
            Self::Twins => "Two girls who always say the same thing. They are calm about it, whatever it is.",
            Self::Many => "One ship, several voices. They say “we” and mean you too.",
        }
    }
}

#[derive(Resource, Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub full_screen: bool,
    /// Shape and size of the picture. None takes those of the window.
    pub resolution: Option<UVec2>,
    /// Draw all of it even if that takes long. Otherwise the picture is drawn smaller to stay smooth.
    pub every_pixel: bool,
    pub frame_rate: bool,
    pub shake: bool,
    pub effects_volume: u8,
    pub music_volume: u8,
    pub speaker: Speaker,
    pub speaker_volume: u8,
    pub mouse_speed: u8,
    pub stick_speed: u8,
    /// Vibration and stiff triggers.
    pub rumble: bool,
    pub flipped: bool,
    pub level: Level,
}

impl Default for Settings {
    fn default() -> Self {
        Self { full_screen: false, resolution: None, every_pixel: false, frame_rate: false, shake: true, effects_volume: 8, music_volume: 8, speaker: Speaker::Twins, speaker_volume: 8, mouse_speed: 5, stick_speed: 5, rumble: true, flipped: false, level: Level::Normal }
    }
}

/// One change, as a button makes it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Set {
    FullScreen(bool),
    Resolution(Option<UVec2>),
    EveryPixel(bool),
    FrameRate(bool),
    Shake(bool),
    Effects(u8),
    Music(u8),
    Speaker(Speaker),
    SpeakerVolume(u8),
    MouseSpeed(u8),
    StickSpeed(u8),
    Rumble(bool),
    Flipped(bool),
    Level(Level),
}

impl Set {
    /// Both change the same thing.
    pub fn kin(self, other: Self) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
    /// One of a row from little to much.
    pub fn steps(self) -> bool {
        matches!(self, Self::Effects(_) | Self::Music(_) | Self::SpeakerVolume(_) | Self::MouseSpeed(_) | Self::StickSpeed(_))
    }
}

impl Settings {
    /// This is how it is already.
    pub fn has(&self, change: Set) -> bool {
        let mut after = self.clone();
        after.apply(change);
        after == *self
    }

    pub fn apply(&mut self, change: Set) {
        match change {
            Set::FullScreen(v) => self.full_screen = v,
            Set::Resolution(v) => self.resolution = v,
            Set::EveryPixel(v) => self.every_pixel = v,
            Set::FrameRate(v) => self.frame_rate = v,
            Set::Shake(v) => self.shake = v,
            Set::Effects(v) => self.effects_volume = v,
            Set::Music(v) => self.music_volume = v,
            Set::Speaker(v) => self.speaker = v,
            Set::SpeakerVolume(v) => self.speaker_volume = v,
            Set::MouseSpeed(v) => self.mouse_speed = v,
            Set::StickSpeed(v) => self.stick_speed = v,
            Set::Rumble(v) => self.rumble = v,
            Set::Flipped(v) => self.flipped = v,
            Set::Level(v) => self.level = v,
        }
    }

    pub fn load(folder: &Path) -> Self {
        let read: Option<Self> = crate::career::disk::read(&folder.join("settings.json"), 64 * 1024).ok().and_then(|b| serde_json::from_slice(&b).ok());
        read.unwrap_or_default().checked()
    }

    pub fn checked(mut self) -> Self {
        // The file can be edited by hand. Nothing in it may keep the game from starting.
        self.effects_volume = self.effects_volume.min(LOUDEST);
        self.music_volume = self.music_volume.min(LOUDEST);
        // Silence is a voice of its own.
        self.speaker_volume = self.speaker_volume.clamp(1, LOUDEST);
        self.mouse_speed = self.mouse_speed.clamp(1, SWIFTEST);
        self.stick_speed = self.stick_speed.clamp(1, SWIFTEST);
        self.resolution = self.resolution.filter(|r| r.x >= 640 && r.y >= 360 && r.x <= 8192 && r.y <= 8192);
        self
    }
    pub fn save(&self, folder: &Path) -> io::Result<()> {
        let _guard = crate::career::store::lock(folder)?;
        crate::career::store::replace(folder, "settings.json", &serde_json::to_vec_pretty(self)?)
    }

    /// For a bug report: whatever changes how the game draws or plays.
    pub fn describe(&self) -> String {
        let size = self.resolution.map_or("automatic resolution".into(), |r| format!("{} × {}", r.x, r.y));
        format!("{}, {size}, {}, {} difficulty", if self.full_screen { "full screen" } else { "window" }, if self.every_pixel { "every pixel" } else { "kept smooth" }, self.level.name().to_lowercase())
    }

    pub fn effects_gain(&self) -> f32 {
        gain(self.effects_volume)
    }
    pub fn music_gain(&self) -> f32 {
        gain(self.music_volume)
    }
    pub fn speaker_gain(&self) -> f32 {
        gain(self.speaker_volume)
    }
    /// How far the nose follows the mouse, sideways and up and down.
    pub fn mouse(&self) -> Vec2 {
        let pace = 0.0022 * 1.25_f32.powi(self.mouse_speed as i32 - 5);
        Vec2::new(pace, pace * self.up())
    }
    /// Which way the nose goes on "up": 1 is up, -1 down.
    pub fn up(&self) -> f32 {
        if self.flipped { -1.0 } else { 1.0 }
    }
}

/// Ears count in ratios: half way up should sound half as loud, not hardly any quieter.
fn gain(volume: u8) -> f32 {
    (volume as f32 / LOUDEST as f32).powf(1.7)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("apex-{name}-{}", std::process::id()))
    }

    #[test]
    fn every_setting_survives_a_restart() {
        let dir = folder("settings");
        let mut s = Settings::default();
        for change in [Set::FullScreen(true), Set::Resolution(Some(UVec2::new(3840, 1600))), Set::EveryPixel(true), Set::FrameRate(true), Set::Shake(false), Set::Effects(3), Set::Music(0), Set::Speaker(Speaker::Many), Set::SpeakerVolume(4), Set::MouseSpeed(9), Set::StickSpeed(2), Set::Rumble(false), Set::Flipped(true), Set::Level(Level::Hard)] {
            let before = s.clone();
            s.apply(change);
            assert_ne!(before, s, "{change:?} changes nothing");
            assert!(s.has(change) && !before.has(change) && change.kin(change));
        }
        s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), s);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn old_odd_and_damaged_files_do_no_harm() {
        let dir = folder("odd");
        std::fs::create_dir_all(&dir).unwrap();
        let read = |text: &str| {
            std::fs::write(dir.join("settings.json"), text).unwrap();
            Settings::load(&dir)
        };
        assert_eq!(read("{"), Settings::default());
        assert_eq!(read(r#"{"sound": true, "music": false}"#), Settings::default());
        let wild = read(r#"{"effects_volume": 200, "speaker_volume": 0, "mouse_speed": 0, "resolution": [1, 99999]}"#);
        assert_eq!((wild.effects_volume, wild.speaker_volume, wild.mouse_speed, wild.resolution), (LOUDEST, 1, 1, None));
        // From before the ship could speak.
        let old = read(r#"{"effects_volume": 3, "music_volume": 0, "level": "hard"}"#);
        assert_eq!((old.effects_volume, old.music_volume, old.level, old.speaker), (3, 0, Level::Hard, Speaker::Twins));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn settings_neither_follow_a_link_nor_grow_without_end() {
        crate::career::scratch(|dir| {
            let (path, other) = (dir.join("settings.json"), dir.join("other.json"));
            let hard = r#"{"level": "hard"}"#;
            std::fs::write(&other, hard).unwrap();
            std::os::unix::fs::symlink(&other, &path).unwrap();
            assert_eq!(Settings::load(dir), Settings::default());
            // Saving replaces the link, not what it leads to.
            Settings { flipped: true, ..default() }.save(dir).unwrap();
            assert!(Settings::load(dir).flipped);
            assert_eq!(std::fs::read_to_string(&other).unwrap(), hard);
            std::fs::write(&path, format!("{hard}{}", " ".repeat(64 * 1024))).unwrap();
            assert_eq!(Settings::load(dir), Settings::default());
        });
    }

    #[test]
    fn a_report_names_what_is_set() {
        assert_eq!(Settings::default().describe(), "window, automatic resolution, kept smooth, normal difficulty");
        let s = Settings { full_screen: true, resolution: Some(UVec2::new(3840, 1600)), every_pixel: true, level: Level::Hard, ..default() };
        assert_eq!(s.describe(), "full screen, 3840 × 1600, every pixel, hard difficulty");
    }

    #[test]
    fn harder_is_harder_in_every_way() {
        for pair in Level::ALL.windows(2) {
            let (a, b) = (pair[0].rules(), pair[1].rules());
            assert!(a.harm < b.harm && a.raiders < b.raiders && a.peace > b.peace && a.skill < b.skill);
        }
    }

    #[test]
    fn volume_and_mouse_run_from_little_to_much() {
        assert_eq!((gain(0), gain(LOUDEST)), (0.0, 1.0));
        assert!((1..=LOUDEST).all(|v| gain(v) > gain(v - 1)));
        assert_eq!(Settings::default().mouse(), Vec2::splat(0.0022));
        assert!(Settings { flipped: true, ..default() }.mouse().y < 0.0);
    }
}
