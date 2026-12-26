//! Looking at the game without playing it. Off unless one of these is set:
//!
//!   APEX_SHOTS=3,10        save pictures to shots/ at these seconds, then quit
//!   APEX_VIEW=planet       what to look at: planet, dusk, star, station, cradle, saltwing, burr, drayman, lantern, rocks
//!   APEX_VIEW=ui-title     a screen: ui-title, ui-about, ui-display, ui-sound, ui-controls, ui-difficulty, ui-quit, ui-pause, ui-market, ui-yard, ui-chart, ui-lost, ui-retired,
//!                          ui-lesson, ui-flight, ui-fight, ui-tour (buys, launches, jumps, berths and sells),
//!                          ui-learn (goes through every lesson, pressing the keys a player would)
//!   APEX_SYSTEM=12         which system to look at it in
//!
//!   APEX_FILM=6,12         save every frame between these seconds to shots/film/, at 30 a second, without the interface
//!
//!   APEX_SIZE=3200x1800    how large, 1920x1080 otherwise
//!   APEX_SETTINGS={..}     settings as in settings.json
//!   APEX_SCALE=0.6         draw the 3D picture at this share of that size, or "auto" as in a real game
//!
//! Pictures are drawn to an image in memory, so no window appears.

use bevy::{
    camera::{ImageRenderTarget, RenderTarget},
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, save_to_disk},
    },
};

use crate::{
    flight::{self, Mind, Motion, Stick},
    play::{Course, Deed, Hands, Leap, Life, Player, Pod, Screen, Side, Sparks, Target, spawn_ship},
    scene::{MainCamera, Models, Plated, Rock},
    sky::Place,
    tutor::Tutor,
    ui::{Desk, Do, Front, Sheet, Tab},
};

#[derive(Resource, Default)]
pub struct Dev {
    shots: Vec<f32>,
    /// First and last second of a film.
    pub film: Option<(f32, f32)>,
    frame: u32,
    pub view: Option<String>,
    pub system: Option<usize>,
    canvas: Option<Handle<Image>>,
    leave: Option<f32>,
    step: u32,
}

impl Dev {
    pub fn from_env() -> Self {
        let var = |k: &str| std::env::var(k).ok();
        Self {
            shots: var("APEX_SHOTS").unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect(),
            film: var("APEX_FILM").and_then(|s| s.split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))),
            view: var("APEX_VIEW"),
            system: var("APEX_SYSTEM").and_then(|s| s.parse().ok()),
            ..default()
        }
    }
    pub fn active(&self) -> bool {
        !self.shots.is_empty() || self.film.is_some()
    }
    pub fn canvas(&self) -> Option<Handle<Image>> {
        self.canvas.clone()
    }
    pub fn size(&self) -> UVec2 {
        let size = std::env::var("APEX_SIZE").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some(UVec2::new(w.parse().ok()?, h.parse().ok()?))));
        size.unwrap_or(UVec2::new(1920, 1080))
    }
    /// Pixels per unit of the interface: 1 up to 1080 lines, more on sharper displays.
    pub fn density(&self) -> f32 {
        (self.size().y as f32 / 1080.0).max(1.0)
    }
    /// Where test runs draw to. Bevy tells targets apart by their factor too, so cameras and screenshots both ask here.
    pub fn target(&self) -> RenderTarget {
        RenderTarget::Image(ImageRenderTarget { handle: self.canvas.clone().unwrap_or_default(), scale_factor: self.density() })
    }
    /// Test runs draw every pixel unless told otherwise. `APEX_SCALE=auto` lets the game decide.
    pub fn scale(&self) -> Option<f32> {
        match std::env::var("APEX_SCALE") {
            Ok(s) => s.parse().ok(),
            Err(_) => self.active().then_some(1.0),
        }
    }
    /// Looking at a model or a place, with no menus in the way.
    pub fn posing(&self) -> bool {
        self.view.as_deref().is_some_and(|v| !v.starts_with("ui-"))
    }
}

/// `APEX_SETTINGS` holds what would be in settings.json.
pub fn settings() -> crate::settings::Settings {
    std::env::var("APEX_SETTINGS").ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Gives the pictures somewhere to go. Has to run before `picture::setup`.
pub fn off_screen(mut dev: ResMut<Dev>, mut images: ResMut<Assets<Image>>) {
    let size = dev.size();
    dev.canvas = Some(images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None)));
}

pub fn shots(time: Res<Time<Real>>, mut dev: ResMut<Dev>, mut commands: Commands, mut exit: MessageWriter<AppExit>, stats: Res<DiagnosticsStore>) {
    let now = time.elapsed_secs();
    if dev.leave.is_some_and(|t| now > t) {
        exit.write(AppExit::Success);
    }
    if let Some((from, to)) = dev.film
        && now >= from
        && dev.leave.is_none()
    {
        let _ = std::fs::create_dir_all("shots/film");
        commands.spawn(Screenshot(dev.target())).observe(save_to_disk(format!("shots/film/{:05}.png", dev.frame)));
        dev.frame += 1;
        if now >= to {
            // Writing the last pictures takes real time, and this clock only counts frames.
            dev.leave = Some(now + 4.0);
        }
    }
    if dev.shots.first().is_some_and(|t| now >= *t) {
        let t = dev.shots.remove(0);
        let _ = std::fs::create_dir_all("shots");
        let name = format!("shots/{}{}-{t}.png", dev.view.as_deref().unwrap_or("game"), dev.system.map_or(String::new(), |s| format!("-{s}")));
        let frame = stats.get(&FrameTimeDiagnosticsPlugin::FRAME_TIME).and_then(|d| d.average()).unwrap_or(0.0);
        info!("{name}: {frame:.1} ms per frame");
        commands.spawn(Screenshot(dev.target())).observe(save_to_disk(name));
        if dev.shots.is_empty() {
            dev.leave = Some(now + 1.5);
        }
    }
}

/// Puts the camera, and a ship if asked for, where the view wants them.
pub fn pose(
    dev: Res<Dev>,
    place: Option<Res<Place>>,
    models: Res<Models>,
    mut camera: Single<&mut Transform, With<MainCamera>>,
    rocks: Query<(&Transform, &Rock), Without<MainCamera>>,
    mut commands: Commands,
    mut done: Local<bool>,
) {
    let (Some(view), Some(place)) = (dev.view.as_deref(), place) else { return };
    if *done || !dev.posing() {
        return;
    }
    let side = place.to_sun.cross(Vec3::Y).normalize();
    let mut at = Transform::from_translation(Vec3::new(0.0, 0.0, -3000.0));
    match view {
        "planet" => at = Transform::from_translation(place.planet * 0.02).looking_at(place.planet, Vec3::Y),
        "dusk" => {
            // Low over the night side, with the star just over the edge.
            let away = (-place.to_sun * 0.55 + side * 0.85).normalize();
            let from = place.planet + away * place.radius * 1.35;
            at = Transform::from_translation(from).looking_at(place.planet + side * place.radius * 0.7 + place.to_sun * place.radius * 0.75, Vec3::Y);
        }
        "star" => at = at.looking_to(place.to_sun, Vec3::Y),
        "station" => at = Transform::from_translation(place.to_sun * 190.0 + Vec3::new(150.0, 90.0, -430.0)).looking_at(Vec3::new(0.0, 0.0, -20.0), Vec3::Y),
        "cradle" => at = Transform::from_xyz(24.0, 14.0, -330.0).looking_at(Vec3::new(0.0, 0.0, -100.0), Vec3::Y),
        "rocks" => {
            let Some((rock, r)) = rocks.iter().max_by(|a, b| a.1.radius.total_cmp(&b.1.radius)) else { return };
            at = Transform::from_translation(rock.translation + (place.to_sun + side * 1.3).normalize() * r.radius * 3.4).looking_at(rock.translation, Vec3::Y);
        }
        ship => {
            let (model, size) = match ship {
                "burr" => (&models.burr, 9.0),
                "drayman" => (&models.drayman, 27.0),
                "lantern" => (&models.lantern, 11.0),
                _ => (&models.saltwing, 11.0),
            };
            let here = Vec3::new(0.0, 0.0, -3000.0);
            let nose = (place.to_sun * 0.3 + side).normalize();
            commands.spawn((Plated(size / 11.0), WorldAssetRoot(model.clone()), Transform::from_translation(here).looking_to(nose, Vec3::Y)));
            let from = here + (nose * 0.9 + place.to_sun * 1.0 + Vec3::Y * 0.55).normalize() * size * 1.55;
            at = Transform::from_translation(from).looking_at(here, Vec3::Y);
        }
    }
    **camera = at;
    *done = true;
}

/// Walks through the menus to the screen asked for, the way a player would.
#[allow(clippy::too_many_arguments)]
pub fn walk(
    time: Res<Time<Real>>,
    mut dev: ResMut<Dev>,
    mut out: MessageWriter<Do>,
    mut life: ResMut<Life>,
    mut front: ResMut<Front>,
    mut next: ResMut<NextState<Screen>>,
    mut hands: ResMut<Hands>,
    mut target: ResMut<Target>,
    models: Res<Models>,
    fx: Res<Sparks>,
    mut commands: Commands,
    player: Query<(&Transform, &Motion), With<Player>>,
    ships: Query<(Entity, &Transform, &Motion, &Side)>,
    (drift, mut course, mut deeds): (Res<crate::scene::Drift>, ResMut<Course>, MessageReader<Deed>),
) {
    let Some(view) = dev.view.clone().filter(|v| v.starts_with("ui-")) else { return };
    let now = time.elapsed_secs();
    // One step at a time, so each screen has settled before the next press.
    let due = |n: u32| now > 0.8 + n as f32 * 0.4;
    let step = dev.step;
    if due(step) {
        dev.step += 1;
        match (view.as_str(), step) {
            ("ui-about", 0) => { out.write(Do::Open(Sheet::About)); }
            ("ui-display" | "ui-sound" | "ui-controls" | "ui-difficulty", 0) => {
                out.write(Do::Open(Sheet::Settings));
                out.write(Do::Tab(match view.as_str() { "ui-sound" => Tab::Sound, "ui-controls" => Tab::Controls, "ui-difficulty" => Tab::Difficulty, _ => Tab::Display }));
            }
            ("ui-quit", 0) => { out.write(Do::Open(Sheet::Quit)); }
            ("ui-lesson", 0) => { out.write(Do::Lessons); }
            ("ui-learn", 0) => { out.write(Do::Lessons); }
            ("ui-title" | "ui-display" | "ui-sound" | "ui-controls" | "ui-difficulty" | "ui-about" | "ui-quit" | "ui-lesson" | "ui-learn", _) => {}
            (_, 0) => { out.write(Do::BeginAnyway); }
            ("ui-market", 1) => { out.write(Do::Buy(1, 5)); }
            ("ui-yard", 1) => {
                life.0.credits = 24_310;
                out.write(Do::Desk(Desk::Yard));
            }
            ("ui-yard", 2) => { out.write(Do::Fit(crate::career::Fitting::Shield)); }
            ("ui-chart", 1) => { out.write(Do::Open(Sheet::Chart)); }
            ("ui-chart", 2) => { out.write(Do::Pick(40)); }
            ("ui-lost" | "ui-retired", 1) => {
                life.0.record.profit = 412_000;
                life.0.record.raiders = 61;
                life.0.record.jumps = 118;
                life.0.credits = 88_210;
                life.0.day = 143.0;
                front.retired = view == "ui-retired";
                next.set(Screen::Over);
            }
            ("ui-flight" | "ui-fight" | "ui-pause" | "ui-cockpit", 1) => { out.write(Do::Launch); }
            ("ui-tour", 1) => {
                life.0.credits = 5_000;
                out.write(Do::Fit(crate::career::Fitting::Pilot));
                out.write(Do::Buy(1, 10));
            }
            ("ui-tour", 2) => {
                let near = drift.0.in_range(life.0.system, life.0.fuel);
                course.to = near.first().copied();
                info!("tour: {} crates, {} credits, bound for {:?}", life.0.loaded(), life.0.credits, course.to);
                out.write(Do::Launch);
            }
            ("ui-cockpit", 2) => hands.cockpit = true,
            ("ui-pause", 4) => { out.write(Do::Open(Sheet::Pause)); }
            ("ui-fight", 3) => {
                let Ok((me, _)) = player.single() else { return };
                for (i, skill) in [0.35, 0.6].into_iter().enumerate() {
                    let at = Transform::from_translation(me.translation + me.forward() * 700.0 + me.right() * (i as f32 * 160.0 - 60.0)).looking_at(me.translation, Vec3::Y);
                    let ship = spawn_ship(&mut commands, &models, &fx, Side::Raider, at, at.forward() * 100.0, None, skill);
                    commands.entity(ship).insert(Mind::Hunt);
                }
            }
            _ => {}
        }
    }
    if view == "ui-tour" {
        for deed in deeds.read() {
            info!("tour: {deed:?} at {now:.1} s, system {}, {} crates, {} credits", life.0.system, life.0.loaded(), life.0.credits);
            if *deed == Deed::Berthed {
                out.write(Do::Sell(1, 999));
            }
        }
        if let Ok((me, motion)) = player.single() {
            let jumped = life.0.record.jumps > 0;
            hands.auto = Some(if jumped { crate::play::berth_pilot(me, motion) } else { Stick { throttle: 1.0, boost: true, ..default() } });
            if !jumped && course.leap == Leap::Idle && me.translation.length() > 750.0 {
                course.leap = Leap::Charging(0.0);
            }
        }
    }
    // A stand-in pilot who fights with the same brain the raiders use.
    if view == "ui-fight" && let Ok((me, motion)) = player.single() {
        let foe = ships.iter().filter(|s| *s.3 == Side::Raider).min_by(|a, b| a.1.translation.distance(me.translation).total_cmp(&b.1.translation.distance(me.translation)));
        target.0 = foe.map(|f| f.0);
        let foe = foe.map(|f| flight::Foe { at: f.1.translation, velocity: f.2.velocity });
        let stick = foe.map_or(Stick { throttle: 0.5, ..default() }, |f| flight::think(Mind::Hunt, me, motion, Some(f), 1.0, 0.95, crate::play::SHOT_SPEED, time.delta_secs()).1);
        hands.auto = Some(stick);
        hands.throttle = stick.throttle;
    }
}

/// Goes through the first flight on the keyboard. Runs right after Bevy has read the real one.
#[allow(clippy::too_many_arguments)]
pub fn learn(
    time: Res<Time<Real>>,
    dev: Res<Dev>,
    tutor: Res<Tutor>,
    drift: Res<crate::scene::Drift>,
    life: Res<Life>,
    front: Res<Front>,
    course: Res<Course>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut hands: ResMut<Hands>,
    mut out: MessageWriter<Do>,
    player: Query<(&Transform, &Motion), With<Player>>,
    ships: Query<(&Transform, &Motion, &Side)>,
    crates: Query<&Transform, With<Pod>>,
    mut last: Local<Option<usize>>,
    mut wait: Local<f32>,
) {
    use KeyCode::*;
    if dev.view.as_deref() != Some("ui-learn") {
        return;
    }
    let now = time.elapsed_secs();
    if *last != tutor.step {
        info!("lesson {:?} at {now:.1} s, passed {}", tutor.step.map(|s| s + 1), tutor.passed);
        *last = tutor.step;
        *wait = now + 1.0;
        keys.release_all();
        hands.auto = None;
    }
    if now < *wait {
        return;
    }
    let me = player.single().ok();
    match (tutor.step, me) {
        (Some(0), _) => keys.press(ArrowLeft),
        (Some(1), _) => keys.press(KeyW),
        (Some(2), _) => keys.press(ShiftLeft),
        (Some(3), _) => {
            keys.press(Space);
            keys.press(ArrowUp);
        }
        (Some(4), Some((me, motion))) => {
            let foe = ships.iter().find(|s| *s.2 == Side::Raider).map(|f| flight::Foe { at: f.0.translation, velocity: f.1.velocity });
            hands.auto = Some(flight::think(Mind::Hunt, me, motion, foe, 1.0, 0.9, crate::play::SHOT_SPEED, time.delta_secs()).1);
        }
        (Some(5), Some((me, motion))) => {
            let Some(at) = crates.iter().map(|t| t.translation).min_by(|a, b| a.distance(me.translation).total_cmp(&b.distance(me.translation))) else { return };
            let (turn, angle) = flight::steer(me, motion.spin, at);
            hands.auto = Some(Stick { turn, throttle: if angle > 0.4 { 0.05 } else { (at.distance(me.translation) / 500.0).clamp(0.12, 0.8) }, ..default() });
        }
        (Some(6), _) => match front.sheet {
            Sheet::Chart if front.picked.is_none() => {
                out.write(Do::Pick(drift.0.in_range(life.0.system, life.0.fuel)[0]));
            }
            Sheet::Chart => {
                out.write(Do::Plot);
                *wait = now + 1.0;
            }
            _ => {
                keys.press(KeyM);
                *wait = now + 0.5;
            }
        },
        (Some(7), Some((me, _))) => {
            keys.release(KeyJ);
            if course.leap == Leap::Idle && me.translation.length() > 720.0 {
                keys.press(KeyJ);
            } else {
                hands.auto = (course.leap == Leap::Idle).then(|| Stick { throttle: 1.0, ..default() });
            }
            if me.translation.length() > 700.0 {
                hands.auto = None;
            }
        }
        (Some(8), Some((me, motion))) => hands.auto = Some(crate::play::berth_pilot(me, motion)),
        (Some(9), _) => {
            out.write(Do::Buy(1, 1));
            *wait = now + 1.0;
        }
        _ => {}
    }
}
