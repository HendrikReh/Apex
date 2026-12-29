//! What you hear: effects placed in space, engine and station beds, and music that follows the danger.
//! Every file comes from tools/build_audio.py, the lines of the ship's computer from tools/make_voice.py.

use bevy::{
    audio::{PlaybackMode, SpatialScale, Volume},
    platform::collections::HashMap,
    prelude::*,
};

use crate::{
    flight::{Mind, Stick},
    folk::{Side, enemies},
    play::{Course, Cue, Leap, Player, Screen, Traffic},
    scene::MainCamera,
    settings::Settings,
};

const EFFECTS: [&str; 17] =
    ["fire", "hit", "shield", "boom", "hurt", "scoop", "charge", "leap", "arrive", "clamp", "launch", "deny", "coin", "click", "alarm", "engine", "station"];
/// More than this at once is mud, not a battle.
const VOICES: usize = 28;

/// Test runs go through all the motions without making a noise.
#[derive(Resource)]
struct Quiet(bool);

#[derive(Resource)]
struct Bank {
    effects: HashMap<&'static str, Handle<AudioSource>>,
    tunes: HashMap<Piece, Handle<AudioSource>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Piece {
    Title,
    Drift,
    Berth,
    Fight,
}

#[derive(Component)]
struct Voice;
#[derive(Component)]
struct Tune(Piece, f32);
#[derive(Component)]
enum Bed {
    Engine,
    Station,
}

pub struct SoundPlugin;
impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load).add_systems(PostStartup, listen).add_systems(Update, (cues, beds, music));
    }
}

fn load(mut commands: Commands, server: Res<AssetServer>, dev: Res<crate::dev::Dev>) {
    let file = |name: &str| server.load(format!("audio/{name}.ogg"));
    let effects: HashMap<_, _> = EFFECTS.into_iter().map(|n| (n, file(n))).collect();
    for (bed, name) in [(Bed::Engine, "engine"), (Bed::Station, "station")] {
        commands.spawn((bed, AudioPlayer(effects[name].clone()), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::SILENT, ..default() }));
    }
    let tunes = [(Piece::Title, "music_title"), (Piece::Drift, "music_drift"), (Piece::Berth, "music_berth"), (Piece::Fight, "music_fight")];
    commands.insert_resource(Bank { effects, tunes: tunes.into_iter().map(|(p, n)| (p, file(n))).collect() });
    commands.insert_resource(Quiet(dev.active()));
}

fn listen(mut commands: Commands, camera: Single<Entity, With<MainCamera>>) {
    // Scaled down below, so the ears are far apart in metres to leave a usable stereo width.
    commands.entity(*camera).insert(SpatialListener::new(14.0));
}

/// File, loudness, where it is, and how many metres away it is still at full volume.
fn recipe(cue: &Cue) -> (&'static str, f32, Option<(Vec3, f32)>) {
    match *cue {
        Cue::Fire(at) => ("fire", 0.34, Some((at, 70.0))),
        Cue::Hit(at) => ("hit", 0.50, Some((at, 130.0))),
        Cue::ShieldHit(at) => ("shield", 0.45, Some((at, 130.0))),
        Cue::Boom(at) => ("boom", 0.80, Some((at, 380.0))),
        Cue::Hurt => ("hurt", 0.50, None),
        Cue::Scoop => ("scoop", 0.50, None),
        Cue::Charge => ("charge", 0.50, None),
        Cue::Leap => ("leap", 0.42, None),
        Cue::Arrive => ("arrive", 0.55, None),
        Cue::Clamp => ("clamp", 0.60, None),
        Cue::Launch => ("launch", 0.45, None),
        Cue::Deny => ("deny", 0.40, None),
        Cue::Coin => ("coin", 0.45, None),
        Cue::Click => ("click", 0.45, None),
        Cue::Alarm => ("alarm", 0.38, None),
    }
}

fn cues(mut heard: MessageReader<Cue>, bank: Res<Bank>, mix: Res<Settings>, quiet: Res<Quiet>, playing: Query<(), With<Voice>>, mut commands: Commands, mut turn: Local<u32>) {
    let mut room = VOICES.saturating_sub(playing.iter().len());
    let mut last: Option<&str> = None;
    for cue in heard.read() {
        let (name, gain, place) = recipe(cue);
        // Buying five crates is one sound, not five on top of each other.
        if mix.effects_volume == 0 || room == 0 || (place.is_none() && last == Some(name)) {
            continue;
        }
        last = Some(name);
        room -= 1;
        *turn = turn.wrapping_add(1);
        // Never quite the same twice. Interface sounds stay as they are.
        let vary = if place.is_some() { 1.0 + ((*turn as f32 * 2.399).sin()) * 0.09 } else { 1.0 };
        let settings = PlaybackSettings { volume: Volume::Linear(if quiet.0 { 0.0 } else { gain * mix.effects_gain() }), speed: vary, ..PlaybackSettings::DESPAWN };
        let mut voice = commands.spawn((Voice, AudioPlayer(bank.effects[name].clone())));
        match place {
            Some((at, near)) => voice.insert((settings.with_spatial(true).with_spatial_scale(SpatialScale::new(1.0 / near)), Transform::from_translation(at))),
            None => voice.insert(settings),
        };
    }
}

/// The drive follows the throttle. The station hums while you are clamped to it.
fn beds(
    time: Res<Time<Real>>,
    paused: Res<Time<Virtual>>,
    mix: Res<Settings>,
    quiet: Res<Quiet>,
    screen: Res<State<Screen>>,
    course: Res<Course>,
    player: Query<&Stick, With<Player>>,
    mut beds: Query<(&Bed, &mut AudioSink)>,
    mut now: Local<[f32; 3]>,
) {
    let calm = quiet.0 || paused.is_paused();
    let (drive, pitch) = match player.single() {
        _ if matches!(course.leap, Leap::Tunnel(_)) => (0.10, 1.5),
        Ok(s) if s.boost => (0.62, 1.42),
        Ok(s) if s.drift => (0.10, 0.75),
        Ok(s) => (0.14 + 0.30 * s.throttle, 0.78 + 0.42 * s.throttle),
        Err(_) => (0.0, 0.8),
    };
    let hum = if *screen.get() == Screen::Docked { 0.42 } else { 0.0 };
    let want = [if calm { 0.0 } else { drive }, pitch, if calm { 0.0 } else { hum }];
    let step = 1.0 - (-5.0 * time.delta_secs()).exp();
    for i in 0..3 {
        now[i] += (want[i] - now[i]) * step;
    }
    for (bed, mut sink) in &mut beds {
        match bed {
            Bed::Engine => {
                sink.set_volume(Volume::Linear(now[0] * mix.effects_gain()));
                sink.set_speed(now[1].max(0.3));
            }
            Bed::Station => sink.set_volume(Volume::Linear(now[2] * mix.effects_gain())),
        }
    }
}

/// One piece fades out while the next fades in.
#[allow(clippy::too_many_arguments)]
fn music(
    time: Res<Time<Real>>,
    mix: Res<Settings>,
    quiet: Res<Quiet>,
    bank: Res<Bank>,
    screen: Res<State<Screen>>,
    traffic: Option<Res<Traffic>>,
    player: Query<&Transform, With<Player>>,
    // A practice drone has no mind, and is no danger.
    ships: Query<(&Transform, &Side), With<Mind>>,
    mut tunes: Query<(Entity, &mut Tune, Option<&mut AudioSink>)>,
    mut commands: Commands,
    mut danger: Local<f32>,
) {
    let dt = time.delta_secs().min(0.1);
    *danger -= dt;
    if let Ok(me) = player.single() {
        let quarrel = traffic.as_ref().map(|t| t.quarrel()).unwrap_or_default();
        let hunted = |s: &Side| enemies(*s, Side::Player, quarrel);
        if ships.iter().any(|(t, s)| hunted(s) && t.translation.distance(me.translation) < 2200.0) {
            // Holds on for a while, so the music does not flap with every pass.
            *danger = 7.0;
        }
    }
    let want = match screen.get() {
        Screen::Title | Screen::Over => Piece::Title,
        Screen::Docked => Piece::Berth,
        Screen::Flight if *danger > 0.0 => Piece::Fight,
        Screen::Flight => Piece::Drift,
    };
    let mut found = false;
    for (e, mut tune, sink) in &mut tunes {
        let on = tune.0 == want && mix.music_volume > 0;
        found |= on;
        // Trouble arrives faster than it leaves.
        let pace = if want == Piece::Fight { 0.9 } else { 0.35 };
        tune.1 = (tune.1 + if on { pace } else { -pace } * dt).clamp(0.0, 1.0);
        if !on && tune.1 == 0.0 {
            commands.entity(e).despawn();
        } else if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(if quiet.0 { 0.0 } else { (tune.1 * std::f32::consts::FRAC_PI_2).sin() * 0.50 * mix.music_gain() }));
        }
    }
    if !found && mix.music_volume > 0 {
        info!("music: {want:?}");
        commands.spawn((Tune(want, 0.0), AudioPlayer(bank.tunes[&want].clone()), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::SILENT, ..default() }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn audio(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/audio/{name}.ogg"))
    }

    #[test]
    fn every_sound_is_there() {
        for name in EFFECTS.into_iter().chain(["music_title", "music_drift", "music_berth", "music_fight"]) {
            assert!(audio(name).is_file(), "{name}.ogg is missing, run tools/build_audio.py");
        }
        for cue in [Cue::Fire(Vec3::ZERO), Cue::Hit(Vec3::ZERO), Cue::ShieldHit(Vec3::ZERO), Cue::Boom(Vec3::ZERO), Cue::Hurt, Cue::Scoop, Cue::Charge, Cue::Leap, Cue::Arrive, Cue::Clamp, Cue::Launch, Cue::Deny, Cue::Coin, Cue::Click, Cue::Alarm] {
            assert!(EFFECTS.contains(&recipe(&cue).0));
        }
    }

    /// The script knows the lines. Both voices have to say all of them, and nothing that was dropped.
    #[test]
    fn both_voices_know_every_line() {
        let script = include_str!("../tools/make_voice.py");
        let list = script.split_once("\nLINES = {\n").unwrap().1.split_once("\n}\n").unwrap().0;
        let mut lines: Vec<_> = list.lines().map(|l| l.trim().trim_start_matches('"').split_once("\": (").unwrap().0.to_string()).collect();
        lines.sort();
        assert!(lines.len() > 20);
        for voice in ["twins", "many"] {
            let folder = audio(voice).with_file_name("voice").join(voice);
            let mut said: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "ogg")).collect();
            for file in &said {
                let sound = AudioSource { bytes: std::fs::read(file).unwrap().into() };
                assert!(bevy::audio::Decodable::decoder(&sound).count() > 44_100, "{file:?} is too short");
            }
            said.sort();
            let said: Vec<_> = said.iter().map(|f| f.file_stem().unwrap().to_str().unwrap().to_string()).collect();
            assert_eq!(said, lines, "run tools/make_voice.py {voice}");
        }
    }
}
