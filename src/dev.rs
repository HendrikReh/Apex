//! Looking at the game without playing it. Off unless one of these is set:
//!
//!   APEX_SHOTS=3,10        save pictures to shots/ at these seconds, then quit
//!   APEX_VIEW=planet       what to look at: planet, moon, dusk, star, station, cradle, saltwing, burr, drayman, lantern, snare, moth, rampart, reeds, coil, shard, rocks, cargo, relay, eye, needle, ward, wreck
//!   APEX_VIEW=ui-title     a screen: ui-title, ui-about, ui-copied, ui-display, ui-sound, ui-controls, ui-difficulty, ui-quit, ui-training, ui-practice, ui-duplicate, ui-new-career, ui-careers, ui-archive, ui-rename, ui-recovery, ui-delete, ui-save-failed, ui-retire-failed, ui-pause, ui-market, ui-debts, ui-yard, ui-jobs, ui-log, ui-board, ui-flee, ui-bribe, ui-dump, ui-escort, ui-bounty, ui-rob, ui-wreck, ui-full (the same with a full hold), ui-come, ui-chart, ui-meet-hunter (or -smuggler, -muster, -reeds, -coil, -shard), ui-lost, ui-retired,
//!                          ui-lesson, ui-flight, ui-cockpit, ui-fight, ui-heavy (eight raiders), ui-cover (a warden behind the station), ui-station-hit (rams the station twice, then fires at it), ui-tour (buys, launches, jumps, berths and sells),
//!                          ui-radar (one of everything around the ship, and raiders after ten seconds),
//!                          ui-warn (one warning after the other, then all at once), ui-course (three jumps to a goal, short of fuel once),
//!                          ui-nav (mouse and keys through station and chart), ui-shuttle (cancel and retry between two systems),
//!                          ui-raid (three raiders at once, by the real way in), ui-hired (flies out and calls the berthing pilot),
//!                          ui-learn (goes through every lesson, pressing the keys a player would),
//!                          ui-pad (the same with a made-up controller, menus included), ui-keys (the same with the menus on the keyboard)
//!   APEX_SEED=1984         Drift for every developer view (1984 by default)
//!   APEX_VERIFY=1         check ui-learn, ui-pad, ui-keys, ui-tour or ui-wreck by the single APEX_SHOTS deadline
//!   APEX_SYSTEM=12         which system to look at it in
//!                          (for ui-tour the kind of station to visit, 0 to 6; for ui-come the kind of visitor, 0 to 2)
//!
//!   APEX_FILM=6,12         save every frame between these seconds to shots/film/, at 30 a second, without the interface
//!
//!   APEX_SIZE=3200x1800    how large, 1920x1080 otherwise
//!   APEX_SETTINGS={..}     settings as in settings.json
//!   APEX_PAD=1             as if a controller were connected
//!   APEX_SCALE=0.6         draw the 3D picture at this share of that size, or "auto" as in a real game
//!   APEX_METER=sample      one JSON timing summary at the last screenshot, skipping the first four seconds
//!   APEX_METER=1           log every two seconds how long pictures took; "free" does not wait for the display
//!
//! Pictures are drawn to an image in memory, so no window appears.

mod run;
mod sample;
pub use sample::measure;
pub use run::Run;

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
    adrift::{Craft, Grain},
    career::station::Order,
    flight::{self, Mind, Motion, Stick},
    combat::Ship,
    play::{Course, Deed, Hands, Leap, Life, Note, Player, Pod, Screen, Sparks, Target, Traffic, Pilot, spawn_ship},
    law::Check,
    folk::Side,
    galaxy::Harbour,
    ships::ShipId,
    work::{Job, Task},
    scene::{Arrive, MainCamera, Models, Plated},
    settings::{Set, Speaker},
    sky::Place,
    tutor::Tutor,
    pad::{Knob, Pad, Reading, keys_of},
    ui::{Desk, Do, Front, Pending, Sheet, Start, Tab},
};

#[derive(Resource, Default)]
pub struct Dev {
    shots: Vec<f32>,
    size: UVec2,
    fixed: Option<f32>,
    pub meter: Option<String>,
    check: Option<run::Scenario>,
    /// First and last second of a film.
    pub film: Option<(f32, f32)>,
    frame: u32,
    pub view: Option<String>,
    pub system: Option<usize>,
    pad: bool,
    canvas: Option<Handle<Image>>,
    capture_deadline: Option<f32>,
    step: u32,
    cancelled_at: Option<u32>,
}

impl Dev {
    pub fn active(&self) -> bool {
        self.canvas.is_some() || !self.shots.is_empty() || self.film.is_some()
    }
    pub fn canvas(&self) -> Option<Handle<Image>> {
        self.canvas.clone()
    }
    pub fn size(&self) -> UVec2 {
        self.size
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
        self.fixed
    }
    /// Looking at a model or a place, with no menus in the way.
    pub fn posing(&self) -> bool {
        self.view.as_deref().is_some_and(|v| !v.starts_with("ui-"))
    }
}

/// Gives the pictures somewhere to go. Has to run before `picture::setup`.
pub fn off_screen(mut dev: ResMut<Dev>, mut images: ResMut<Assets<Image>>) {
    let size = dev.size();
    dev.canvas = Some(images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None)));
}

pub fn shots(
    time: Res<Time<Real>>,
    mut dev: ResMut<Dev>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    captures: Query<(), With<Screenshot>>,
    stats: Res<DiagnosticsStore>,
    (mut deeds, tutor, run): (MessageReader<Deed>, Res<Tutor>, Res<Run>),
) {
    if let Some(check) = &mut dev.check {
        for deed in deeds.read() {
            check.observe(*deed);
        }
    }
    let now = time.elapsed_secs();
    // Bevy removes each request after its save observer runs. A fixed delay could cut off a slow readback.
    if let Some(deadline) = dev.capture_deadline {
        if captures.is_empty() {
            exit.write(AppExit::Success);
        } else if now >= deadline {
            eprintln!("FAIL timed out waiting for the last screenshot");
            exit.write(AppExit::error());
        }
        return;
    }
    if let Some((from, to)) = dev.film && now >= from {
        let _ = std::fs::create_dir_all("shots/film");
        commands.spawn(Screenshot(dev.target())).observe(save_to_disk(format!("shots/film/{:05}.png", dev.frame)));
        dev.frame += 1;
        if now >= to {
            dev.capture_deadline = Some(now + 30.0);
        }
    }
    if dev.shots.first().is_some_and(|t| now >= *t) {
        let t = dev.shots.remove(0);
        if let Some(check) = dev.check.take() {
            let view = dev.view.as_deref().unwrap_or_default();
            let seed = run.seed(time.elapsed());
            if let Err(why) = check.result(tutor.passed) {
                eprintln!("FAIL {view} seed={seed} deadline={t}s: {why}");
                exit.write(AppExit::error());
                return;
            }
            eprintln!("PASS {view} seed={seed} deadline={t}s");
        }
        let _ = std::fs::create_dir_all("shots");
        let name = format!("shots/{}{}-{t}.png", dev.view.as_deref().unwrap_or("game"), dev.system.map_or(String::new(), |s| format!("-{s}")));
        let frame = stats.get(&FrameTimeDiagnosticsPlugin::FRAME_TIME).and_then(|d| d.average()).unwrap_or(0.0);
        info!("{name}: {frame:.1} ms per frame");
        commands.spawn(Screenshot(dev.target())).observe(save_to_disk(name));
        if dev.shots.is_empty() {
            dev.capture_deadline = Some(now + 30.0);
        }
    }
}

/// Says how long pictures take, in a window as well as off screen.
pub fn meter(time: Res<Time<Real>>, windows: Query<&Window>, picture: Option<Res<crate::picture::Picture>>, screen: Res<State<Screen>>, mut frames: Local<Vec<f32>>) {
    frames.push(time.delta_secs() * 1000.0);
    let took = frames.iter().sum::<f32>();
    if took < 2000.0 {
        return;
    }
    frames.sort_by(f32::total_cmp);
    let at = |share: f32| frames[((frames.len() - 1) as f32 * share) as usize];
    let look = if windows.iter().any(|w| w.focused) { "in front" } else { "behind" };
    info!("meter {:.0} s: {:.1} ms middle, {:.1} ms slow, {:.0} per second, {}, {look}, {:?}", time.elapsed_secs(), at(0.5), at(0.95), frames.len() as f32 * 1000.0 / took, picture.map_or(String::new(), |p| p.describe()), screen.get());
    frames.clear();
}

/// Puts the camera, and a ship if asked for, where the view wants them.
pub fn pose(
    dev: Res<Dev>,
    place: Option<Res<Place>>,
    models: Res<Models>,
    mut camera: Single<&mut Transform, With<MainCamera>>,
    drift: Res<crate::scene::Drift>,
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
        "moon" => {
            let Some((moon, radius)) = place.moons.first().copied() else { return };
            let from = moon + (place.to_sun * 0.8 - side * 1.0 + Vec3::Y * 0.2).normalize() * radius * 3.4;
            at = Transform::from_translation(from).looking_at(moon, Vec3::Y);
        }
        "star" => at = at.looking_to(place.to_sun, Vec3::Y),
        "station" => at = Transform::from_translation(place.to_sun * 190.0 + Vec3::new(150.0, 90.0, -430.0)).looking_at(Vec3::new(0.0, 0.0, -20.0), Vec3::Y),
        "cradle" => at = Transform::from_xyz(24.0, 14.0, -330.0).looking_at(Vec3::new(0.0, 0.0, -100.0), Vec3::Y),
        "rocks" => {
            // The largest of what the field is made of.
            let system = &drift.0.systems[dev.system.unwrap_or(crate::galaxy::HOME)];
            let rocks = crate::adrift::rocks(system);
            let Some(rock) = rocks.iter().filter(|r| r.grain == Grain::of(system)).max_by(|a, b| a.size.total_cmp(&b.size)) else { return };
            at = Transform::from_translation(rock.at + (place.to_sun + side * 1.3).normalize() * rock.size * 3.2).looking_at(rock.at, Vec3::Y);
        }
        "cargo" => {
            // One of everything, laid out like a stall.
            let here = Vec3::new(0.0, 0.0, -3000.0);
            let front = (place.to_sun + side * 0.6 + Vec3::Y * 0.4).normalize();
            let across = front.cross(Vec3::Y).normalize();
            let up = across.cross(front);
            for (i, model) in models.cargo.iter().enumerate() {
                let spot = here + across * ((i % 5) as f32 - 2.0) * -4.9 + up * (1.0 - (i / 5) as f32) * 4.3;
                commands.spawn((Plated(1.6), WorldAssetRoot(model.clone()), Transform::from_translation(spot).looking_to(front * 0.75 - across * 0.55 - up * 0.42, up).with_scale(Vec3::splat(1.4))));
            }
            at = Transform::from_translation(here + front * 17.5).looking_at(here, up);
        }
        "wreck" => {
            let Some(wreck) = crate::adrift::wreck(&drift.0.systems[dev.system.unwrap_or(crate::galaxy::HOME)]) else { return };
            at = Transform::from_translation(wreck + (place.to_sun + side * 0.9 + Vec3::Y * 0.3).normalize() * 46.0).looking_at(wreck, Vec3::Y);
        }
        ship => {
            let (model, size) = match ship {
                "relay" => (&models.crafts[&Craft::Relay], 13.5),
                "eye" => (&models.crafts[&Craft::Eye], 12.0),
                "needle" => (&models.crafts[&Craft::Needle], 19.0),
                "ward" => (&models.crafts[&Craft::Ward], 17.0),
                _ => {
                    let id = ShipId::ALL.into_iter().find(|id| id.design().model == ship).unwrap_or_default();
                    (models.ship(id), id.design().preview)
                }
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

fn bribe_system(galaxy: &crate::galaxy::Galaxy) -> Option<usize> {
    galaxy.systems.iter().position(|s| s.order > 0.45 && s.order < 0.75)
}

// A wreck can be empty. Preview the actual arrival without advancing any live stream.
fn salvage_route(career: &crate::career::Career, drift: &crate::scene::Drift) -> Option<(usize, usize)> {
    for from in 0..drift.0.systems.len() {
        for to in drift.0.in_range(from, career.ship.fuel) {
            let system = &drift.0.systems[to];
            if system.order > 0.45 || crate::adrift::wreck(system).is_none() { continue; }
            let mut pilot = career.clone();
            pilot.system = from;
            let Ok(jump) = pilot.can_jump(&drift.0, to) else { continue };
            pilot.jump(jump);
            let mut arrival = crate::play::fresh_traffic(&pilot, drift, false);
            if crate::adrift::salvage(system, &mut arrival.loot_rng).is_some() { return Some((from, to)); }
        }
    }
    None
}

/// Feed the same mouse picking and keyboard paths used by a window. One input per step, even on a slow frame.
pub fn navigate(dev: Res<Dev>, time: Res<Time<Real>>, front: Res<Front>, mut keys: ResMut<ButtonInput<KeyCode>>,
    buttons: Query<(&crate::ui::Act, &bevy::ui::UiGlobalTransform)>,
    mut pointer: MessageWriter<bevy::picking::pointer::PointerInput>, mut step: Local<u32>) {
    use bevy::picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput};
    use KeyCode::*;
    if dev.view.as_deref() != Some("ui-nav") { return; }
    for key in [Tab, KeyM, ArrowRight, ArrowLeft] { keys.release(key); }
    if time.elapsed_secs() < 2.5 + *step as f32 * 0.25 { return; }
    let n = *step % 32;
    *step += 1;
    eprintln!("APEX_NAV step={n} desk={:?} sheet={:?} picked={:?}", front.desk, front.sheet, front.picked);
    let click = match n {
        0..=2 => Do::Desk(Desk::Yard),
        5 | 10 | 23 => { keys.press(Tab); return; }
        7 => { keys.press(KeyM); return; }
        12..=14 => Do::Pick(40),
        16 | 18 | 20 | 22 => { keys.press(if n < 20 { ArrowRight } else { ArrowLeft }); return; }
        24..=26 => Do::Close,
        28..=30 => Do::Desk(Desk::Market),
        _ => return,
    };
    let Some((_, at)) = buttons.iter().find(|(act, _)| act.0 == click) else { return };
    let location = Location { target: dev.target().normalize(None).unwrap(), position: at.translation / dev.density() };
    let action = match n {
        0 | 12 | 24 | 28 => PointerAction::Move { delta: Vec2::ONE },
        1 | 13 | 25 | 29 => PointerAction::Press(PointerButton::Primary),
        _ => PointerAction::Release(PointerButton::Primary),
    };
    pointer.write(PointerInput::new(PointerId::Mouse, location, action));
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
    (mut target, mut traffic, mut arrive): (ResMut<Target>, ResMut<Traffic>, MessageWriter<Arrive>),
    models: Res<Models>,
    fx: Res<Sparks>,
    mut commands: Commands,
    player: Query<(&Transform, &Motion), With<Player>>,
    ships: Query<(Entity, &Transform, &Motion, &Side)>,
    (drift, mut course, mut deeds, mut said, crates, mut hulls): (Res<crate::scene::Drift>, ResMut<Course>, MessageReader<Deed>, MessageReader<Note>, Query<&Transform, With<Pod>>, Query<&mut Ship, With<Player>>),
) {
    let Some(view) = dev.view.clone().filter(|v| v.starts_with("ui-")) else { return };
    let now = time.elapsed_secs();
    // One step at a time, so each screen has settled before the next press.
    let due = |n: u32| now > 0.8 + n as f32 * 0.4;
    let step = dev.step;
    if due(step) {
        dev.step += 1;
        // Test runs can start their career anywhere.
        if step == 1 && view == "ui-bribe" && dev.system.is_none() {
            // A patrol needs enough order to turn up, and little enough to take money.
            if let Some(i) = bribe_system(&drift.0) {
                life.0.system = i;
                arrive.write(Arrive(i));
            }
        }
        if step == 1 && view != "ui-tour" && let Some(system) = dev.system {
            // For `ui-come` it is the kind of visitor to look for.
            let place = if view == "ui-come" { (0..drift.0.systems.len()).find(|i| crate::folk::haunt(&drift.0, *i).map(|id| id.slot()) == Some(system)).unwrap_or(0) } else { system };
            life.0.system = place;
            arrive.write(Arrive(place));
        }
        match (view.as_str(), step) {
            ("ui-about" | "ui-copied", 0) => { out.write(Do::Open(Sheet::About)); }
            ("ui-copied", 2) => { out.write(Do::Report); }
            ("ui-display" | "ui-sound" | "ui-controls" | "ui-difficulty", 0) => {
                out.write(Do::Open(Sheet::Settings));
                out.write(Do::Tab(match view.as_str() { "ui-sound" => Tab::Sound, "ui-controls" => Tab::Controls, "ui-difficulty" => Tab::Difficulty, _ => Tab::Display }));
            }
            ("ui-training" | "ui-replace" | "ui-new-career" | "ui-careers" | "ui-archive" | "ui-rename" | "ui-recovery" | "ui-delete", 0) => {
                let sheet = match view.as_str() {
                    "ui-training" | "ui-replace" => Sheet::NewPilot(Start::Lessons),
                    "ui-new-career" => Sheet::NewPilot(Start::Docked),
                    "ui-recovery" => Sheet::Recover,
                    "ui-delete" => Sheet::Delete,
                    "ui-rename" => Sheet::Rename,
                    _ => Sheet::Careers,
                };
                front.preview_pilot(sheet, view == "ui-archive");
            }
            ("ui-save-failed", 2) => { out.write(Do::Open(Sheet::Failed(Pending::Stay))); }
            ("ui-retire-failed", 2) => { out.write(Do::Open(Sheet::Failed(Pending::Retire))); }
            ("ui-quit", 0) => { out.write(Do::Open(Sheet::Quit)); }
            ("ui-lesson", 0) => { out.write(Do::Lessons); }
            ("ui-learn", 0) => { out.write(Do::Lessons); }
            // Listens to the other voices, then switches them off.
            ("ui-sound", 5) => { out.write(Do::Set(Set::Speaker(Speaker::Many))); }
            ("ui-sound", 10) => { out.write(Do::Set(Set::Speaker(Speaker::Off))); }
            ("ui-title" | "ui-display" | "ui-sound" | "ui-controls" | "ui-difficulty" | "ui-about" | "ui-copied" | "ui-quit" | "ui-lesson" | "ui-learn" | "ui-pad" | "ui-keys", _) => {}
            (_, 0) => { out.write(Do::Begin); }
            ("ui-practice" | "ui-duplicate", 1) => front.preview_station(view == "ui-practice"),
            ("ui-debts", 1) => {
                life.0.credits = 5_000;
                life.0.writs = crate::career::Writs { criminal: 1_600, private: 450, legacy: 500 };
                life.0.scoop(crate::market::CAPTIVES).unwrap();
                life.0.scoop(crate::market::HUSHDUST).unwrap();
                life.0.ship.hold[crate::market::ICE] = life.0.ship.space() - 4;
                out.write(Do::Order(Order::Buy(crate::market::GoodId::Flour, 5)));
            }
            ("ui-market", 1) => { out.write(Do::Order(Order::Buy(crate::market::GoodId::Flour, 5))); }
            ("ui-yard", 1) => {
                life.0.credits = 24_310;
                out.write(Do::Desk(Desk::Yard));
            }
            ("ui-yard", 2) => { out.write(Do::Order(Order::Fit(crate::career::Fitting::Shield))); }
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
            ("ui-flight" | "ui-fight" | "ui-heavy" | "ui-cover" | "ui-station-hit" | "ui-pause" | "ui-cockpit" | "ui-radar" | "ui-warn" | "ui-raid", 1) => { out.write(Do::Launch); }
            // Everyone at once, by the real way in. APEX_SYSTEM is the kind of visitor: 0, 1 or 2.
            ("ui-come", 1) => {
                life.0.writs.private = 900;
                out.write(Do::Launch);
            }
            ("ui-come", 3) => traffic.hurry(),
            ("ui-jobs", 1) => { out.write(Do::Desk(Desk::Jobs)); }
            ("ui-jobs", 2) => { out.write(Do::Order(Order::Take(life.0.offers(&drift.0)[0].id))); }
            // A patrol finds this on board. `ui-flee` runs from it instead.
            ("ui-board" | "ui-flee" | "ui-bribe" | "ui-dump", 1) => {
                (life.0.ship.hold[crate::market::HUSHDUST], life.0.credits) = (3, 5_000);
                life.0.scoop(crate::market::CAPTIVES).unwrap();
                out.write(Do::Launch);
            }
            ("ui-board" | "ui-flee" | "ui-bribe" | "ui-dump", 2) => traffic.nosy = true,
            ("ui-escort" | "ui-bounty" | "ui-rob", 1) => {
                let near = drift.0.in_range(life.0.system, life.0.ship.fuel)[0];
                let task = match view.as_str() {
                    "ui-escort" => Task::Escort { to: crate::galaxy::SystemId(near), left: 3, of: 3 },
                    "ui-bounty" => Task::Hunt { name: "Old Finch".into(), system: crate::galaxy::SystemId(life.0.system) },
                    _ => Task::Sink { system: crate::galaxy::SystemId(life.0.system), left: 1, of: 1 },
                };
                life.0.jobs = vec![Job { id: crate::work::JobId(7), task, pay: 900, by: 20.0 }];
                course.to = Some(near);
                out.write(Do::Launch);
            }
            ("ui-log", 1) => {
                life.0.known = [3, 1, 2];
                life.0.writs.criminal = 475;
                out.write(Do::Desk(Desk::Log));
            }
            // Meets one of the others: ui-meet-hunter, -smuggler, -muster, -reeds, -coil, -shard.
            (v, 1) if v.starts_with("ui-meet-") => {
                life.0.credits = 5_000;
                if v == "ui-meet-coil" {
                    out.write(Do::Order(Order::Buy(crate::market::GoodId::Ice, 2)));
                }
                out.write(Do::Launch);
            }
            (v, 3) if v.starts_with("ui-meet-") => {
                let Ok((me, _)) = player.single() else { return };
                let (side, n, far) = match v {
                    "ui-meet-hunter" => (Side::Hunter, 1, 60.0),
                    "ui-meet-smuggler" => (Side::Smuggler, 1, 60.0),
                    "ui-meet-muster" => (Side::Muster, 1, 60.0),
                    "ui-meet-reeds" => (Side::Reeds, 3, 90.0),
                    "ui-meet-coil" => (Side::Coil, 1, 220.0),
                    _ => (Side::Shard, 2, 70.0),
                };
                for i in 0..n {
                    let at = Transform::from_translation(me.translation + me.forward() * far + me.right() * (16.0 - i as f32 * 30.0) + Vec3::Y * (4.0 + i as f32 * 9.0)).looking_to(*me.right() - *me.forward() * 0.5, Vec3::Y);
                    let ship = spawn_ship(&mut commands, &models, &fx, Pilot::stock(side, 0.5), at, Vec3::ZERO);
                    commands.entity(ship).insert(Mind::Cruise(at.translation + at.forward() * 5000.0));
                    target.0 = Some(ship);
                }
            }
            ("ui-tour", 1) => {
                life.0.credits = 5_000;
                out.write(Do::Order(Order::Fit(crate::career::Fitting::Pilot)));
                out.write(Do::Order(Order::Buy(crate::market::GoodId::Flour, 10)));
            }
            ("ui-tour", 2) => {
                let near = drift.0.in_range(life.0.system, life.0.ship.fuel);
                // APEX_SYSTEM is the kind of station to visit, counted as in `Harbour::ALL`.
                let kind = dev.system.and_then(|k| Harbour::ALL.get(k).copied());
                course.to = near.iter().find(|i| kind.is_none_or(|k| drift.0.systems[**i].harbour() == k)).or(near.first()).copied();
                info!("tour: {} crates, {} credits, bound for {:?}", life.0.ship.loaded(), life.0.credits, course.to);
                out.write(Do::Launch);
            }
            // Jumps to the nearest wreck and helps itself to what is left.
            ("ui-wreck" | "ui-full", 1) => {
                let Some((from, to)) = salvage_route(&life.0, &drift) else {
                    error!("No reachable wreck with cargo for seed {}", life.0.seed);
                    return;
                };
                life.0.system = from;
                arrive.write(Arrive(from));
                course.to = Some(to);
                out.write(Do::Launch);
            }
            ("ui-cockpit", 2) => hands.cockpit = true,
            ("ui-radar", 2) => traffic.calm = true,
            // Nobody here has a mind, so they all stay where they are put: right, up and ahead of the ship.
            ("ui-radar", 3 | 23) => {
                let Ok((me, _)) = player.single() else { return };
                let quiet = [(Side::Hauler, [-1900.0, 700.0, 2600.0]), (Side::Warden, [1500.0, -600.0, 900.0]), (Side::Reeds, [-2600.0, -500.0, -900.0]), (Side::Smuggler, [450.0, 0.0, 200.0]), (Side::Smuggler, [2600.0, 0.0, 2600.0])];
                let raid = [(Side::Raider, [-500.0, 420.0, 900.0]), (Side::Raider, [800.0, -380.0, -500.0]), (Side::Raider, [-300.0, 60.0, -1000.0]), (Side::Raider, [2600.0, 300.0, 700.0])];
                for (side, [right, up, ahead]) in if step == 3 { quiet.to_vec() } else { raid.to_vec() } {
                    let at = me.translation + me.right() * right + me.up() * up + me.forward() * ahead;
                    spawn_ship(&mut commands, &models, &fx, Pilot::stock(side, 0.0), Transform::from_translation(at), Vec3::ZERO);
                }
                for (i, x) in [-420.0, 380.0].into_iter().enumerate().filter(|_| step == 3) {
                    commands.spawn((Pod(i), Motion::default(), Transform::from_translation(me.translation + me.right() * x + me.forward() * 700.0)));
                }
            }
            ("ui-raid", 3) => (traffic.least, traffic.raid_in) = (3, 0.0),
            ("ui-hired", 1) => {
                life.0.credits = 5_000;
                out.write(Do::Order(Order::Fit(crate::career::Fitting::Pilot)));
            }
            ("ui-hired", 2) => { out.write(Do::Launch); }
            ("ui-warn", 2) => traffic.calm = true,
            // Lances at 3.6 s, shield at 7.6 s, hull at 13.6 s, fuel at 15.6 s and everything at 17.6 s.
            ("ui-warn", 7 | 17 | 32 | 37 | 42) => {
                let Ok(mut ship) = hulls.single_mut() else { return };
                if matches!(step, 7 | 42) {
                    ship.overheat();
                }
                if matches!(step, 17 | 42) {
                    ship.drain_shield();
                }
                if step == 32 {
                    ship.damage_hull(78.0);
                }
                if step == 37 {
                    life.0.ship.fuel = 0.9;
                }
            }
            // The nearest system that takes three jumps, by way of the chart.
            ("ui-course", 1) => {
                let to = (0..drift.0.systems.len()).find(|to| drift.0.route(life.0.system, *to, life.0.ship.range()).is_some_and(|r| r.len() == 4));
                out.write(Do::Open(Sheet::Chart));
                out.write(Do::Pick(to.expect("there is one")));
            }
            ("ui-course", 3) => { out.write(Do::Plot); }
            ("ui-shuttle", 1) => {
                traffic.calm = true;
                out.write(Do::Launch);
            }
            ("ui-course", 4) => { out.write(Do::Launch); }
            ("ui-full", 2) => { life.0.ship.hold[0] += life.0.ship.space().saturating_sub(life.0.ship.loaded()); }
            ("ui-pause", 4) => { out.write(Do::Open(Sheet::Pause)); }
            ("ui-cover", 3) => {
                let Some((me, ..)) = ships.iter().find(|s| *s.3 == Side::Player) else { return };
                let centre = crate::scene::STATION;
                let offset = Vec3::new(200.0, 26.0, 36.0);
                let at = Transform::from_translation(centre + offset).looking_at(centre, Vec3::Y);
                commands.entity(me).insert((at, Motion::default()));
                let behind = Transform::from_translation(centre - offset).looking_at(centre, Vec3::Y);
                target.0 = Some(spawn_ship(&mut commands, &models, &fx, Pilot::stock(Side::Warden, 1.0), behind, Vec3::ZERO));
                hands.throttle = 0.0;
                hands.auto = Some(Stick { fire: true, ..default() });
            }
            ("ui-station-hit", 2) => traffic.raid_in = f32::MAX,
            // Two runs at full throttle, at 2 and 5.6 s, then a calm place to shoot from at 8.8 s.
            ("ui-station-hit", 3 | 12 | 20) => {
                let Some((me, ..)) = ships.iter().find(|s| *s.3 == Side::Player) else { return };
                let centre = crate::scene::STATION;
                let ramming = step < 20;
                let at = Transform::from_translation(centre + Vec3::new(200.0, 26.0, 36.0) * if ramming { 1.6 } else { 1.0 }).looking_at(centre, Vec3::Y);
                commands.entity(me).insert((at, Motion { velocity: if ramming { at.forward() * 160.0 } else { Vec3::ZERO }, ..default() }));
                hands.throttle = if ramming { 1.0 } else { 0.0 };
                hands.auto = Some(Stick { throttle: hands.throttle, fire: !ramming, ..default() });
            }
            ("ui-fight" | "ui-heavy", 3) => {
                let Ok((me, _)) = player.single() else { return };
                let heavy = view == "ui-heavy";
                if heavy && let Ok(mut ship) = hulls.single_mut() {
                    ship.reinforce_shield(2000.0);
                }
                let offset = if heavy { 560.0 } else { 60.0 };
                for i in 0..if heavy { 8 } else { 2 } {
                    let skill = [0.35, 0.6][i % 2];
                    let at = Transform::from_translation(me.translation + me.forward() * 700.0 + me.right() * (i as f32 * 160.0 - offset)).looking_at(me.translation, Vec3::Y);
                    let ship = spawn_ship(&mut commands, &models, &fx, Pilot::stock(Side::Raider, skill), at, at.forward() * 100.0);
                    commands.entity(ship).insert(Mind::Hunt);
                }
            }
            _ => {}
        }
    }
    if view == "ui-radar" {
        hands.auto = Some(Stick::default());
        hands.throttle = 0.0;
    }
    // Alternate stopping a job while it runs and releasing an already prepared sky.
    if view == "ui-shuttle" && let Ok((me, _)) = player.single() {
        let jumps = life.0.record.jumps;
        hands.auto = Some(Stick { throttle: 1.0, boost: jumps == 0, ..default() });
        match course.leap {
            Leap::Idle if me.translation.length() > 750.0 && traffic.clock > 2.0 => {
                life.0.ship.fuel = life.0.ship.range();
                let home = dev.system.unwrap_or(crate::galaxy::HOME);
                let Some(&away) = drift.0.in_range(home, life.0.ship.fuel).first() else { return };
                let to = if life.0.system == home { away } else { home };
                course.to = Some(to);
                course.leap = Leap::Charging(0.0);
            }
            Leap::Charging(t) if dev.cancelled_at != Some(jumps) && t >= if jumps.is_multiple_of(2) { 0.02 } else { 1.5 } => {
                dev.cancelled_at = Some(jumps);
                course.leap = Leap::Idle;
                eprintln!("APEX_SHUTTLE cancelled after {t:.3}s at jump {jumps}");
            }
            _ => {}
        }
    }
    // Jumps on as soon as the way is clear. Where the fuel does not reach, it waits a while and then gets some for nothing.
    if view == "ui-course" && let Ok((me, _)) = player.single() {
        hands.auto = Some(if traffic.stopped() { Stick::default() } else { Stick { throttle: 1.0, boost: life.0.record.jumps == 0, ..default() } });
        if let (Leap::Idle, Some(to)) = (course.leap, course.to) && me.translation.length() > 750.0 && traffic.clock > 5.0 {
            if life.0.can_jump(&drift.0, to).is_ok() {
                course.leap = Leap::Charging(0.0);
            } else if traffic.clock > 9.0 {
                life.0.ship.fuel = life.0.ship.range();
            }
        }
    }
    if view == "ui-hired" && !hands.hired && player.single().is_ok() {
        hands.auto = Some(Stick { throttle: 1.0, ..default() });
    }
    if view == "ui-tour" {
        for deed in deeds.read() {
            info!("tour: {deed:?} at {now:.1} s, system {}, {} crates, {} credits", life.0.system, life.0.ship.loaded(), life.0.credits);
            if *deed == Deed::Berthed {
                out.write(Do::Order(Order::SellAll(crate::market::GoodId::Flour)));
            }
        }
        if let Ok((me, motion)) = player.single() {
            let jumped = life.0.record.jumps > 0;
            hands.auto = Some(if traffic.stopped() { Stick::default() } else if jumped { crate::play::docking::berth_pilot(me, motion) } else { Stick { throttle: 1.0, boost: true, ..default() } });
            if !jumped && course.leap == Leap::Idle && me.translation.length() > 750.0 {
                course.leap = Leap::Charging(0.0);
            }
        }
    }
    for n in said.read() {
        info!("note at {now:.1} s: {}", n.0);
    }
    // Stands still for the patrol, or does not.
    if matches!(view.as_str(), "ui-board" | "ui-flee" | "ui-bribe" | "ui-dump") && player.single().is_ok() {
        let run = view == "ui-flee" || traffic.check == Check::Unseen;
        hands.throttle = if run { 0.6 } else { 0.0 };
        // Looks at whoever is coming aboard.
        let guest = match traffic.check { Check::Hailed { by, .. } | Check::Aboard { by, .. } => ships.iter().find(|s| s.0 == by).map(|s| s.1.translation), _ => None };
        let turn = match (guest, player.single()) { (Some(at), Ok((me, motion))) if !run => flight::steer(me, motion.spin, at).0, _ => Vec3::ZERO };
        hands.auto = Some(Stick { turn, throttle: hands.throttle, ..default() });
    }
    // Leaves with the convoy, jumps, and leads it in.
    if view == "ui-escort" && let Ok((me, motion)) = player.single() {
        let jumped = life.0.record.jumps > 0;
        let goal = if jumped { Vec3::new(0.0, 400.0, -1300.0) } else { Vec3::new(0.0, 300.0, -9000.0) };
        let (turn, _) = flight::steer(me, motion.spin, goal);
        hands.auto = Some(Stick { turn, throttle: 0.35, ..default() });
        if !jumped && course.leap == Leap::Idle && me.translation.length() > 750.0 {
            course.leap = Leap::Charging(0.0);
        }
    }
    if matches!(view.as_str(), "ui-wreck" | "ui-full") && let Ok((me, motion)) = player.single() {
        let jumped = life.0.record.jumps > 0;
        if !jumped && course.leap == Leap::Idle && me.translation.length() > 750.0 {
            course.leap = Leap::Charging(0.0);
        }
        let next = crates.iter().map(|t| t.translation).min_by(|a, b| a.distance(me.translation).total_cmp(&b.distance(me.translation)));
        let turn = next.filter(|_| jumped).map_or(Vec3::ZERO, |at| flight::steer(me, motion.spin, at).0);
        let throttle = next.map_or(1.0, |at| (at.distance(me.translation) / 900.0).clamp(0.12, 1.0));
        hands.auto = Some(Stick { turn, throttle: if jumped { throttle } else { 1.0 }, boost: !jumped, ..default() });
    }
    // Keeps whoever was met in front of the camera.
    if view.starts_with("ui-meet-") && let Ok((me, motion)) = player.single() && let Some((_, at, ..)) = target.0.and_then(|t| ships.get(t).ok()) {
        let (turn, _) = flight::steer(me, motion.spin, at.translation);
        let throttle = if at.translation.distance(me.translation) > 150.0 { 0.5 } else { 0.05 };
        hands.auto = Some(Stick { turn, throttle, ..default() });
        hands.throttle = throttle;
    }
    // A stand-in pilot who fights with the same brain the raiders use.
    if matches!(view.as_str(), "ui-fight" | "ui-heavy" | "ui-bounty" | "ui-rob") && let Ok((me, motion)) = player.single() {
        let prey = if view == "ui-rob" { Side::Hauler } else { Side::Raider };
        let foe = ships.iter().filter(|s| *s.3 == prey).min_by(|a, b| a.1.translation.distance(me.translation).total_cmp(&b.1.translation.distance(me.translation)));
        target.0 = foe.map(|f| f.0);
        let foe = foe.map(|f| flight::Foe { at: f.1.translation, velocity: f.2.velocity });
        let stick = foe.map_or(Stick { throttle: 0.5, ..default() }, |f| flight::think(Mind::Hunt, me, motion, Some(f), 1.0, 0.95, crate::play::SHOT_SPEED, time.delta_secs()).1);
        // A robber stops shooting once the shield is down.
        hands.auto = Some(Stick { fire: stick.fire && !(view == "ui-rob" && traffic.hinted), ..stick });
        hands.throttle = stick.throttle;
    }
}

/// Goes through the first flight, on the keyboard or with a made-up controller. Runs right after Bevy has read the real keys.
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
    traffic: Res<Traffic>,
    mut pad: ResMut<Pad>,
    (mut last, mut wait, mut pressed, mut taps): (Local<Option<usize>>, Local<f32>, Local<bool>, Local<usize>),
) {
    use KeyCode::*;
    let gamepad = dev.view.as_deref() == Some("ui-pad");
    let typist = dev.view.as_deref() == Some("ui-keys");
    if gamepad || dev.pad {
        pad.sim = Some(Reading::default());
    }
    if typist {
        for key in [ArrowLeft, ArrowRight, ArrowUp, ArrowDown, Enter, Tab, ShiftLeft, Escape, KeyM] {
            keys.release(key);
        }
    }
    // The other scenes only ever need one key, at the right moment.
    let press = match dev.view.as_deref() {
        Some("ui-learn" | "ui-pad" | "ui-keys") => None,
        Some("ui-rob") if traffic.hinted => Some(KeyG),
        Some("ui-bribe") if matches!(traffic.check, Check::Aboard { left, .. } if left < 4.0) => Some(KeyG),
        Some("ui-dump") if matches!(traffic.check, Check::Hailed { .. }) => Some(KeyC),
        Some("ui-hired") if player.single().is_ok_and(|(me, _)| me.translation.length() > 1200.0) => Some(KeyB),
        _ => return,
    };
    if let Some(key) = press {
        if !*pressed {
            keys.press(key);
        }
        *pressed = true;
        return;
    }
    let now = time.elapsed_secs();
    if *last != tutor.step {
        info!("lesson {:?} at {now:.1} s, passed {}", tutor.step.map(|s| s + 1), tutor.passed);
        *last = tutor.step;
        *wait = now + 1.0;
        keys.release_all();
        hands.auto = None;
        *taps = 0;
    }
    // Keys pressed before the first screen is there would be lost.
    if now < *wait || now < 2.0 {
        return;
    }
    let me = player.single().ok();
    let stick = Reading::sticks;
    // One button of the list after the other, or the keys that do the same. On the keyboard the ring first has to be
    // called, before the button with this number.
    let mut tap = |keys: &mut ButtonInput<KeyCode>, pad: &mut Pad, call: usize, list: &[Knob]| {
        let mut list = list.to_vec();
        if typist {
            list.insert(call, Knob::Down);
        }
        if let Some(knob) = list.get(*taps) {
            if typist {
                keys_of(*knob, false).iter().for_each(|key| keys.press(*key));
            } else {
                pad.sim = Some(Reading::default().hold(*knob, true));
            }
        }
        *taps += 1;
        *wait = now + 0.5;
    };
    let menus = gamepad || typist;
    match (tutor.step, me) {
        // To the settings, a page on to pick the other voice, two more and one back to go one step faster, back, and into the first flight.
        (None, _) if menus && !tutor.passed => {
            use Knob::*;
            tap(&mut keys, &mut pad, 0, &[Down, Down, Cross, R1, Down, Down, Down, Right, Cross, R1, R1, L1, Down, Right, Circle, Cross]);
        }
        (Some(0), _) if gamepad => pad.sim = Some(stick(Vec2::NEG_X, Vec2::ZERO)),
        (Some(1), _) if gamepad => pad.sim = Some(stick(Vec2::ZERO, Vec2::Y)),
        (Some(2), _) if gamepad => pad.sim = Some(Reading::default().hold(Knob::L2, true)),
        (Some(3), _) if gamepad => pad.sim = Some(stick(Vec2::Y, Vec2::ZERO).hold(Knob::L1, true)),
        (Some(6), _) if menus => tap(&mut keys, &mut pad, 1, &[Knob::Touchpad, Knob::Right, Knob::Cross]),
        (Some(7), Some((me, _))) if gamepad => {
            let clear = me.translation.length() > 720.0;
            hands.auto = (course.leap == Leap::Idle && !clear).then(|| Stick { throttle: 1.0, ..default() });
            pad.sim = Some(Reading::default().hold(Knob::Cross, course.to.is_some() && course.leap == Leap::Idle && clear));
        }
        (Some(9), _) if menus => tap(&mut keys, &mut pad, 0, &[Knob::Down, Knob::Cross]),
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
                out.write(Do::Pick(drift.0.in_range(life.0.system, life.0.ship.fuel)[0]));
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
        (Some(8), Some((me, motion))) => hands.auto = Some(crate::play::docking::berth_pilot(me, motion)),
        (Some(9), _) => {
            out.write(Do::Order(Order::Buy(crate::market::GoodId::Flour, 1)));
            *wait = now + 1.0;
        }
        _ => {}
    }
}
