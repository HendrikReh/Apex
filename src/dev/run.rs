//! Decide once whether this run has a player store and which Drift a staged flight uses.

use super::{Dev, Deed};
use crate::{career::{Career, SYSTEMS}, galaxy::Harbour, settings::Settings};
use bevy::prelude::*;
use std::{path::{Path, PathBuf}, time::Duration};

#[derive(Resource)]
pub enum Run {
    Player(PathBuf),
    Scenario(u64),
    Screenshot(u64),
    Film(u64),
    Benchmark(u64),
}

impl Run {
    pub fn folder(&self) -> Option<&Path> {
        match self {
            Self::Player(folder) => Some(folder),
            _ => None,
        }
    }

    pub fn seed(&self, elapsed: Duration) -> u64 {
        match self {
            Self::Player(_) => 1984 + (elapsed.as_nanos() % 9973) as u64,
            Self::Scenario(s) | Self::Screenshot(s) | Self::Film(s) | Self::Benchmark(s) => *s,
        }
    }
}

fn seconds(value: &str) -> Option<f32> {
    value.parse::<f32>().ok().filter(|n| n.is_finite() && *n >= 0.0)
}

impl Dev {
    pub fn from_env() -> Result<(Run, Self, Settings), String> {
        Self::configure(|key| std::env::var_os(key).map(|s| s.to_string_lossy().into_owned()), || Career::folder(std::env::var_os("HOME")))
    }

    fn configure(var: impl Fn(&str) -> Option<String>, player_folder: impl FnOnce() -> Result<PathBuf, String>) -> Result<(Run, Self, Settings), String> {
        let view = var("APEX_VIEW");
        if let Some(name) = &view
            && (name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
        {
            return Err("Invalid APEX_VIEW".into());
        }
        let limit = match view.as_deref() {
            Some("ui-tour") => Harbour::ALL.len(),
            Some("ui-come") => crate::folk::VISITORS.len(),
            _ => SYSTEMS,
        };
        let system = var("APEX_SYSTEM").map(|s| s.parse().ok().filter(|n| *n < limit).ok_or("Invalid APEX_SYSTEM")).transpose()?;
        let seed = var("APEX_SEED").map(|s| s.parse::<u64>().map_err(|_| "Invalid APEX_SEED")).transpose()?;
        let shots = var("APEX_SHOTS").map(|s| s.split(',').map(|v| seconds(v).ok_or("Invalid APEX_SHOTS")).collect::<Result<Vec<_>, _>>()).transpose()?.unwrap_or_default();
        if shots.windows(2).any(|w| w[0] >= w[1]) {
            return Err("APEX_SHOTS times must increase".into());
        }
        let film = var("APEX_FILM").map(|s| {
            let pair = s.split_once(',').and_then(|(a, b)| Some((seconds(a)?, seconds(b)?)));
            pair.filter(|(a, b)| a < b && shots.is_empty()).ok_or("APEX_FILM needs increasing times and no APEX_SHOTS")
        }).transpose()?;
        let size = var("APEX_SIZE").map(|s| {
            let pair = s.split_once('x').and_then(|(x, y)| Some(UVec2::new(x.parse().ok()?, y.parse().ok()?)));
            pair.filter(|v| v.min_element() >= 16 && v.max_element() <= 8192).ok_or("Invalid APEX_SIZE")
        }).transpose()?;
        let scale = var("APEX_SCALE");
        let fixed = match scale.as_deref() {
            Some("auto") => None,
            Some(s) => Some(seconds(s).filter(|v| *v > 0.0 && *v <= 1.0).ok_or("Invalid APEX_SCALE")?),
            None => (!shots.is_empty() || film.is_some()).then_some(1.0),
        };
        let check = match var("APEX_VERIFY").as_deref() {
            None => None,
            Some("1") if shots.len() == 1 => Some(Scenario::new(view.as_deref())?),
            _ => return Err("APEX_VERIFY=1 needs one APEX_SHOTS deadline".into()),
        };
        let pad = var("APEX_PAD").is_some();
        let meter = var("APEX_METER");
        let settings = var("APEX_SETTINGS");
        let drift = seed.unwrap_or(1984);
        let run = if film.is_some() {
            Run::Film(drift)
        } else if check.is_some() {
            Run::Scenario(drift)
        } else if meter.is_some() {
            Run::Benchmark(drift)
        } else if !shots.is_empty() {
            Run::Screenshot(drift)
        } else if view.is_some() || system.is_some() || pad || settings.is_some() || seed.is_some() || size.is_some() || scale.is_some() {
            Run::Scenario(drift)
        } else {
            Run::Player(player_folder()?)
        };
        let settings = match (run.folder(), settings) {
            (Some(folder), _) => Settings::load(folder),
            (_, Some(json)) => serde_json::from_str::<Settings>(&json).map_err(|e| format!("Invalid APEX_SETTINGS: {e}"))?.checked(),
            _ => Settings::default(),
        };
        let dev = Self { shots, film, view, system, pad, meter, check, fixed, size: size.unwrap_or(UVec2::new(1920, 1080)), ..default() };
        Ok((run, dev, settings))
    }
}

/// Each reader sees the same deeds. A purchase before launch cannot satisfy the sale after berthing.
pub(super) enum Scenario {
    Lessons,
    Flight(&'static [Deed]),
}

impl Scenario {
    fn new(view: Option<&str>) -> Result<Self, String> {
        use Deed::*;
        match view {
            Some("ui-learn" | "ui-pad" | "ui-keys") => Ok(Self::Lessons),
            Some("ui-tour") => Ok(Self::Flight(&[Launched, Jumped, Berthed, Traded])),
            Some("ui-wreck") => Ok(Self::Flight(&[Jumped, Scooped])),
            _ => Err("APEX_VERIFY supports ui-learn, ui-pad, ui-keys, ui-tour and ui-wreck".into()),
        }
    }

    pub(super) fn observe(&mut self, deed: Deed) {
        if let Self::Flight(remaining) = self && remaining.first() == Some(&deed) {
            *remaining = &remaining[1..];
        }
    }

    pub(super) fn result(&self, passed: bool) -> Result<(), String> {
        match self {
            Self::Lessons if !passed => Err("lessons incomplete".into()),
            Self::Flight([next, ..]) => Err(format!("waiting for {next:?}")),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galaxy::Galaxy;

    fn staged(values: &[(&str, &str)]) -> Result<(Run, Dev, Settings), String> {
        Dev::configure(|key| values.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string()), || panic!("requested a player folder"))
    }

    #[test]
    fn only_a_player_opens_the_store_and_uses_the_clock() {
        let scratch = std::env::temp_dir().join(format!("apex-mode-{}", std::process::id()));
        let (run, _, _) = Dev::configure(|_| None, || Ok(scratch.clone())).unwrap();
        assert_eq!(run.folder(), Some(scratch.as_path()));
        assert_ne!(run.seed(Duration::ZERO), run.seed(Duration::from_nanos(1)));
        for pair in [
            ("APEX_VIEW", "ui-tour"), ("APEX_SHOTS", "1,3"), ("APEX_FILM", "2,7"), ("APEX_METER", "free"),
            ("APEX_PAD", "1"), ("APEX_SETTINGS", "{}"), ("APEX_SCALE", "auto"), ("APEX_SIZE", "1280x720"), ("APEX_SYSTEM", "8"),
        ] {
            let (run, _, _) = staged(&[pair]).unwrap();
            assert!(run.folder().is_none());
            assert_eq!(run.seed(Duration::from_secs(17)), 1984);
        }
    }

    #[test]
    fn careers_need_a_proper_home() {
        for home in [None, Some(""), Some("scratch"), Some("./scratch")] {
            assert!(Dev::configure(|_| None, || Career::folder(home.map(Into::into))).is_err(), "{home:?}");
        }
        assert_eq!(Career::folder(Some("/scratch".into())).unwrap(), Path::new("/scratch/Library/Application Support/Apex"));
    }

    #[test]
    fn staged_flights_repeat_the_requested_drift() {
        let (run, dev, _) = staged(&[("APEX_VIEW", "ui-bribe"), ("APEX_SEED", "37")]).unwrap();
        assert!(!dev.active());
        for elapsed in [Duration::ZERO, Duration::from_secs(42)] {
            assert_eq!(run.seed(elapsed), 37);
        }
        for seed in [1984, 37, 0, u64::MAX] {
            let galaxy = Galaxy::new(seed, SYSTEMS);
            let stop = super::super::bribe_system(&galaxy).unwrap();
            let order = galaxy.systems[stop].order;
            assert!(order > 0.45 && order < 0.75);
        }
    }

    #[test]
    fn staged_salvage_requires_real_cargo_after_the_jump() {
        for seed in [1984, 37, 0, u64::MAX] {
            let drift = crate::scene::Drift(Galaxy::new(seed, SYSTEMS));
            let mut pilot = Career::new(seed);
            let (from, to) = super::super::salvage_route(&pilot, &drift).unwrap();
            pilot.system = from;
            pilot.jump(pilot.can_jump(&drift.0, to).unwrap());
            let mut arrival = crate::play::fresh_traffic(&pilot, &drift, false);
            let (_, count) = crate::adrift::salvage(&drift.0.systems[to], &mut arrival.loot_rng).unwrap();
            assert!(count > 0);
        }
    }

    #[test]
    fn invalid_options_never_fall_back_to_play() {
        for pair in [
            ("APEX_SHOTS", "oops"), ("APEX_SHOTS", "1,NaN"), ("APEX_SHOTS", "4,3"), ("APEX_SHOTS", "-2"),
            ("APEX_VIEW", "../outside"), ("APEX_SEED", "x"), ("APEX_FILM", "4,1"), ("APEX_VERIFY", "1"),
            ("APEX_SYSTEM", "240"), ("APEX_SIZE", "0x0"), ("APEX_SCALE", "inf"), ("APEX_SETTINGS", "bad"),
        ] {
            assert!(staged(&[pair]).is_err(), "{pair:?}");
        }
        assert!(staged(&[("APEX_SHOTS", "1"), ("APEX_FILM", "1,2")]).is_err());
        assert!(staged(&[("APEX_VIEW", "ui-tour"), ("APEX_SYSTEM", "7")]).is_err());
    }

    #[test]
    fn a_picture_does_not_require_a_complete_flight() {
        let mut args = vec![("APEX_VIEW", "ui-tour"), ("APEX_SHOTS", "3")];
        assert!(staged(&args).unwrap().1.check.is_none());
        args.push(("APEX_VERIFY", "1"));
        assert!(staged(&args).unwrap().1.check.is_some());
        args[1].1 = "2,3";
        assert!(staged(&args).is_err());
    }

    #[test]
    fn slow_screenshots_finish_before_exit_and_stuck_ones_fail() {
        use super::super::{Screenshot, shots};
        for stuck in [false, true] {
            let mut app = App::new();
            app.insert_resource(Dev { capture_deadline: Some(30.0), ..default() })
                .insert_resource(Run::Screenshot(1))
                .init_resource::<Time<Real>>()
                .init_resource::<bevy::diagnostic::DiagnosticsStore>()
                .init_resource::<crate::tutor::Tutor>()
                .add_message::<Deed>()
                .add_systems(Update, shots);
            let request = app.world_mut().spawn(Screenshot::primary_window()).id();
            app.world_mut().resource_mut::<Time<Real>>().advance_by(Duration::from_secs(3));
            app.update();
            assert!(app.should_exit().is_none());
            if stuck {
                app.world_mut().resource_mut::<Time<Real>>().advance_by(Duration::from_secs(28));
            } else {
                app.world_mut().despawn(request);
            }
            app.update();
            assert_eq!(app.should_exit().unwrap().is_error(), stuck);
        }
    }

    #[test]
    fn an_early_trade_or_scoop_cannot_finish_the_scenario() {
        use Deed::*;
        let mut tour = Scenario::new(Some("ui-tour")).unwrap();
        for deed in [Traded, Launched, Berthed, Jumped, Traded, Berthed] {
            tour.observe(deed);
        }
        assert!(tour.result(true).is_err());
        tour.observe(Traded);
        assert!(tour.result(false).is_ok());
        let mut wreck = Scenario::new(Some("ui-wreck")).unwrap();
        wreck.observe(Scooped);
        wreck.observe(Jumped);
        assert!(wreck.result(false).is_err());
        wreck.observe(Scooped);
        assert!(wreck.result(false).is_ok());
        for view in ["ui-learn", "ui-pad", "ui-keys"] {
            let lessons = Scenario::new(Some(view)).unwrap();
            assert!(lessons.result(false).is_err());
            assert!(lessons.result(true).is_ok());
        }
    }
}
