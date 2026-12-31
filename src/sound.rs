//! What you hear: effects placed in space, engine and station beds, and music that follows the danger.
//! Every file comes from tools/build_audio.py, the lines of the ship's computer from tools/make_voice.py.

use bevy::{
    audio::{PlaybackMode, SpatialScale, Volume},
    platform::collections::HashMap,
    prelude::*,
};

use crate::{
    flight::{Berth, Mind, Motion, Stick},
    folk::{Side, enemies},
    combat::Ship,
    play::{Course, Cue, Hands, Leap, Life, Player, Screen, Traffic, gauges},
    scene::{Drift, MainCamera},
    settings::{Settings, Speaker},
    voice::{Computer, LINES, Line, Watch},
    warn::warnings,
};

const EFFECTS: [&str; 17] =
    ["fire", "hit", "shield", "boom", "hurt", "scoop", "charge", "leap", "arrive", "clamp", "launch", "deny", "coin", "click", "alarm", "engine", "station"];
/// More than this at once is mud, not a battle.
const VOICES: usize = 28;
const VOICES_OF_THE_SHIP: [(Speaker, &str); 2] = [(Speaker::Twins, "twins"), (Speaker::Many, "many")];
/// What is left of the music while the computer speaks.
const BACK: f32 = 0.45;

/// Test runs go through all the motions without making a noise.
#[derive(Resource)]
struct Quiet(bool);

#[derive(Resource)]
struct Bank {
    effects: HashMap<&'static str, Handle<AudioSource>>,
    tunes: HashMap<Piece, Handle<AudioSource>>,
    lines: HashMap<(Speaker, Line), Handle<AudioSource>>,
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
/// A line of the ship's computer.
#[derive(Component)]
struct Spoken {
    /// Asked for in the settings, so it is heard although the clock stands still.
    sample: bool,
    /// Runs out when something else is more important. A line that just stops would click.
    fade: Option<f32>,
    /// A menu stopped the clock in the middle of it.
    held: bool,
    age: f32,
}

impl Spoken {
    /// The recordings last five seconds at most. Without a loudspeaker they would never end.
    fn sounds(&self) -> bool {
        self.fade.is_none() && self.age < 8.0
    }
}
#[derive(Component)]
enum Bed {
    Engine,
    Station,
}

pub struct SoundPlugin;
impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Computer>().add_systems(Startup, load).add_systems(PostStartup, listen).add_systems(Update, (cues, beds, (notice, speak, music).chain()).in_set(crate::play::clock::Present));
    }
}

fn load(mut commands: Commands, server: Res<AssetServer>, dev: Res<crate::dev::Dev>) {
    let file = |name: &str| server.load(format!("audio/{name}.ogg"));
    let effects: HashMap<_, _> = EFFECTS.into_iter().map(|n| (n, file(n))).collect();
    for (bed, name) in [(Bed::Engine, "engine"), (Bed::Station, "station")] {
        commands.spawn((bed, AudioPlayer(effects[name].clone()), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::SILENT, ..default() }));
    }
    let tunes = [(Piece::Title, "music_title"), (Piece::Drift, "music_drift"), (Piece::Berth, "music_berth"), (Piece::Fight, "music_fight")];
    let mut lines = HashMap::default();
    for (who, folder) in VOICES_OF_THE_SHIP {
        lines.extend(LINES.iter().map(|(line, ..)| ((who, *line), file(&format!("voice/{folder}/{}", line.file())))));
    }
    commands.insert_resource(Bank { effects, tunes: tunes.into_iter().map(|(p, n)| (p, file(n))).collect(), lines });
    commands.insert_resource(Quiet(dev.active()));
}

fn listen(mut commands: Commands, camera: Single<Entity, With<MainCamera>>) {
    // Scaled down below, so the ears are far apart in metres to leave a usable stereo width.
    commands.entity(*camera).insert(SpatialListener::new(14.0));
}

/// File, loudness, where it is, and how many metres away it is still at full volume.
fn recipe(cue: &Cue) -> Option<(&'static str, f32, Option<(Vec3, f32)>)> {
    Some(match *cue {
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
        Cue::Say(_) => return None,
    })
}

fn cues(mut heard: MessageReader<Cue>, bank: Res<Bank>, mix: Res<Settings>, quiet: Res<Quiet>, playing: Query<(), With<Voice>>, mut commands: Commands, mut turn: Local<u32>) {
    let mut room = VOICES.saturating_sub(playing.iter().len());
    let mut last: Option<&str> = None;
    for cue in heard.read() {
        let Some((name, gain, place)) = recipe(cue) else { continue };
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
        _ if matches!(course.leap, Leap::Tunnel(..)) => (0.10, 1.5),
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

/// Collects what the computer could say.
#[allow(clippy::too_many_arguments)]
fn notice(
    time: Res<Time<Virtual>>,
    screen: Res<State<Screen>>,
    (life, drift, course, traffic, hands): (Res<Life>, Res<Drift>, Res<Course>, Res<Traffic>, Res<Hands>),
    player: Query<(&Transform, &Motion, &Ship), With<Player>>,
    ships: Query<(&Transform, &Side), With<Mind>>,
    mut heard: MessageReader<Cue>,
    mut computer: ResMut<Computer>,
    mut watch: Local<Watch>,
) {
    if matches!(screen.get(), Screen::Title | Screen::Over) {
        computer.hush();
        heard.clear();
    }
    for cue in heard.read() {
        if let Cue::Say(line) = cue {
            computer.ask(*line);
        }
    }
    let Ok((me, motion, ship)) = player.single() else {
        *watch = Watch::default();
        return;
    };
    if matches!(course.leap, Leap::Tunnel(..)) {
        watch.flee();
    }
    if time.is_paused() || ship.destroyed() {
        return;
    }
    let quarrel = traffic.quarrel();
    let foe = ships.iter().filter(|(_, s)| enemies(**s, Side::Player, quarrel)).map(|(t, _)| t.translation.distance(me.translation)).min_by(f32::total_cmp);
    // The display helps those who wait in the lane as well. Out loud it is only worth a word to those on their way in.
    let lane = if motion.velocity.z > 5.0 { traffic.lane(hands.hired, motion.velocity) } else { Berth::Away };
    for line in watch.look(&warnings(&gauges(ship, &life.0, &drift.0, &course)), lane, foe, time.delta_secs()) {
        computer.ask(line);
    }
}

/// Plays one line at a time, in the middle of the head: the voice is part of the ship.
#[allow(clippy::too_many_arguments)]
fn speak(
    real: Res<Time<Real>>,
    time: Res<Time<Virtual>>,
    mix: Res<Settings>,
    quiet: Res<Quiet>,
    bank: Res<Bank>,
    screen: Res<State<Screen>>,
    mut computer: ResMut<Computer>,
    mut spoken: Query<(Entity, &mut Spoken, Option<&mut AudioSink>)>,
    mut commands: Commands,
    mut chosen: Local<Option<(Speaker, u8)>>,
) {
    let paused = time.is_paused();
    let gain = if quiet.0 { 0.0 } else { 0.95 * mix.speaker_gain() };
    // Whoever picks a voice or its volume wants to hear it.
    let choice = (mix.speaker, mix.speaker_volume);
    let sample = chosen.replace(choice).is_some_and(|before| before != choice) && mix.speaker != Speaker::Off;
    let nobody = mix.speaker == Speaker::Off || matches!(screen.get(), Screen::Title | Screen::Over);
    let busy = spoken.iter().any(|(_, s, _)| s.sounds());
    let next = if sample {
        Some(Line::Hello)
    } else if paused {
        None
    } else {
        computer.next(time.delta_secs(), busy).filter(|_| !nobody)
    };
    for (e, mut line, sink) in &mut spoken {
        line.held = paused && !line.sample;
        if !line.held {
            line.age += real.delta_secs();
        }
        if line.fade.is_none() && (next.is_some() || mix.speaker == Speaker::Off || nobody && !line.sample) {
            line.fade = Some(1.0);
        }
        if let Some(left) = &mut line.fade {
            *left -= real.delta_secs() / 0.08;
            if *left <= 0.0 {
                commands.entity(e).despawn();
                continue;
            }
        }
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(gain * line.fade.unwrap_or(1.0)));
            if line.held { sink.pause() } else { sink.play() }
        }
    }
    if let Some(line) = next {
        info!("{} say: {}", mix.speaker.name(), line.file());
        commands.spawn((Spoken { sample, fade: None, held: false, age: 0.0 }, AudioPlayer(bank.lines[&(mix.speaker, line)].clone()), PlaybackSettings { volume: Volume::Linear(gain), ..PlaybackSettings::DESPAWN }));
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
    spoken: Query<&Spoken>,
    mut commands: Commands,
    (mut danger, mut aside): (Local<f32>, Local<f32>),
) {
    let dt = time.delta_secs().min(0.1);
    // Steps back at once and returns slowly.
    let talk = spoken.iter().any(|s| s.sounds() && !s.held);
    *aside = (*aside + if talk { 6.0 } else { -1.5 } * dt).clamp(0.0, 1.0);
    let level = 1.0 - (1.0 - BACK) * *aside;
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
            sink.set_volume(Volume::Linear(if quiet.0 { 0.0 } else { (tune.1 * std::f32::consts::FRAC_PI_2).sin() * 0.50 * level * mix.music_gain() }));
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
        let mut names = std::collections::HashSet::new();
        for name in EFFECTS.into_iter().chain(["music_title", "music_drift", "music_berth", "music_fight"]) {
            assert!(names.insert(name), "duplicate sound {name}");
            assert!(audio(name).is_file(), "{name}.ogg is missing, run tools/build_audio.py");
        }
        for cue in [Cue::Fire(Vec3::ZERO), Cue::Hit(Vec3::ZERO), Cue::ShieldHit(Vec3::ZERO), Cue::Boom(Vec3::ZERO), Cue::Hurt, Cue::Scoop, Cue::Charge, Cue::Leap, Cue::Arrive, Cue::Clamp, Cue::Launch, Cue::Deny, Cue::Coin, Cue::Click, Cue::Alarm] {
            assert!(EFFECTS.contains(&recipe(&cue).unwrap().0));
        }
    }

    /// The lines that are being spoken: sample or not, held or not, on their way out or not.
    fn talk(app: &mut App) -> Vec<(bool, bool, bool)> {
        std::thread::sleep(std::time::Duration::from_millis(30));
        app.update();
        app.world_mut().query::<&Spoken>().iter(app.world()).map(|s| (s.sample, s.held, s.fade.is_some())).collect()
    }

    #[test]
    fn the_computer_is_silent_in_menus_and_when_switched_off() {
        let mut app = App::new();
        app.add_plugins((bevy::time::TimePlugin, bevy::state::app::StatesPlugin)).init_state::<Screen>().init_resource::<Computer>().init_resource::<Settings>().insert_resource(Quiet(true));
        let lines = VOICES_OF_THE_SHIP.into_iter().flat_map(|(who, _)| LINES.iter().map(move |(line, ..)| ((who, *line), Handle::default()))).collect();
        app.insert_resource(Bank { effects: default(), tunes: default(), lines }).add_systems(Update, speak);
        app.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Flight);
        assert_eq!(talk(&mut app), []);
        app.world_mut().resource_mut::<Computer>().ask(Line::Launch);
        assert_eq!(talk(&mut app), [(false, false, false)]);
        // A menu holds the line where it is, and even bad news has to wait.
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        app.world_mut().resource_mut::<Computer>().ask(Line::ShieldDown);
        assert_eq!(talk(&mut app), [(false, true, false)]);
        app.world_mut().resource_mut::<Time<Virtual>>().unpause();
        talk(&mut app);
        assert!(talk(&mut app).contains(&(false, false, false)));
        // Only a voice that has just been picked is heard in there.
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        app.world_mut().resource_mut::<Settings>().speaker = Speaker::Many;
        talk(&mut app);
        assert!(talk(&mut app).contains(&(true, false, false)));
        app.world_mut().resource_mut::<Settings>().speaker = Speaker::Off;
        app.world_mut().resource_mut::<Time<Virtual>>().unpause();
        (0..8).for_each(|_| { talk(&mut app); });
        app.world_mut().resource_mut::<Computer>().ask(Line::Raider);
        assert_eq!([talk(&mut app), talk(&mut app)].concat(), []);
    }

    /// The script knows the lines. Both voices have to say all of them, and nothing that was dropped.
    #[test]
    fn both_voices_know_every_line() {
        let script = include_str!("../tools/make_voice.py");
        let list = script.split_once("\nLINES = {\n").unwrap().1.split_once("\n}\n").unwrap().0;
        let mut lines: Vec<_> = list.lines().map(|l| l.trim().trim_start_matches('"').split_once("\": (").unwrap().0.to_string()).collect();
        lines.sort();
        let mut asked: Vec<_> = LINES.iter().map(|(line, ..)| line.file()).collect();
        asked.sort();
        for pair in asked.windows(2) {
            assert_ne!(pair[0], pair[1], "duplicate voice line {}", pair[0]);
        }
        assert_eq!(asked, lines, "the game and the script do not have the same lines");
        for (_, voice) in VOICES_OF_THE_SHIP {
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
