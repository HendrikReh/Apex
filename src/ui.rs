//! Start screen, HUD, station, chart, dialogs and the end of a career.

mod pilots;

use bevy::{
    asset::RenderAssetUsages,
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    picking::hover::Hovered,
    prelude::*,
    render::{render_resource::{Extent3d, TextureDimension, TextureFormat}, renderer::RenderAdapterInfo},
    text::LetterSpacing,
    ui::{Pressed, UiTransform},
    ui_widgets::{Activate, Button},
    window::{CursorGrabMode, CursorOptions, WindowCloseRequested, WindowFocused},
};

use crate::{
    about,
    adrift::Craft,
    dev::Run,
    career::{Career, Fitting},
    flight::{self, Berth, Motion},
    market::{CAPTIVES, Counter, GOODS, LAWLESS},
    menu,
    pad::Pad,
    radar::{self, Blip, Scope, Spot},
    play::{Course, Cue, Deed, Hands, Leap, Life, Note, Player, Pod, SHOT_SPEED, Screen, Ship, Target, Traffic, gauges},
    duty::{Check, Quarry},
    folk::{Side, VISITORS, enemies},
    work::Job,
    scene::{Arrive, Drift, MainCamera, STATION},
    settings::{DISPLAYS, LOUDEST, Level, SWIFTEST, Set, Settings, Speaker},
    sky::Place,
    tutor::{LESSONS, Tutor},
    warn::{FAILING, Warning, warnings},
};

/// Blending is linear, so even two per cent of a sunlit hull shows through.
const INK: Color = Color::srgba(0.030, 0.034, 0.046, 0.988);
const INK_2: Color = Color::srgba(0.085, 0.094, 0.120, 0.96);
const INK_3: Color = Color::srgba(0.150, 0.165, 0.200, 1.0);
const LINE: Color = Color::srgba(0.80, 0.84, 0.92, 0.14);
const PAPER: Color = Color::srgb(0.93, 0.92, 0.88);
const MUTED: Color = Color::srgb(0.60, 0.63, 0.68);
const AMBER: Color = Color::srgb(1.0, 0.66, 0.24);
const TEAL: Color = Color::srgb(0.33, 0.86, 0.74);
const RED: Color = Color::srgb(1.0, 0.33, 0.24);
const DARK: Color = Color::srgb(0.05, 0.04, 0.02);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Sheet {
    #[default]
    None,
    Pause,
    Chart,
    About,
    Settings,
    Quit,
    Careers,
    Rename,
    Delete,
    Recover,
    NewPilot(Start),
    Retire,
    Failed(Pending),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Start {
    Lessons,
    Docked,
}

/// What to finish after the file operation succeeds. Never repeat a purchase on retry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pending {
    Stay,
    Launch,
    Quit,
    Retire,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Display,
    Sound,
    Controls,
    Difficulty,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Desk {
    #[default]
    Market,
    Yard,
    Jobs,
    /// Only there once there is something in it.
    Log,
}

#[derive(Message, Clone, Copy, PartialEq, Debug)]
pub enum Do {
    Begin,
    StartPilot,
    Train,
    Browse(bool),
    Rename,
    Delete,
    Recover,
    Duplicate,
    Retry,
    QuitUnsaved,
    Continue,
    Lessons,
    Open(Sheet),
    Close,
    ToTitle,
    Quit,
    Desk(Desk),
    Buy(usize, u32),
    Sell(usize, u32),
    Fit(Fitting),
    Service,
    Settle,
    /// Lets the captives in the hold walk out.
    Free,
    Take(u64),
    GiveUp(u64),
    /// Opens the chart with this system picked.
    Show(usize),
    Launch,
    Pick(usize),
    Plot,
    Zoom,
    Retire,
    Tab(Tab),
    Set(Set),
    /// Copies the details for a bug report.
    Report,
}

/// What is on top of the current screen.
#[derive(Resource, Default)]
pub struct Front {
    pub sheet: Sheet,
    /// Closing a menu consumes the whole frame, including any flight keys pressed with Return.
    covered: bool,
    pub desk: Desk,
    pub tab: Tab,
    pub picked: Option<usize>,
    /// The chart shows the whole Drift instead of the neighbourhood.
    wide: bool,
    /// Why the career ended, for the last screen.
    pub retired: bool,
    /// Bumped to redraw.
    stamp: u32,
    has_save: bool,
    pilots: pilots::Pilots,
    /// The day this career was last saved, to say what quitting would lose. None before its first berth.
    saved_day: Option<f32>,
    /// Whether the details for a bug report made it to the clipboard. None before anyone asked.
    copied: Option<bool>,
}

impl Front {
    /// This page of the station or the settings is the one on show.
    pub fn open(&self, page: Do) -> bool {
        page == Do::Tab(self.tab) || page == Do::Desk(self.desk)
    }
}

#[derive(Component)]
struct Root;
/// What a button does.
#[derive(Component)]
pub struct Act(pub Do);
/// A dialog. Nothing behind it can be pressed.
#[derive(Component)]
pub struct Modal;
#[derive(Component)]
struct Skin(Color, Color);

#[derive(Component, Clone, Copy, PartialEq)]
enum Live {
    Speed,
    Purse,
    Duty,
    Course,
    /// The next stop on a longer way.
    Leg,
    Berth,
    TargetName,
    LessonTitle,
    LessonText,
    LessonKeys,
    Rate,
    Picture,
}
#[derive(Component, Clone, Copy, PartialEq)]
enum Bar {
    Hull,
    Shield,
    Heat,
    Throttle,
    Fuel,
    TargetHull,
    TargetShield,
    Lesson,
}
#[derive(Component, Clone, Copy, PartialEq)]
enum Mark {
    Stick,
    Target,
    Lead,
    Station,
    Threat(usize),
    Crate(usize),
}
#[derive(Component)]
struct LogLine(usize);
#[derive(Component)]
struct WarnLine(usize);
/// One mark on the radar, and the stalk that ties it to the disc.
#[derive(Component)]
struct Dot(usize);
#[derive(Component)]
struct Stalk(usize);
/// How far the radar reaches.
#[derive(Component)]
struct Reach;

/// The shapes on the radar, drawn once and tinted later.
#[derive(Resource)]
struct Glyphs {
    blips: [Handle<Image>; Blip::ALL.len()],
    me: Handle<Image>,
}

#[derive(Resource, Default)]
struct Log(Vec<(String, f32)>);

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Controls;

pub fn uncovered(front: Res<Front>) -> bool {
    !front.covered && front.sheet == Sheet::None
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        controls(app);
        app.init_resource::<Log>()
            .add_systems(Startup, draw_glyphs)
            .add_systems(Startup, pilots::startup)
            .add_systems(Update, pilots::type_name.before(Controls))
            .add_systems(OnEnter(Screen::Docked), dock)
            .add_systems(OnEnter(Screen::Over), |mut front: ResMut<Front>| front.sheet = Sheet::None)
            .add_systems(Update, copy_report.after(Controls).before(redraw))
            .add_systems(Update, (grab_mouse, title_camera, redraw, menu::paint, live_text, bars, alert, marks, scan, log, skins).chain().after(Controls));
    }
}

pub(crate) fn controls(app: &mut App) {
    app.init_resource::<Front>()
        .init_resource::<menu::Ring>()
        .add_message::<Do>()
        .add_observer(on_activate)
        .add_systems(Update, (menu::steer, shortcuts, closing, act, looking_away, hold_time).chain().in_set(Controls));
}

fn on_activate(ev: On<Activate>, acts: Query<&Act>, mut out: MessageWriter<Do>, mut cues: MessageWriter<Cue>) {
    if let Ok(a) = acts.get(ev.entity) {
        out.write(a.0);
        cues.write(Cue::Click);
    }
}

fn shortcuts(keys: Res<ButtonInput<KeyCode>>, screen: Res<State<Screen>>, front: Res<Front>, course: Res<Course>, mut out: MessageWriter<Do>) {
    let flying = *screen.get() == Screen::Flight;
    if keys.just_pressed(KeyCode::Escape) {
        match front.sheet {
            Sheet::None if flying => out.write(Do::Open(Sheet::Pause)),
            Sheet::None if *screen.get() == Screen::Title => out.write(Do::Open(Sheet::Quit)),
            Sheet::None => return,
            _ => out.write(Do::Close),
        };
    }
    // Where every Mac program keeps them.
    if keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight]) && keys.just_pressed(KeyCode::Comma) && matches!(front.sheet, Sheet::None | Sheet::Pause) {
        out.write(Do::Open(Sheet::Settings));
    }
    if keys.just_pressed(KeyCode::KeyM) && (flying || *screen.get() == Screen::Docked) && !matches!(course.leap, Leap::Tunnel(..)) {
        match front.sheet {
            Sheet::Chart => out.write(Do::Close),
            Sheet::None => out.write(Do::Open(Sheet::Chart)),
            _ => return,
        };
    }
}

/// Whoever switches to another program in mid-flight finds the ship where they left it.
fn looking_away(
    mut focus: MessageReader<WindowFocused>,
    screen: Res<State<Screen>>,
    mut front: ResMut<Front>,
    pad: Res<Pad>,
    mut had: Local<bool>,
    mut hint: MessageWriter<Note>,
) {
    let lost = *had && !pad.here;
    *had = pad.here;
    let mut away = false;
    for event in focus.read() {
        away |= !event.focused;
    }
    if *screen.get() == Screen::Flight && front.sheet == Sheet::None && (away || lost) {
        front.sheet = Sheet::Pause;
        if lost {
            hint.write(Note("The controller is gone. Mouse and keyboard fly the ship as well.".into()));
        }
    }
}

/// The window's close button, "Quit Apex" and Cmd+Q ask, like everything else that ends the game. A second press means it.
fn closing(mut asked: MessageReader<WindowCloseRequested>, front: Res<Front>, mut out: MessageWriter<Do>) {
    if asked.read().next().is_some() {
        out.write(if front.sheet == Sheet::Quit { Do::Quit } else { Do::Open(Sheet::Quit) });
    }
}

fn dock(life: Res<Life>, mut front: ResMut<Front>, run: Res<Run>) {
    front.sheet = Sheet::None;
    front.desk = Desk::Market;
    checkpoint(&life, &mut front, &run, Pending::Stay);
}

fn checkpoint(life: &Life, front: &mut Front, run: &Run, pending: Pending) -> bool {
    save(life, front, run, pending, false)
}

fn save(life: &Life, front: &mut Front, run: &Run, pending: Pending, trade: bool) -> bool {
    if !front.pilots.training && let Some(folder) = run.folder() {
        let result = front.pilots.checkpoint(folder, &life.0, pending, trade);
        if let Err(e) = result {
            error!("career operation {pending:?} failed: {e}");
            front.sheet = Sheet::Failed(pending);
            return false;
        }
        front.has_save = pending != Pending::Retire;
        if front.has_save {
            front.saved_day = Some(life.0.day);
        }
    }
    front.sheet = Sheet::None;
    true
}

impl Sheet {
    /// A stale button from behind a dialog can still send an activation.
    fn accepts(self, action: Do) -> bool {
        match (self, action) {
            (Sheet::Failed(Pending::Retire), Do::Close) => true,
            (Sheet::Failed(_), Do::Retry) => true,
            (Sheet::Failed(pending), Do::QuitUnsaved) => pending != Pending::Retire,
            (Sheet::Failed(_), _) => false,
            (_, Do::Retry | Do::QuitUnsaved) => false,
            (_, Do::Open(Sheet::Quit) | Do::Close) => true,
            (_, Do::StartPilot) => matches!(self, Sheet::NewPilot(_)),
            (_, Do::Train) => self == Sheet::NewPilot(Start::Lessons),
            (_, Do::Open(Sheet::Delete | Sheet::Recover | Sheet::Rename) | Do::Browse(_)) => self == Sheet::Careers,
            (_, Do::Rename) => self == Sheet::Rename,
            (_, Do::Delete) => self == Sheet::Delete,
            (_, Do::Recover) => self == Sheet::Recover,
            (Sheet::Careers, Do::Continue) => true,
            (_, Do::Retire) => self == Sheet::Retire,
            (_, Do::Quit) => self == Sheet::Quit,
            (Sheet::Pause, Do::ToTitle | Do::Open(Sheet::About | Sheet::Settings)) => true,
            (Sheet::Settings, Do::Tab(_) | Do::Set(_)) => true,
            (Sheet::Chart, Do::Pick(_) | Do::Plot | Do::Zoom) => true,
            (Sheet::About, Do::Report) => true,
            _ => self == Sheet::None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn act(
    run: Res<Run>,
    mut todo: MessageReader<Do>,
    mut front: ResMut<Front>,
    mut life: ResMut<Life>,
    mut drift: ResMut<Drift>,
    mut course: ResMut<Course>,
    mut tutor: ResMut<Tutor>,
    mut settings: ResMut<Settings>,
    screen: Res<State<Screen>>,
    mut next: ResMut<NextState<Screen>>,
    time: Res<Time<Real>>,
    mut arrivals: MessageWriter<Arrive>,
    mut exit: MessageWriter<AppExit>,
    mut cues: MessageWriter<Cue>,
    mut notes: MessageWriter<Note>,
    mut deeds: MessageWriter<Deed>,
) {
    let initial = front.sheet;
    front.covered = initial != Sheet::None;
    for what in todo.read().copied() {
        // The confirmation must already have been on screen when the input arrived.
        let confirm = matches!(what, Do::StartPilot | Do::Train | Do::Delete | Do::Recover | Do::Rename | Do::Retry | Do::QuitUnsaved | Do::Retire | Do::Quit);
        if !front.sheet.accepts(what) || (front.sheet != initial && confirm) {
            continue;
        }
        front.covered |= front.sheet != Sheet::None;
        front.stamp += 1;
        let docked = *screen.get() == Screen::Docked;
        let mut begin = |life: &mut Life, drift: &mut Drift, career: Career| {
            if drift.0.systems.is_empty() || life.0.seed != career.seed {
                drift.0 = crate::galaxy::Galaxy::new(career.seed, crate::career::SYSTEMS);
            }
            arrivals.write(Arrive(career.system));
            life.0 = career;
        };
        match what {
            Do::Begin | Do::Lessons | Do::StartPilot | Do::Train if *screen.get() == Screen::Title => {
                let start = match (what, front.sheet) {
                    (Do::StartPilot | Do::Train, Sheet::NewPilot(start)) => start,
                    (Do::Lessons, _) => Start::Lessons,
                    _ => Start::Docked,
                };
                if (front.has_save || front.pilots.returning()) && matches!(what, Do::Begin | Do::Lessons) {
                    front.sheet = Sheet::NewPilot(start);
                    continue;
                }
                front.pilots.training = what == Do::Train;
                front.has_save = false;
                front.pilots.message = None;
                let seed = run.seed(time.elapsed());
                begin(&mut life, &mut drift, Career::new(seed));
                *tutor = if start == Start::Lessons { Tutor::start() } else { Tutor::default() };
                *course = default();
                front.sheet = Sheet::None;
                front.retired = false;
                front.saved_day = None;
                next.set(if start == Start::Lessons { Screen::Flight } else { Screen::Docked });
                break;
            }
            Do::Continue if matches!(screen.get(), Screen::Title | Screen::Over) && front.has_save => {
                let Some(root) = run.folder() else { continue };
                let sheet = front.sheet;
                match front.pilots.resume(root, sheet) {
                    Ok(career) => {
                        if let Some(p) = &front.pilots.active { settings.level = p.level; }
                        front.saved_day = Some(career.day);
                        begin(&mut life, &mut drift, career);
                        *tutor = default();
                        *course = default();
                        front.sheet = Sheet::None;
                        next.set(Screen::Docked);
                        break;
                    }
                    Err(e) => {
                        warn!("could not open pilot: {e}");
                        front.pilots.message = Some("Could not open this pilot. Check Careers and other open games.");
                    }
                }
            }
            Do::Open(Sheet::Rename | Sheet::Delete | Sheet::Recover) | Do::Browse(_) | Do::Rename | Do::Delete | Do::Recover => {
                front.manage(&run, what);
            }
            Do::Duplicate if docked && !front.pilots.training && front.pilots.writer.is_some() => {
                if let Some(root) = run.folder() && let Some(p) = &front.pilots.active {
                    let line = match crate::profiles::duplicate(root, p, &life.0) {
                        Ok(_) => "Copy saved. You are still flying the original.",
                        Err(_) => "Could not save a copy.",
                    };
                    notes.write(Note(line.into()));
                }
            }
            Do::Open(sheet) => {
                if sheet == Sheet::Careers {
                    if *screen.get() != Screen::Title { continue; }
                    front.refresh(&run);
                }
                front.sheet = sheet;
                front.copied = None;
                if sheet == Sheet::Chart {
                    front.picked = course.goal.or(course.to);
                }
            }
            Do::Close => front.sheet = match front.sheet {
                Sheet::Rename | Sheet::Delete | Sheet::Recover => Sheet::Careers,
                Sheet::About | Sheet::Settings if *screen.get() == Screen::Flight => Sheet::Pause,
                _ => Sheet::None,
            },
            Do::ToTitle => {
                *tutor = default();
                front.sheet = Sheet::None;
                front.pilots.writer = None;
                front.pilots.active = None;
                front.pilots.training = false;
                settings.level = front.pilots.level;
                front.refresh(&run);
                next.set(Screen::Title);
                break;
            }
            Do::QuitUnsaved => { exit.write(AppExit::Success); }
            Do::Quit if !docked => { exit.write(AppExit::Success); }
            Do::Launch | Do::Quit | Do::Retire | Do::Retry if docked => {
                let pending = match (what, front.sheet) {
                    (Do::Retry, Sheet::Failed(pending)) => pending,
                    (Do::Launch, _) => Pending::Launch,
                    (Do::Quit, _) => Pending::Quit,
                    (Do::Retire, _) if life.0.may_retire() && !front.pilots.training => Pending::Retire,
                    _ => continue,
                };
                if checkpoint(&life, &mut front, &run, pending) {
                    match pending {
                        Pending::Stay => {}
                        Pending::Launch => next.set(Screen::Flight),
                        Pending::Quit => { exit.write(AppExit::Success); }
                        Pending::Retire => {
                            front.retired = true;
                            front.has_save = false;
                            next.set(Screen::Over);
                        }
                    }
                }
            }
            Do::Desk(d) => front.desk = d,
            Do::Buy(..) | Do::Sell(..) | Do::Fit(_) | Do::Service | Do::Settle | Do::Free if docked => {
                let mut refused = None;
                match what {
                    Do::Buy(good, n) => {
                        for _ in 0..n {
                            if let Err(e) = life.0.buy(&drift.0, good) {
                                refused = Some(e);
                                break;
                            }
                            deeds.write(Deed::Traded);
                        }
                    }
                    Do::Sell(good, n) => {
                        for _ in 0..n.min(life.0.hold[good]).max(1) {
                            if let Err(e) = life.0.sell(&drift.0, good) {
                                refused = Some(e);
                                break;
                            }
                            deeds.write(Deed::Traded);
                        }
                    }
                    Do::Fit(f) => refused = life.0.fit(f).err(),
                    Do::Settle => refused = life.0.settle().err(),
                    Do::Free => {
                        let n = life.0.set_free();
                        notes.write(Note(if n == 1 { "One of them stays at the lock for a moment, looking back at your ship.".into() } else { format!("{n} people walk out into the light. Nobody asks what they cost.") }));
                    }
                    _ => {
                        life.0.service();
                    }
                }
                match refused {
                    Some(e) => {
                        notes.write(Note(e.text().into()));
                        cues.write(Cue::Deny);
                    }
                    None => {
                        cues.write(Cue::Coin);
                    }
                }
                save(&life, &mut front, &run, Pending::Stay, matches!(what, Do::Buy(..) | Do::Sell(..)));
            }
            Do::Take(id) if docked => {
                match life.0.accept(&drift.0, id) {
                    Some(why) => {
                        notes.write(Note(why.into()));
                        cues.write(Cue::Deny);
                    }
                    None => {
                        cues.write(Cue::Coin);
                    }
                }
                checkpoint(&life, &mut front, &run, Pending::Stay);
            }
            Do::GiveUp(id) if docked => {
                life.0.drop_job(id);
                checkpoint(&life, &mut front, &run, Pending::Stay);
            }
            Do::Show(system) => {
                front.sheet = Sheet::Chart;
                front.picked = Some(system);
            }
            Do::Pick(i) => front.picked = Some(i),
            Do::Zoom => front.wide = !front.wide,
            Do::Tab(tab) => front.tab = tab,
            Do::Set(change) => {
                if let Err(e) = front.pilots.change(&run, &mut settings, change) {
                    warn!("could not keep the settings: {e}");
                }
            }
            Do::Plot => {
                // Without a way there the old course stays.
                if let Some(goal) = front.picked.filter(|to| drift.0.route(life.0.system, *to, life.0.range()).is_some_and(|r| r.len() > 1)) {
                    course.plot(&drift.0, life.0.system, Some(goal), life.0.range());
                    notes.write(Note(format!("Course set for {}, {}.", drift.0.systems[goal].name, course.jumps())));
                    front.sheet = Sheet::None;
                }
            }
            _ => {}
        }
    }
}

/// Puts what a bug report needs on the clipboard. It goes nowhere else.
#[allow(clippy::too_many_arguments)]
fn copy_report(
    run: Res<Run>,
    mut todo: MessageReader<Do>,
    mut front: ResMut<Front>,
    mut clipboard: ResMut<Clipboard>,
    graphics: Option<Res<RenderAdapterInfo>>,
    picture: Option<Res<crate::picture::Picture>>,
    stats: Res<DiagnosticsStore>,
    settings: Res<Settings>,
    screen: Res<State<Screen>>,
    life: Res<Life>,
    drift: Res<Drift>,
    pad: Res<Pad>,
) {
    if !todo.read().any(|d| *d == Do::Report) || front.sheet != Sheet::About {
        return;
    }
    let mut more: Vec<_> = picture.map(|p| ("Picture", p.describe())).into_iter().collect();
    more.push(("Settings", settings.describe()));
    more.extend(pad.here.then(|| ("Controller", "connected".to_string())));
    // With the galaxy and the system, the place can be visited again.
    let place = match screen.get() { Screen::Title => None, Screen::Flight => Some("in flight"), Screen::Docked => Some("at the station"), Screen::Over => Some("career over") };
    more.extend(place.map(|at| ("Place", format!("galaxy {}, system {} ({}), day {:.0}, {at}", life.0.seed, life.0.system, drift.0.systems[life.0.system].name, life.0.day + 1.0))));
    let frame = stats.get(&FrameTimeDiagnosticsPlugin::FRAME_TIME).and_then(|d| d.average());
    let report = about::report(graphics.as_deref(), frame, &more);
    front.copied = Some(if run.folder().is_none() {
        // Test runs keep their hands off the clipboard too.
        info!("report:\n{report}");
        true
    } else {
        clipboard.set_text(report).inspect_err(|e| warn!("could not copy: {e:?}")).is_ok()
    });
}

/// Menus stop the clock.
fn hold_time(front: Res<Front>, screen: Res<State<Screen>>, mut time: ResMut<Time<Virtual>>) {
    let hold = *screen.get() == Screen::Flight && front.sheet != Sheet::None;
    if hold != time.is_paused() {
        if hold { time.pause() } else { time.unpause() }
    }
}

fn grab_mouse(front: Res<Front>, screen: Res<State<Screen>>, mut cursor: Query<&mut CursorOptions>, windows: Query<&Window>) {
    let focused = windows.iter().any(|w| w.focused);
    let hold = *screen.get() == Screen::Flight && front.sheet == Sheet::None && focused;
    for mut c in &mut cursor {
        if c.visible == hold {
            c.visible = !hold;
            c.grab_mode = if hold { CursorGrabMode::Locked } else { CursorGrabMode::None };
        }
    }
}

/// Title and station screens look on from outside.
fn title_camera(dev: Res<crate::dev::Dev>, time: Res<Time<Real>>, screen: Res<State<Screen>>, place: Option<Res<Place>>, mut camera: Query<&mut Transform, With<MainCamera>>) {
    let (Some(place), Ok(mut at), false) = (place, camera.single_mut(), dev.posing()) else { return };
    let t = time.elapsed_secs();
    let sun = place.to_sun.with_y(0.0).normalize();
    match screen.get() {
        Screen::Title | Screen::Over => {
            // Station in front, planet behind it, both lit from the side.
            let back = -(place.planet.normalize()).with_y(0.0).normalize();
            let from = STATION + (Quat::from_rotation_y((t * 0.02).sin() * 0.30) * (back + sun * 0.45).normalize()) * 460.0 + Vec3::Y * 95.0;
            *at = Transform::from_translation(from).looking_at(STATION + Vec3::Y * 10.0, Vec3::Y);
            // Leaves room for the menu on the left.
            at.rotate_local_y(0.30);
        }
        Screen::Docked => {
            let from = STATION + Vec3::new(36.0 + (t * 0.05).sin() * 6.0, 17.0, -245.0);
            *at = Transform::from_translation(from).looking_at(STATION + Vec3::new(6.0, 0.0, -90.0), Vec3::Y);
        }
        Screen::Flight => {}
    }
}

// --- building blocks ----------------------------------------------------------

fn font(families: &str, size: f32, weight: u16) -> TextFont {
    TextFont { font: FontSource::families(families), font_size: FontSize::Px(size), weight: FontWeight(weight), ..default() }
}
fn head(size: f32) -> TextFont {
    font("'Avenir Next Condensed', 'Helvetica Neue', sans-serif", size, 600)
}
fn body(size: f32) -> TextFont {
    font("'Avenir Next', 'Helvetica Neue', sans-serif", size, 500)
}
fn bold(size: f32) -> TextFont {
    font("'Avenir Next', 'Helvetica Neue', sans-serif", size, 700)
}
fn text(s: impl Into<String>, font: TextFont, color: Color) -> impl Bundle {
    (Text::new(s), font, TextColor(color), Pickable::IGNORE)
}
fn row(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: px(gap), ..default() }
}
fn col(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(gap), ..default() }
}
fn pad(x: f32, y: f32) -> UiRect {
    UiRect::axes(px(x), px(y))
}
fn panel(node: Node) -> impl Bundle {
    (Node { border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..node }, BackgroundColor(INK), BorderColor::all(LINE))
}
fn button(what: Do, node: Node, rest: Color, hot: Color) -> impl Bundle {
    (
        Button,
        Act(what),
        Hovered::default(),
        Skin(rest, hot),
        Node {
            align_items: AlignItems::Center,
            justify_content: if node.justify_content == JustifyContent::Default { JustifyContent::Center } else { node.justify_content },
            border_radius: BorderRadius::all(px(3)),
            ..node
        },
        BackgroundColor(rest),
    )
}
fn plain(p: &mut ChildSpawnerCommands, label: &str, what: Do) {
    p.spawn(button(what, Node { padding: pad(18.0, 9.0), ..default() }, INK_2, INK_3)).with_child((text(label, bold(16.0), PAPER), TextLayout::no_wrap()));
}
fn strong(p: &mut ChildSpawnerCommands, label: &str, what: Do) {
    p.spawn(button(what, Node { padding: pad(20.0, 9.0), ..default() }, AMBER, Color::srgb(1.0, 0.78, 0.46))).with_child((text(label, bold(16.0), DARK), TextLayout::no_wrap()));
}
fn faint(p: &mut ChildSpawnerCommands, label: &str) {
    p.spawn((Node { padding: pad(18.0, 9.0), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(INK_2.with_alpha(0.5)))).with_child((text(label, bold(16.0), MUTED.with_alpha(0.6)), TextLayout::no_wrap()));
}
fn dialog(p: &mut ChildSpawnerCommands, width: f32, fill: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn((
        Modal,
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.01, 0.62)),
        GlobalZIndex(10),
    ))
    .with_children(|p| {
        p.spawn(panel(Node { width: px(width), padding: pad(38.0, 32.0), ..col(20.0) })).with_children(fill);
    });
}
fn credits(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    format!("{}{out}", if n < 0 { "-" } else { "" })
}

// --- screens --------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn redraw(
    mut commands: Commands,
    old: Query<Entity, With<Root>>,
    screen: Res<State<Screen>>,
    front: Res<Front>,
    life: Res<Life>,
    drift: Res<Drift>,
    tutor: Res<Tutor>,
    settings: Res<Settings>,
    course: Res<Course>,
    graphics: Option<Res<RenderAdapterInfo>>,
    dev: Res<crate::dev::Dev>,
    pad: Res<Pad>,
    glyphs: Res<Glyphs>,
    mut last: Local<Option<(Screen, Sheet, u32, Option<usize>, bool)>>,
) {
    let now = (*screen.get(), front.sheet, front.stamp, tutor.step, pad.here);
    if *last == Some(now) {
        return;
    }
    *last = Some(now);
    for e in &old {
        commands.entity(e).despawn();
    }
    if dev.posing() || dev.film.is_some() {
        return;
    }
    commands.spawn((Root, Pickable::IGNORE, Node { width: percent(100), height: percent(100), ..default() })).with_children(|p| {
        match screen.get() {
            Screen::Title => title(p, &front, pad.here),
            Screen::Flight => hud(p, tutor.step.is_some(), &glyphs),
            Screen::Docked => station(p, &front, &life.0, &drift, &tutor),
            Screen::Over => ending(p, &front, &life.0, &drift),
        }
        if settings.frame_rate {
            p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: percent(22), top: px(12), ..default() })).with_child((text("", body(14.0), MUTED), Live::Rate));
        }
        match front.sheet {
            Sheet::None => {}
            Sheet::Pause => pause(p, pad.here),
            Sheet::Chart => chart(p, &front, &life.0, &drift, &course),
            Sheet::About => about_dialog(p, graphics.as_deref(), front.copied),
            Sheet::Settings => settings_dialog(p, front.tab, &settings, pad.here),
            Sheet::Quit => quit_dialog(p, *screen.get(), &front, &life.0),
            Sheet::Careers | Sheet::Rename | Sheet::Delete | Sheet::Recover => pilots::dialog_for(p, &front),
            Sheet::NewPilot(start) => dialog(p, 600.0, |p| {
                let lessons = start == Start::Lessons;
                let (title, line) = if lessons {
                    ("First flight", "Training ends when you leave. A new pilot keeps a separate career from the first berth.")
                } else {
                    ("New pilot?", "You start at the station with a separate career. Your other pilots keep their ships.")
                };
                p.spawn(text(title, head(40.0), PAPER));
                p.spawn(text(line, body(17.0), PAPER));
                p.spawn(row(10.0)).with_children(|p| {
                    strong(p, "Cancel", Do::Close);
                    if lessons { plain(p, "Training", Do::Train); }
                    plain(p, "New pilot", Do::StartPilot);
                });
            }),
            Sheet::Failed(pending) => dialog(p, 600.0, |p| {
                let (title, line) = match pending {
                    Pending::Retire => ("Could not retire", "Your career is still open. Check the disk and try again."),
                    Pending::Launch => ("Could not save", "Still at the station. Retry to save and launch. Quitting now loses unsaved changes."),
                    Pending::Quit => ("Could not save", "Retry to save and quit. Quitting without saving loses unsaved changes."),
                    Pending::Stay => ("Could not save", "Check the disk and try again. Quitting now loses unsaved changes."),
                };
                p.spawn(text(title, head(40.0), PAPER));
                p.spawn(text(line, body(17.0), PAPER));
                p.spawn(row(10.0)).with_children(|p| {
                    if pending == Pending::Retire {
                        strong(p, "Stay", Do::Close);
                        plain(p, "Retry retirement", Do::Retry);
                    } else {
                        strong(p, "Retry", Do::Retry);
                        plain(p, "Quit without saving", Do::QuitUnsaved);
                    }
                });
            }),
            Sheet::Retire => dialog(p, 560.0, |p| {
                p.spawn(text("Hang up the gloves?", head(40.0), PAPER));
                p.spawn(text("There is no rank above yours. Retiring closes this career for good.", body(17.0), PAPER));
                p.spawn(row(10.0)).with_children(|p| {
                    strong(p, "Retire", Do::Retire);
                    plain(p, "One more run", Do::Close);
                });
            }),
        }
    });
}

/// One of several answers. The one that counts is lit.
fn choice(p: &mut ChildSpawnerCommands, label: &str, on: bool, what: Do) {
    if on { strong(p, label, what) } else { plain(p, label, what) }
}
fn setting(p: &mut ChildSpawnerCommands, label: &str, fill: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn(row(16.0)).with_children(|p| {
        p.spawn(Node { width: px(190), flex_shrink: 0.0, ..default() }).with_child(text(label, bold(17.0), PAPER));
        p.spawn(row(8.0)).with_children(fill);
    });
}
/// Steps from `low` to `high` in a row, lit up to where the setting stands.
fn steps(p: &mut ChildSpawnerCommands, label: &str, (low, high): (u8, u8), now: u8, set: impl Fn(u8) -> Set) {
    setting(p, label, |p| {
        p.spawn(row(3.0)).with_children(|p| {
            for v in low.max(1)..=high {
                let (rest, hot) = if v <= now { (TEAL, Color::srgb(0.55, 0.95, 0.82)) } else { (INK_3, MUTED) };
                p.spawn(button(Do::Set(set(v)), Node { width: px(30), height: px(24), ..default() }, rest, hot)).insert(Name::new(format!("{label} {v}")));
            }
        });
        if low == 0 {
            p.spawn(button(Do::Set(set(0)), Node { padding: pad(14.0, 7.0), margin: UiRect::left(px(8)), ..default() }, if now == 0 { AMBER } else { INK_2 }, if now == 0 { AMBER } else { INK_3 }))
                .insert(Name::new(format!("{label} off")))
                .with_child((text("Off", bold(15.0), if now == 0 { DARK } else { PAPER }), TextLayout::no_wrap()));
        }
    });
}
fn settings_dialog(p: &mut ChildSpawnerCommands, tab: Tab, s: &Settings, controller: bool) {
    let on_off = |p: &mut ChildSpawnerCommands, label: &str, now: bool, set: fn(bool) -> Set| {
        setting(p, label, |p| {
            for (word, v) in [("On", true), ("Off", false)] {
                let (rest, hot, ink) = if v == now { (AMBER, Color::srgb(1.0, 0.78, 0.46), DARK) } else { (INK_2, INK_3, PAPER) };
                // Read out loud, a bare "On" would not say what for.
                p.spawn((button(Do::Set(set(v)), Node { padding: pad(18.0, 9.0), ..default() }, rest, hot), Name::new(format!("{label}: {word}"))))
                    .with_child((text(word, bold(16.0), ink), TextLayout::no_wrap()));
            }
        });
    };
    dialog(p, 980.0, |p| {
        p.spawn(text("Settings", head(44.0), PAPER));
        p.spawn(row(8.0)).with_children(|p| {
            for (label, t) in [("Display", Tab::Display), ("Sound", Tab::Sound), ("Controls", Tab::Controls), ("Difficulty", Tab::Difficulty)] {
                choice(p, label, t == tab, Do::Tab(t));
            }
        });
        // As high as the longest page, so the dialog keeps still when turning to another.
        p.spawn(Node { min_height: px(476), ..col(22.0) }).with_children(|p| match tab {
            Tab::Display => {
                setting(p, "Show in", |p| {
                    choice(p, "Window", !s.full_screen, Do::Set(Set::FullScreen(false)));
                    choice(p, "Full screen", s.full_screen, Do::Set(Set::FullScreen(true)));
                });
                p.spawn(col(10.0)).with_children(|p| {
                    p.spawn(text("Resolution", bold(17.0), PAPER));
                    let mut list = vec![("Automatic", "Fits this display".to_string(), None)];
                    list.extend(DISPLAYS.iter().map(|(name, w, h)| (*name, format!("{w} × {h}"), Some(UVec2::new(*w, *h)))));
                    for three in list.chunks(3) {
                        p.spawn(row(8.0)).with_children(|p| {
                            for (name, size, value) in three {
                                let on = s.resolution == *value;
                                let node = Node { width: px(294), padding: pad(16.0, 9.0), justify_content: JustifyContent::SpaceBetween, ..default() };
                                p.spawn(button(Do::Set(Set::Resolution(*value)), node, if on { AMBER } else { INK_2 }, if on { AMBER } else { INK_3 })).with_children(|p| {
                                    p.spawn((text(*name, bold(16.0), if on { DARK } else { PAPER }), TextLayout::no_wrap()));
                                    p.spawn((text(size.clone(), body(15.0), if on { DARK } else { MUTED }), TextLayout::no_wrap()));
                                });
                            }
                        });
                    }
                    p.spawn((text("", body(16.0), PAPER), Live::Picture));
                });
                setting(p, "If it gets too much", |p| {
                    choice(p, "Keep it smooth", !s.every_pixel, Do::Set(Set::EveryPixel(false)));
                    choice(p, "Keep every pixel", s.every_pixel, Do::Set(Set::EveryPixel(true)));
                    let advice = if s.every_pixel { "Sharpest, but large sizes may stutter." } else { "Fewer pixels when needed. Text stays sharp." };
                    p.spawn(text(advice, body(16.0), MUTED)).insert(Node { margin: UiRect::left(px(10)), ..default() });
                });
                on_off(p, "Show frame rate", s.frame_rate, Set::FrameRate);
                on_off(p, "Shake when hit", s.shake, Set::Shake);
            }
            Tab::Sound => {
                steps(p, "Effects", (0, LOUDEST), s.effects_volume, Set::Effects);
                steps(p, "Music", (0, LOUDEST), s.music_volume, Set::Music);
                setting(p, "Ship's computer", |p| {
                    for who in Speaker::ALL {
                        choice(p, who.name(), s.speaker == who, Do::Set(Set::Speaker(who)));
                    }
                });
                if s.speaker != Speaker::Off {
                    steps(p, "Its volume", (1, LOUDEST), s.speaker_volume, Set::SpeakerVolume);
                }
                p.spawn(text(s.speaker.describe(), body(16.0), MUTED));
            }
            Tab::Controls => {
                steps(p, "Mouse speed", (1, SWIFTEST), s.mouse_speed, Set::MouseSpeed);
                if controller {
                    steps(p, "Stick speed", (1, SWIFTEST), s.stick_speed, Set::StickSpeed);
                    on_off(p, "Vibration, triggers", s.rumble, Set::Rumble);
                }
                setting(p, if controller { "Stick or mouse up" } else { "Mouse or arrow up" }, |p| {
                    choice(p, "Nose up", !s.flipped, Do::Set(Set::Flipped(false)));
                    choice(p, "Nose down", s.flipped, Do::Set(Set::Flipped(true)));
                });
                key_list(p, controller);
            }
            Tab::Difficulty => {
                for level in Level::ALL {
                    p.spawn(row(20.0)).with_children(|p| {
                        let on = s.level == level;
                        p.spawn(button(Do::Set(Set::Level(level)), Node { width: px(150), flex_shrink: 0.0, padding: pad(18.0, 11.0), ..default() }, if on { AMBER } else { INK_2 }, if on { AMBER } else { INK_3 }))
                            .with_child((text(level.name(), bold(17.0), if on { DARK } else { PAPER }), TextLayout::no_wrap()));
                        p.spawn(text(level.describe(), body(17.0), if on { PAPER } else { MUTED }));
                    });
                }
                p.spawn(text("Each pilot keeps a difficulty. Your last choice sets the next pilot’s level. Prices, pay and ranks stay the same.", body(16.0), MUTED));
            }
        });
        p.spawn(row(10.0)).with_children(|p| strong(p, "Close", Do::Close));
    });
}

fn title(p: &mut ChildSpawnerCommands, front: &Front, controller: bool) {
    p.spawn((
        Pickable::IGNORE,
        Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: px(620), height: percent(100), padding: UiRect::new(px(84), px(20), px(0), px(0)), justify_content: JustifyContent::Center, ..col(0.0) },
        BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.80), 0.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.0), 100.0)])),
    ))
    .with_children(|p| {
        p.spawn((text("APEX", head(168.0), PAPER), LetterSpacing::Px(14.0)));
        p.spawn((Node { width: px(76), height: px(3), margin: UiRect::new(px(6), px(0), px(-6), px(18)), ..default() }, BackgroundColor(AMBER)));
        p.spawn(text(about::TAGLINE, body(19.0), PAPER)).insert(Node { max_width: px(420), margin: UiRect::new(px(6), px(0), px(0), px(40)), ..default() });
        let entry = |p: &mut ChildSpawnerCommands, label: &str, what: Do, first: bool| {
            p.spawn(button(what, Node { width: px(300), padding: pad(18.0, 11.0), margin: UiRect::bottom(px(8)), justify_content: JustifyContent::FlexStart, ..default() }, if first { AMBER } else { INK }, if first { Color::srgb(1.0, 0.78, 0.46) } else { INK_3 }))
                .with_child(text(label, bold(19.0), if first { DARK } else { PAPER }));
        };
        if front.has_save {
            entry(p, "Continue", Do::Continue, true);
            entry(p, "New career", Do::Begin, false);
            entry(p, "First flight", Do::Lessons, false);
        } else {
            // Newcomers are pointed at the lessons.
            entry(p, "First flight", Do::Lessons, true);
            entry(p, "New career", Do::Begin, false);
        }
        entry(p, "Settings", Do::Open(Sheet::Settings), false);
        entry(p, "Careers", Do::Open(Sheet::Careers), false);
        entry(p, "About", Do::Open(Sheet::About), false);
        entry(p, "Quit", Do::Open(Sheet::Quit), false);
        if let Some(line) = front.pilots.message { p.spawn(text(line, body(16.0), AMBER)); }
        // Nothing else on this screen would show that it was found.
        if controller {
            p.spawn(text("Controller ready.\nD-pad moves, Cross selects, Circle goes back.", body(15.0), PAPER)).insert(Node { max_width: px(420), margin: UiRect::new(px(6), px(0), px(18), px(0)), ..default() });
        }
    });
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: px(26), bottom: px(20), ..default() })).with_child(text(format!("Version {}   {}", about::VERSION, about::COPYRIGHT), body(14.0), MUTED));
}

fn about_dialog(p: &mut ChildSpawnerCommands, graphics: Option<&RenderAdapterInfo>, copied: Option<bool>) {
    dialog(p, 640.0, |p| {
        p.spawn(col(2.0)).with_children(|p| {
            p.spawn((text("APEX", head(76.0), PAPER), LetterSpacing::Px(6.0)));
            p.spawn(text(format!("Version {}", about::VERSION), bold(17.0), AMBER)).insert(Node { margin: UiRect::new(px(3), px(0), px(-12), px(6)), ..default() });
            p.spawn(text(about::TAGLINE, body(17.0), PAPER));
        });
        p.spawn(col(5.0)).with_children(|p| {
            for (k, v) in about::facts(graphics) {
                p.spawn(row(10.0)).with_children(|p| {
                    p.spawn(Node { width: px(104), flex_shrink: 0.0, ..default() }).with_child(text(k, body(15.0), MUTED));
                    p.spawn(text(v, bold(15.0), PAPER));
                });
            }
        });
        p.spawn(col(2.0)).with_children(|p| {
            p.spawn(text(about::COPYRIGHT, bold(14.0), PAPER));
            p.spawn(text(about::LICENCE, body(14.0), PAPER));
            p.spawn(text(about::THANKS, body(14.0), MUTED));
        });
        p.spawn(Node { margin: UiRect::top(px(6)), ..row(10.0) }).with_children(|p| {
            let copy = match copied { None => "Copy for a Bug Report", Some(true) => "Copied", Some(false) => "Could not copy" };
            for (label, what, width, (rest, hot, ink)) in [("Close", Do::Close, 190.0, (AMBER, Color::srgb(1.0, 0.78, 0.46), DARK)), (copy, Do::Report, 250.0, (INK_2, INK_3, if copied == Some(true) { TEAL } else { PAPER }))] {
                // As wide as the longest label, so nothing moves when it changes.
                p.spawn(button(what, Node { width: px(width), padding: pad(0.0, 13.0), ..default() }, rest, hot)).with_child((text(label, bold(18.0), ink), TextLayout::no_wrap()));
            }
        });
    });
}

fn quit_dialog(p: &mut ChildSpawnerCommands, screen: Screen, front: &Front, life: &Career) {
    dialog(p, 540.0, |p| {
        p.spawn(text("Quit Apex?", head(40.0), PAPER));
        let line = match screen {
            _ if front.pilots.training => "Training ends here. Nothing from this flight will be saved.",
            Screen::Flight if front.saved_day.is_none() => "Your career is saved when you first berth. This flight will be lost.",
            Screen::Flight if front.saved_day.is_some_and(|d| life.day > d) => "Your career was last saved when you berthed. Everything since then, including the last jump, will be lost.",
            Screen::Flight => "Your career was last saved at the station. This flight will be lost.",
            Screen::Docked => "Apex will save your career before quitting.",
            _ => "",
        };
        if !line.is_empty() {
            p.spawn(text(line, body(17.0), PAPER));
        }
        p.spawn(row(10.0)).with_children(|p| {
            strong(p, "Quit", Do::Quit);
            plain(p, if screen == Screen::Flight { "Keep flying" } else { "Stay" }, Do::Close);
        });
    });
}

fn pause(p: &mut ChildSpawnerCommands, controller: bool) {
    dialog(p, if controller { 900.0 } else { 720.0 }, |p| {
        p.spawn(text("Paused", head(44.0), PAPER));
        key_list(p, controller);
        p.spawn(row(10.0)).with_children(|p| {
            strong(p, "Resume", Do::Close);
            plain(p, "Settings", Do::Open(Sheet::Settings));
            plain(p, "About", Do::Open(Sheet::About));
            plain(p, "Start screen", Do::ToTitle);
            plain(p, "Quit", Do::Open(Sheet::Quit));
        });
    });
}

fn key_list(p: &mut ChildSpawnerCommands, controller: bool) {
    let lists: &[(&str, f32, &[(&str, &str)])] = if controller {
        &[
            ("Controller", 92.0, &[("Left stick", "Turn"), ("Right stick", "Throttle, roll"), ("D-pad", "Slide"), ("R2", "Fire"), ("L2", "Boost"), ("L1", "Drift"), ("R1", "Target")]),
            ("", 76.0, &[("Cross", "Jump"), ("Circle", "Stop"), ("Triangle", "Berthing pilot"), ("Square", "Cockpit view"), ("Touchpad", "Chart"), ("Options", "Pause")]),
            ("In menus", 56.0, &[("D-pad", "Move"), ("Cross", "Select"), ("Circle", "Back"), ("L1, R1", "Turn page")]),
            ("Keyboard", 16.0, &[("G", "Deal, bribe, rob"), ("C", "Dump contraband")]),
        ]
    } else {
        &[
            ("", 152.0, &[("Mouse, arrows", "Turn"), ("A, D", "Roll"), ("W, S, X", "Throttle, stop"), ("Q, E, R, F", "Slide"), ("Shift", "Boost"), ("Space", "Drift"), ("C", "Dump contraband"), ("Arrows, Return", "Menus"), ("Backspace", "Erase a letter in Rename")]),
            ("", 152.0, &[("Left button, Return", "Fire"), ("T, right button", "Target"), ("M", "Chart"), ("J", "Jump"), ("B", "Berthing pilot"), ("V", "Cockpit view"), ("G", "Deal, bribe, rob"), ("Tab, Esc", "Next page, back")]),
        ]
    };
    p.spawn(Node { align_items: AlignItems::FlexStart, ..row(if controller { 34.0 } else { 40.0 }) }).with_children(|p| {
        for (title, wide, list) in lists {
            p.spawn(col(6.0)).with_children(|p| {
                if controller {
                    // The second column goes on with the first.
                    p.spawn(text(if title.is_empty() { " " } else { *title }, body(14.0), MUTED));
                }
                for (k, v) in *list {
                    p.spawn(row(12.0)).with_children(|p| {
                        p.spawn(Node { width: px(*wide), flex_shrink: 0.0, ..default() }).with_child((text(*k, bold(15.0), AMBER), TextLayout::no_wrap()));
                        p.spawn((text(*v, body(15.0), PAPER), TextLayout::no_wrap()));
                    });
                }
            });
        }
    });
}

fn ending(p: &mut ChildSpawnerCommands, front: &Front, life: &Career, drift: &Drift) {
    p.spawn((
        Pickable::IGNORE,
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.97), 0.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.95), 38.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.15), 75.0)])),
    ));
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(84), top: px(0), height: percent(100), justify_content: JustifyContent::Center, ..col(26.0) })).with_children(|p| {
        let here = &drift.0.systems[life.system].name;
        let (title, line, tint) = if front.retired {
            ("SAFE HARBOUR", format!("You sell the ship at {here}, walk to the window, and watch someone else fly the lane badly."), TEAL)
        } else {
            ("LOST", format!("The wardens at {here} log a flash, a cloud of ceramic, and no beacon."), RED)
        };
        p.spawn(col(4.0)).with_children(|p| {
            p.spawn((text(title, head(124.0), tint), LetterSpacing::Px(8.0)));
            p.spawn(text(line, body(20.0), PAPER)).insert(Node { max_width: px(640), ..default() });
        });
        let r = &life.record;
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, max_width: px(760), row_gap: px(18), ..row(46.0) }).with_children(|p| {
            for (k, v) in [
                ("Rank", life.rank().to_string()),
                ("Trading profit", credits(r.profit)),
                ("Credits", credits(life.credits)),
                ("Raiders", r.raiders.to_string()),
                ("Jobs done", r.jobs.to_string()),
                ("Jumps", r.jumps.to_string()),
                ("Systems seen", format!("{} of {}", r.visited.len(), drift.0.systems.len())),
                ("Days out", format!("{:.0}", life.day.ceil())),
            ] {
                p.spawn(col(0.0)).with_children(|p| {
                    p.spawn(text(v, head(40.0), PAPER));
                    p.spawn(text(k, body(14.0), MUTED));
                });
            }
        });
        p.spawn(row(10.0)).with_children(|p| {
            if let Some(line) = front.pilots.message { p.spawn(text(line, body(16.0), AMBER)); }
            if front.has_save && !front.retired {
                strong(p, "Return to your last berth", Do::Continue);
                plain(p, "Start screen", Do::ToTitle);
            } else {
                strong(p, "Start screen", Do::ToTitle);
            }
            plain(p, "Quit", Do::Open(Sheet::Quit));
        });
    });
}

fn station(p: &mut ChildSpawnerCommands, front: &Front, life: &Career, drift: &Drift, tutor: &Tutor) {
    let system = &drift.0.systems[life.system];
    // The heading has to stay readable when the sun stands behind it.
    p.spawn((
        Pickable::IGNORE,
        Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: px(230), ..default() },
        BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.88), 0.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.72), 45.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.0), 100.0)])),
    ));
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(40), top: px(34), bottom: px(34), width: px(880), ..col(14.0) })).with_children(|p| {
        p.spawn(col(0.0)).with_children(|p| {
            p.spawn(text(system.name.clone(), head(58.0), PAPER));
            p.spawn(text(format!("{}: {}. {}.", system.trade.label(), system.trade.blurb(), system.order_label()), body(17.0), PAPER));
        });
        p.spawn(row(8.0)).with_children(|p| {
            let met = life.known.iter().any(|k| *k > 0);
            for (d, label) in [(Desk::Market, "Market"), (Desk::Yard, "Yard"), (Desk::Jobs, "Jobs")].into_iter().chain(met.then_some((Desk::Log, "Log"))) {
                if front.desk == d { strong(p, label, Do::Desk(d)) } else { plain(p, label, Do::Desk(d)) }
            }
        });
        match front.desk {
            Desk::Market => market(p, life, drift),
            Desk::Yard => yard(p, life),
            Desk::Jobs => job_board(p, life, drift),
            Desk::Log => visitors_log(p, life),
        }
    });
    // The pilot's side of the counter.
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: px(40), top: px(40), width: px(330), ..col(12.0) })).with_children(|p| {
        if let Some((i, l)) = tutor.lesson() {
            p.spawn(panel(Node { padding: pad(20.0, 16.0), ..col(6.0) })).with_children(|p| {
                p.spawn(text(format!("Lesson {} of {}: {}", i + 1, LESSONS.len(), l.title), bold(16.0), AMBER));
                p.spawn(text(l.text, body(15.0), PAPER));
            });
        } else if tutor.passed {
            p.spawn(panel(Node { padding: pad(20.0, 16.0), ..col(6.0) })).with_children(|p| {
                p.spawn(text("That is all there is to teach", bold(16.0), TEAL));
                let line = if front.pilots.training { "Training ends when you leave. Choose New career to fly for keeps." }
                    else { "The rest is practice. The career you started is yours to keep." };
                p.spawn(text(line, body(15.0), PAPER));
            });
        }
        p.spawn(panel(Node { padding: pad(20.0, 18.0), ..col(9.0) })).with_children(|p| {
            p.spawn(text(credits(life.credits), head(46.0), AMBER));
            p.spawn(text("credits", body(14.0), MUTED)).insert(Node { margin: UiRect::top(px(-14)), ..default() });
            let line = |p: &mut ChildSpawnerCommands, k: &str, v: String| {
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(|p| {
                    p.spawn(text(k, body(15.0), MUTED));
                    p.spawn(text(v, bold(15.0), PAPER));
                });
            };
            line(p, "Rank", life.rank().into());
            if let Some((next, t)) = life.next_rank() {
                p.spawn((Node { height: px(3), ..default() }, BackgroundColor(INK_3))).with_child((Node { width: percent(t * 100.0), height: px(3), ..default() }, BackgroundColor(TEAL)));
                line(p, "Next", next.into());
            }
            line(p, "Hold", format!("{} of {}", life.loaded(), life.space()));
            line(p, "Fuel", format!("{:.1} of {:.1} ly", life.fuel, life.range()));
            line(p, "Hull", format!("{:.0}%", life.hull * 100.0));
            line(p, "Day", format!("{:.0}", life.day + 1.0));
            if life.price > 0 {
                line(p, "Price on you", credits(life.price));
            }
        });
        let (fuel, hull) = life.service_price();
        let wide = Node { width: percent(100), padding: pad(18.0, 12.0), ..default() };
        if fuel + hull > 0 {
            let what = match (fuel > 0, hull > 0) { (true, true) => "Refuel and repair", (true, false) => "Refuel", _ => "Repair" };
            p.spawn(button(Do::Service, wide.clone(), INK_2, INK_3)).with_child(text(format!("{what}, {} credits", credits(fuel + hull)), bold(16.0), PAPER));
        }
        if life.price > 0 && life.credits >= life.price {
            p.spawn(button(Do::Settle, wide.clone(), INK_2, INK_3)).with_child(text(format!("Buy back the writ, {} credits", credits(life.price)), bold(16.0), PAPER));
        }
        let captives = life.hold[CAPTIVES];
        if captives > 0 && system.order >= LAWLESS {
            p.spawn(button(Do::Free, wide.clone(), INK_2, INK_3)).with_child(text(if captives == 1 { "Set the captive free".into() } else { format!("Set {captives} captives free") }, bold(16.0), TEAL));
        }
        p.spawn(button(Do::Open(Sheet::Chart), wide.clone(), INK_2, INK_3)).with_child(text("Chart", bold(16.0), PAPER));
        if front.pilots.training {
            p.spawn(text("Training · no saves", bold(16.0), AMBER));
        } else if front.pilots.active.is_some() {
            p.spawn(button(Do::Duplicate, wide.clone(), INK_2, INK_3)).with_child(text("Duplicate career", bold(16.0), PAPER));
        }
        if life.may_retire() && !front.pilots.training {
            p.spawn(button(Do::Open(Sheet::Retire), wide.clone(), INK_2, INK_3)).with_child(text("Retire", bold(16.0), TEAL));
        }
        p.spawn(button(Do::Launch, wide, AMBER, Color::srgb(1.0, 0.78, 0.46))).with_child(text("Launch", bold(18.0), DARK));
        p.spawn(row(8.0)).with_children(|p| {
            plain(p, "Settings", Do::Open(Sheet::Settings));
            plain(p, "Start screen", Do::ToTitle);
        });
        p.spawn(row(8.0)).with_children(|p| {
            plain(p, "About", Do::Open(Sheet::About));
            plain(p, "Quit", Do::Open(Sheet::Quit));
        });
    });
    notes_column(p, false);
}

const COLS: [f32; 5] = [184.0, 76.0, 84.0, 84.0, 124.0];

fn market(p: &mut ChildSpawnerCommands, life: &Career, drift: &Drift) {
    let counter = Counter { system: &drift.0.systems[life.system], index: life.system, day: life.day };
    let cell = |p: &mut ChildSpawnerCommands, w: f32, s: String, f: TextFont, c: Color, right: bool| {
        p.spawn(Node { width: px(w), flex_shrink: 0.0, justify_content: if right { JustifyContent::FlexEnd } else { JustifyContent::FlexStart }, ..default() }).with_child(text(s, f, c));
    };
    p.spawn(panel(Node { padding: pad(20.0, 14.0), ..col(3.0) })).with_children(|p| {
        p.spawn(row(8.0)).with_children(|p| {
            for (i, h) in ["Goods", "In stock", "Buy at", "Sell at", "You hold"].into_iter().enumerate() {
                cell(p, COLS[i], h.into(), body(14.0), MUTED, i > 0);
            }
        });
        for (k, good) in GOODS.iter().enumerate() {
            let (stock, held) = (counter.stock(k, &life.shifts), life.hold[k]);
            // Nobody puts these on the list. They are there when somebody has them.
            if good.illicit() && stock == 0 && held == 0 {
                continue;
            }
            let wanted = counter.takes(k);
            let (ask, bid) = (counter.ask(k, &life.shifts), counter.bid(k, &life.shifts));
            p.spawn(Node { height: px(37), border: UiRect::top(px(1)), ..row(8.0) }).insert(BorderColor::all(LINE)).with_children(|p| {
                cell(p, COLS[0], good.name.into(), bold(17.0), if good.illicit() { RED } else { PAPER }, false);
                cell(p, COLS[1], stock.to_string(), body(16.0), if stock == 0 { MUTED } else { PAPER }, true);
                cell(p, COLS[2], credits(ask), body(16.0), PAPER, true);
                // Selling at a profit shows in green, at a loss in red.
                let tint = match life.cost(k) { Some(c) if bid > c => TEAL, Some(c) if bid < c => RED, _ => PAPER };
                cell(p, COLS[3], if wanted { credits(bid) } else { "no one".into() }, body(16.0), if wanted { tint } else { MUTED }, true);
                let holding = match life.cost(k) { Some(c) if c > 0 => format!("{held} at {}", credits(c)), Some(_) => format!("{held}, found"), None => "–".into() };
                cell(p, COLS[4], holding, body(16.0), if held > 0 { PAPER } else { MUTED }, true);
                p.spawn(Node { margin: UiRect::left(px(14)), ..row(5.0) }).with_children(|p| {
                    let small = Node { width: px(54), padding: pad(0.0, 5.0), ..default() };
                    for (label, what, open) in [("Buy", Do::Buy(k, 1), stock > 0), ("Buy 5", Do::Buy(k, 5), stock > 0), ("Sell", Do::Sell(k, 1), held > 0 && wanted), ("All", Do::Sell(k, 999), held > 0 && wanted)] {
                        if open {
                            p.spawn(button(what, small.clone(), INK_2, INK_3)).with_child(text(label, bold(14.0), PAPER));
                        } else {
                            p.spawn(Node { width: px(54), justify_content: JustifyContent::Center, ..default() }).with_child(text(label, bold(14.0), MUTED.with_alpha(0.35)));
                        }
                    }
                });
            });
        }
    });
}

fn yard(p: &mut ChildSpawnerCommands, life: &Career) {
    p.spawn(panel(Node { padding: pad(20.0, 8.0), ..col(0.0) })).with_children(|p| {
        for (i, f) in Fitting::ALL.into_iter().enumerate() {
            let owned = life.fitted(f);
            p.spawn(Node { height: px(78), border: UiRect::top(px(if i == 0 { 0 } else { 1 })), justify_content: JustifyContent::SpaceBetween, ..row(16.0) }).insert(BorderColor::all(LINE)).with_children(|p| {
                p.spawn(col(2.0)).with_children(|p| {
                    p.spawn(row(12.0)).with_children(|p| {
                        p.spawn(text(f.label(), bold(19.0), PAPER));
                        p.spawn(row(4.0)).with_children(|p| {
                            for t in 0..f.tiers() {
                                p.spawn((Node { width: px(18), height: px(6), ..default() }, BackgroundColor(if t < owned { TEAL } else { INK_3 })));
                            }
                        });
                    });
                    p.spawn(text(f.blurb(), body(16.0), MUTED));
                });
                if owned >= f.tiers() {
                    faint(p, "Fitted");
                } else if life.credits < f.price(owned) {
                    faint(p, &format!("{} credits", credits(f.price(owned))));
                } else {
                    strong(p, &format!("Fit for {}", credits(f.price(owned))), Do::Fit(f));
                }
            });
        }
    });
}

/// Work besides cargo: what the pilot has agreed to, then what else is on offer.
fn job_board(p: &mut ChildSpawnerCommands, life: &Career, drift: &Drift) {
    let galaxy = &drift.0;
    let far = |to: usize| match galaxy.route(life.system, to, life.range()) {
        Some(r) if r.len() == 1 => "here".to_string(),
        Some(r) if r.len() == 2 => "1 jump".to_string(),
        Some(r) => format!("{} jumps", r.len() - 1),
        None => "out of reach".to_string(),
    };
    let card = |p: &mut ChildSpawnerCommands, i: usize, j: &Job, mine: bool| {
        p.spawn(Node { border: UiRect::top(px(if i == 0 { 0 } else { 1 })), padding: pad(0.0, 11.0), justify_content: JustifyContent::SpaceBetween, ..row(18.0) }).insert(BorderColor::all(LINE)).with_children(|p| {
            p.spawn(Node { max_width: px(560), ..col(2.0) }).with_children(|p| {
                p.spawn(row(12.0)).with_children(|p| {
                    p.spawn(text(j.title(), bold(18.0), if j.lawful() { PAPER } else { RED }));
                    p.spawn(text(format!("{} credits", credits(j.pay)), bold(16.0), AMBER));
                });
                p.spawn(text(j.text(galaxy), body(16.0), PAPER));
                p.spawn(text(format!("{}, until day {:.0}{}", far(j.place()), j.by, if mine { format!(". {}.", j.status(galaxy, life.system)) } else { String::new() }), body(14.0), MUTED));
            });
            p.spawn(row(8.0)).with_children(|p| {
                plain(p, "Chart", Do::Show(j.place()));
                if mine { plain(p, "Give up", Do::GiveUp(j.id)) } else { strong(p, "Take it", Do::Take(j.id)) }
            });
        });
    };
    if !life.jobs.is_empty() {
        p.spawn(panel(Node { padding: pad(20.0, 8.0), ..col(0.0) })).with_children(|p| {
            for (i, j) in life.jobs.iter().enumerate() {
                card(p, i, j, true);
            }
        });
    }
    let offers = life.offers(galaxy);
    p.spawn(panel(Node { padding: pad(20.0, 8.0), ..col(0.0) })).with_children(|p| {
        for (i, j) in offers.iter().take(6 - life.jobs.len()).enumerate() {
            card(p, i, j, false);
        }
        if offers.is_empty() {
            p.spawn(text("The board is empty. New work goes up every few days.", body(16.0), MUTED)).insert(Node { margin: UiRect::vertical(px(10)), ..default() });
        }
    });
}

/// What has been learnt about the visitors so far. Says nothing about how many kinds there are.
fn visitors_log(p: &mut ChildSpawnerCommands, life: &Career) {
    p.spawn(panel(Node { padding: pad(24.0, 20.0), ..col(22.0) })).with_children(|p| {
        for (v, known) in VISITORS.iter().zip(life.known).filter(|(_, k)| *k > 0) {
            p.spawn(col(7.0)).with_children(|p| {
                p.spawn(text(v.name, bold(20.0), TEAL));
                for line in &v.learned[..known as usize] {
                    p.spawn(text(*line, body(17.0), PAPER));
                }
                if (known as usize) < v.learned.len() {
                    p.spawn(text("There is more to this. Keep one in sight for a while the next time.", body(16.0), MUTED));
                }
            });
        }
    });
}

const MAP: f32 = 700.0;

fn chart(p: &mut ChildSpawnerCommands, front: &Front, life: &Career, drift: &Drift, course: &Course) {
    let g = &drift.0;
    let reach = g.systems.iter().map(|s| s.at[0].abs().max(s.at[2].abs())).fold(1.0, f32::max) + 2.0;
    let flat = |i: usize| Vec2::new(g.systems[i].at[0], g.systems[i].at[2]);
    // Up close the player is in the middle. From afar the whole Drift fits.
    let (middle, scale) = if front.wide { (Vec2::ZERO, MAP * 0.5 / reach) } else { (flat(life.system), MAP * 0.5 / (life.range() * 1.9)) };
    let place = |i: usize| (flat(i) - middle) * scale + MAP * 0.5;
    let inside = |at: Vec2| at.x > 8.0 && at.y > 8.0 && at.x < MAP - 8.0 && at.y < MAP - 8.0;
    let route = front.picked.and_then(|to| g.route(life.system, to, life.range()));
    dialog(p, MAP + 450.0, |p| {
        p.spawn(Node { align_items: AlignItems::Stretch, ..row(30.0) }).with_children(|p| {
            p.spawn((Node { width: px(MAP), height: px(MAP), flex_shrink: 0.0, overflow: Overflow::clip(), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.02, 0.9)))).with_children(|p| {
                let here = place(life.system);
                for (range, tint) in [(life.range(), LINE), (life.fuel, AMBER.with_alpha(0.55))] {
                    let r = range * scale;
                    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(here.x - r), top: px(here.y - r), width: px(r * 2.0), height: px(r * 2.0), border: UiRect::all(px(1.5)), border_radius: BorderRadius::MAX, ..default() }, BorderColor::all(tint)));
                }
                for leg in route.iter().flat_map(|r| r.windows(2)) {
                    let (a, b) = (place(leg[0]), place(leg[1]));
                    let (mid, d) = ((a + b) / 2.0, b - a);
                    p.spawn((
                        Pickable::IGNORE,
                        Node { position_type: PositionType::Absolute, left: px(mid.x - d.length() / 2.0), top: px(mid.y - 1.0), width: px(d.length()), height: px(2), ..default() },
                        UiTransform::from_rotation(Rot2::radians(d.y.atan2(d.x))),
                        BackgroundColor(TEAL.with_alpha(0.75)),
                    ));
                }
                // The most useful names go first. Any that would cover another is left out.
                let near = |i: usize| g.distance(life.system, i) <= life.range();
                let on_route = |i: usize| route.as_ref().is_some_and(|r| r.contains(&i));
                let mut order: Vec<usize> = (0..g.systems.len()).filter(|&i| inside(place(i))).collect();
                order.sort_by(|&a, &b| {
                    let rank = |i: usize| if i == life.system { 0 } else if front.picked == Some(i) { 1 } else if on_route(i) { 2 } else if near(i) { 3 } else { 4 };
                    rank(a).cmp(&rank(b)).then(g.distance(life.system, a).total_cmp(&g.distance(life.system, b)))
                });
                let mut taken: Vec<Rect> = Vec::new();
                for &i in &order {
                    let must = i == life.system || front.picked == Some(i) || on_route(i);
                    if front.wide && !must {
                        continue;
                    }
                    let (at, name) = (place(i), &g.systems[i].name);
                    let wide = name.len() as f32 * 7.6 + 6.0;
                    let spots = [Vec2::new(10.0, -10.0), Vec2::new(-10.0 - wide, -10.0), Vec2::new(-wide / 2.0, 9.0), Vec2::new(-wide / 2.0, -28.0)];
                    let fits = |r: &Rect| r.min.x > 0.0 && r.max.x < MAP && taken.iter().all(|t| t.intersect(*r).is_empty()) && !order.iter().any(|&o| o != i && r.contains(place(o)));
                    let boxes = spots.map(|o| Rect::from_corners(at + o, at + o + Vec2::new(wide, 19.0)));
                    let Some(r) = boxes.iter().find(|r| fits(r)).or(must.then_some(&boxes[0])).copied() else { continue };
                    taken.push(r);
                    let tint = if i == life.system { AMBER } else if front.picked == Some(i) { TEAL } else if near(i) { PAPER } else { MUTED.with_alpha(0.7) };
                    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(r.min.x), top: px(r.min.y), ..default() })).with_child(text(name.clone(), body(14.0), tint));
                }
                for &i in &order {
                    let s = &g.systems[i];
                    let at = place(i);
                    let c = crate::sky::black_body(s.kelvin);
                    let seen = life.record.visited.contains(&i);
                    let size = if i == life.system || front.picked == Some(i) { 13.0 } else if front.wide { 6.5 } else { 9.0 };
                    let tint = Color::from(LinearRgba::WHITE.mix(&c, 0.75)).with_alpha(if seen { 1.0 } else { 0.72 });
                    p.spawn((Button, Act(Do::Pick(i)), Name::new(s.name.clone()), Hovered::default(), Node { position_type: PositionType::Absolute, left: px(at.x - 11.0), top: px(at.y - 11.0), width: px(22), height: px(22), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }))
                        .with_child((Pickable::IGNORE, Node { width: px(size), height: px(size), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(tint)));
                }
            });
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, flex_grow: 1.0, flex_basis: px(0), ..col(14.0) }).with_children(|p| {
                p.spawn(col(14.0)).with_children(|p| {
                    p.spawn(text("The Sallow Drift", head(38.0), PAPER));
                    match front.picked.filter(|i| *i != life.system) {
                        None => {
                            p.spawn(text("Pick a system. The outer circle is as far as your drive can jump, the amber one is as far as your fuel goes.", body(16.0), PAPER));
                        }
                        Some(i) => {
                            let s = &g.systems[i];
                            p.spawn(col(2.0)).with_children(|p| {
                                p.spawn(text(s.name.clone(), bold(24.0), TEAL));
                                p.spawn(text(format!("{}: {}.", s.trade.label(), s.trade.blurb()), body(16.0), PAPER));
                            });
                            p.spawn(col(6.0)).with_children(|p| {
                                let jumps = route.as_ref().map_or("no way there".into(), |r| if r.len() == 2 { "1 jump".into() } else { format!("{} jumps", r.len() - 1) });
                                for (k, v, c) in [
                                    ("Distance", format!("{:.1} ly", g.distance(life.system, i)), PAPER),
                                    ("Route", jumps, PAPER),
                                    ("Station", s.harbour().label().to_string(), PAPER),
                                    ("Order", s.order_label().to_string(), if s.order < 0.2 { RED } else if s.order < 0.45 { AMBER } else { PAPER }),
                                    ("Visited", if life.record.visited.contains(&i) { "yes" } else { "no" }.to_string(), PAPER),
                                ] {
                                    p.spawn(row(10.0)).with_children(|p| {
                                        p.spawn(Node { width: px(84), ..default() }).with_child(text(k, body(15.0), MUTED));
                                        p.spawn(text(v, bold(15.0), c));
                                    });
                                }
                            });
                            if let Some(first) = route.as_ref().and_then(|r| r.get(1)).filter(|f| **f != i) {
                                p.spawn(text(format!("First stop: {}.", g.systems[*first].name), body(15.0), MUTED));
                            }
                        }
                    }
                });
                p.spawn(row(10.0)).with_children(|p| {
                    if route.as_ref().is_some_and(|r| r.len() > 1) {
                        strong(p, "Set course", Do::Plot);
                    } else if course.to.is_some() {
                        faint(p, "Course set");
                    }
                    plain(p, if front.wide { "Nearby" } else { "Whole Drift" }, Do::Zoom);
                    plain(p, "Close", Do::Close);
                });
            });
        });
    });
}

// --- HUD ------------------------------------------------------------------------

/// In flight the messages stand above the ship, clear of its engines.
fn notes_column(p: &mut ChildSpawnerCommands, flying: bool) {
    let (top, bottom) = if flying { (px(114), Val::Auto) } else { (Val::Auto, px(26)) };
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, top, bottom, width: percent(100), align_items: AlignItems::Center, ..col(3.0) })).with_children(|p| {
        for i in 0..3 {
            p.spawn((text("", bold(17.0), PAPER), LogLine(i), TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
        }
    });
}

fn hud(p: &mut ChildSpawnerCommands, lesson: bool, glyphs: &Glyphs) {
    let gauge = |p: &mut ChildSpawnerCommands, label: &str, bar: Bar, tint: Color| {
        p.spawn(row(10.0)).with_children(|p| {
            p.spawn(Node { width: px(62), ..default() }).with_child(text(label, body(14.0), MUTED));
            p.spawn((Node { width: px(190), height: px(7), ..default() }, BackgroundColor(Color::srgba(0.5, 0.55, 0.65, 0.20))))
                .with_child((bar, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(tint)));
        });
    };
    let corner = |left: bool| Node {
        position_type: PositionType::Absolute,
        bottom: px(26),
        left: if left { px(30) } else { Val::Auto },
        right: if left { Val::Auto } else { px(30) },
        padding: pad(18.0, 14.0),
        ..col(8.0)
    };
    p.spawn((Pickable::IGNORE, panel(corner(true)))).with_children(|p| {
        // The worst stands closest to the bars and stays there while others come and go above it.
        p.spawn(Node { position_type: PositionType::Absolute, left: px(18), bottom: percent(100), padding: UiRect::bottom(px(10)), flex_direction: FlexDirection::ColumnReverse, row_gap: px(2), ..default() }).with_children(|p| {
            for i in 0..Warning::MOST {
                p.spawn((text("", bold(18.0), RED), WarnLine(i), TextLayout::no_wrap(), TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
            }
        });
        gauge(p, "Shield", Bar::Shield, TEAL);
        gauge(p, "Hull", Bar::Hull, PAPER);
        gauge(p, "Heat", Bar::Heat, AMBER);
    });
    p.spawn((Pickable::IGNORE, panel(corner(false)))).with_children(|p| {
        p.spawn(Node { align_items: AlignItems::Baseline, ..row(8.0) }).with_children(|p| {
            p.spawn((text("0", head(40.0), PAPER), Live::Speed));
            p.spawn(text("m/s", body(14.0), MUTED));
        });
        gauge(p, "Throttle", Bar::Throttle, AMBER);
        gauge(p, "Fuel", Bar::Fuel, TEAL);
    });
    disc(p, glyphs);
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: px(34), top: px(24), align_items: AlignItems::FlexEnd, ..col(8.0) })).with_children(|p| {
        for (line, size, tint) in [(Live::Purse, 16.0, PAPER), (Live::Duty, 15.0, AMBER)] {
            p.spawn((text("", bold(size), tint), line, TextLayout::justify(Justify::Right), TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
        }
    });
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, top: px(22), width: percent(100), align_items: AlignItems::Center, ..col(4.0) })).with_children(|p| {
        p.spawn((text("", head(28.0), PAPER), Live::Course, TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
        p.spawn((text("", bold(15.0), PAPER), Live::Leg, TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
        p.spawn((text("", bold(18.0), AMBER), Live::Berth, TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
    });
    if lesson {
        p.spawn((Pickable::IGNORE, panel(Node { position_type: PositionType::Absolute, left: px(30), top: px(28), width: px(400), padding: pad(22.0, 18.0), ..col(8.0) }))).with_children(|p| {
            p.spawn((text("", bold(18.0), AMBER), Live::LessonTitle));
            p.spawn((text("", body(16.0), PAPER), Live::LessonText));
            p.spawn((text("", bold(16.0), TEAL), Live::LessonKeys));
            p.spawn((Node { width: percent(100), height: px(3), ..default() }, BackgroundColor(INK_3))).with_child((Bar::Lesson, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(TEAL)));
            p.spawn(text("K on the keyboard ends the lessons", body(13.0), MUTED));
        });
    }
    // Crosshair: four ticks around an open middle.
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: percent(50), top: percent(50), ..default() })).with_children(|p| {
        for (x, y, w, h) in [(-22.0, -1.0, 11.0, 2.0), (11.0, -1.0, 11.0, 2.0), (-1.0, 11.0, 2.0, 11.0), (-1.0, -18.0, 2.0, 7.0)] {
            p.spawn((Node { position_type: PositionType::Absolute, left: px(x), top: px(y), width: px(w), height: px(h), ..default() }, BackgroundColor(PAPER.with_alpha(0.85))));
        }
    });
    let spot = |size: f32, round: bool, tint: Color, line: f32| {
        (
            Pickable::IGNORE,
            Visibility::Hidden,
            Node { position_type: PositionType::Absolute, width: px(size), height: px(size), border: UiRect::all(px(line)), border_radius: if round { BorderRadius::MAX } else { BorderRadius::all(px(2)) }, ..default() },
            BorderColor::all(tint),
        )
    };
    p.spawn((Mark::Stick, spot(9.0, true, AMBER, 2.0)));
    p.spawn((Mark::Lead, spot(18.0, true, AMBER, 2.0)));
    p.spawn((Mark::Station, spot(16.0, false, TEAL, 2.0), UiTransform::from_rotation(Rot2::degrees(45.0))));
    for i in 0..8 {
        p.spawn((Mark::Crate(i), spot(10.0, false, AMBER, 2.0), UiTransform::from_rotation(Rot2::degrees(45.0))));
        // Threats sit on a ring around the crosshair, pointing at whoever is out there.
        p.spawn((Mark::Threat(i), Pickable::IGNORE, Visibility::Hidden, Node { position_type: PositionType::Absolute, width: px(26), height: px(5), border_radius: BorderRadius::all(px(2)), ..default() }, UiTransform::default(), BackgroundColor(RED)));
    }
    p.spawn((Mark::Target, spot(64.0, false, RED, 1.5))).with_child((
        Pickable::IGNORE,
        Node { position_type: PositionType::Absolute, left: percent(100), top: px(-2), margin: UiRect::left(px(10)), width: px(170), ..col(4.0) },
        children![
            (text("", bold(15.0), PAPER), Live::TargetName),
            (Node { width: px(110), height: px(4), ..default() }, BackgroundColor(INK_3), children![(Bar::TargetShield, Node { height: percent(100), ..default() }, BackgroundColor(TEAL))]),
            (Node { width: px(110), height: px(4), ..default() }, BackgroundColor(INK_3), children![(Bar::TargetHull, Node { height: percent(100), ..default() }, BackgroundColor(PAPER))]),
        ],
    ));
    notes_column(p, true);
}

#[allow(clippy::too_many_arguments)]
fn live_text(
    mut texts: Query<(&mut Text, &Live)>,
    life: Res<Life>,
    drift: Res<Drift>,
    course: Res<Course>,
    traffic: Res<Traffic>,
    tutor: Res<Tutor>,
    target: Res<Target>,
    hands: Res<Hands>,
    pad: Res<Pad>,
    player: Query<(&Transform, &Motion), With<Player>>,
    ships: Query<(&Transform, &Side, Option<&Quarry>)>,
    picture: Option<Res<crate::picture::Picture>>,
    stats: Res<DiagnosticsStore>,
) {
    if texts.is_empty() {
        return;
    }
    let me = player.single().ok();
    let rate = stats.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.average()).unwrap_or(0.0);
    for (mut text, live) in &mut texts {
        let now = match live {
            Live::Speed => me.map_or(String::new(), |(_, m)| format!("{:.0}", m.velocity.length())),
            Live::Purse => format!("{} credits\n{}\nHold {} of {}", credits(life.0.credits), life.0.rank(), life.0.loaded(), life.0.space()),
            Live::Duty => life.0.jobs.iter().map(|j| j.status(&drift.0, life.0.system)).collect::<Vec<_>>().join("\n"),
            Live::Course => match (course.leap, course.to) {
                (Leap::Charging(t), Some(to)) => format!("Jumping to {} in {:.0}", drift.0.systems[to].name, (4.0 - t).ceil()),
                (Leap::Tunnel(..), _) => String::new(),
                (_, Some(to)) => {
                    let goal = course.goal.unwrap_or(to);
                    let far = if goal == to { format!(", {:.1} ly", drift.0.distance(life.0.system, to)) } else { String::new() };
                    format!("{}, {}{far}", drift.0.systems[goal].name, course.jumps())
                }
                _ => String::new(),
            },
            Live::Leg => match (course.leap, course.to) {
                (Leap::Idle, Some(to)) if course.goal.is_some_and(|g| g != to) => format!("Next stop {}, {:.1} ly", drift.0.systems[to].name, drift.0.distance(life.0.system, to)),
                _ => String::new(),
            },
            Live::Berth => match hands.hired {
                _ if let Check::Hailed { left, .. } = traffic.check => format!("Stop and hold still. {} cuts the engines. {:.0}", if pad.flying { "Circle" } else { "X" }, left.ceil()),
                _ if let Check::Aboard { left, .. } = traffic.check => format!("Wardens aboard. Hold still. {:.0}", left.ceil()),
                _ if traffic.wanted => "Wanted. To berth here is to give yourself up.".into(),
                true => format!("Berthing pilot flying. {} to take over.", if pad.flying { "Triangle" } else { "B" }),
                _ => match me.map_or(Berth::Away, |(_, m)| traffic.lane(false, m.velocity)) {
                    Berth::TooFast => "Too fast. Below 45.".into(),
                    Berth::Crooked => "Nose towards the station.".into(),
                    Berth::Lane => "In the lane.".into(),
                    _ => String::new(),
                },
            },
            Live::TargetName => match (target.0.and_then(|t| ships.get(t).ok()), me) {
                (Some((t, side, mark)), Some((m, _))) => {
                    let name = if *side == Side::Raider && tutor.step == Some(4) { "Practice drone" } else if let Some(mark) = mark { &mark.name } else { side.name(&life.0.known) };
                    let watching = side.visitor().and_then(|k| traffic.insight(life.0.known[k])).map_or(String::new(), |t| format!("\nWatching, {:.0}%", t * 100.0));
                    format!("{name}\n{:.0} m{watching}", t.translation.distance(m.translation))
                }
                _ => String::new(),
            },
            Live::LessonTitle => tutor.lesson().map_or(String::new(), |(i, l)| format!("{} of {}  {}", i + 1, LESSONS.len(), l.title)),
            Live::LessonText => tutor.lesson().map_or(String::new(), |(_, l)| l.text.into()),
            Live::LessonKeys => tutor.lesson().map_or(String::new(), |(_, l)| if pad.flying { l.pad } else { l.keys }.into()),
            Live::Rate => format!("{rate:.0} pictures a second"),
            Live::Picture => picture.as_ref().map_or(String::new(), |p| format!("Now drawing {}, {rate:.0} pictures a second.", p.describe())),
        };
        if text.0 != now {
            text.0 = now;
        }
    }
}

fn bars(mut bars: Query<(&mut Node, &mut BackgroundColor, &Bar)>, life: Res<Life>, hands: Res<Hands>, tutor: Res<Tutor>, target: Res<Target>, player: Query<&Ship, With<Player>>, ships: Query<(&Ship, &Side)>) {
    let me = player.single().ok();
    // Of a stranger, not even that much can be told.
    let them = target.0.and_then(|t| ships.get(t).ok()).filter(|(_, side)| side.visitor().is_none_or(|k| life.0.known[k] > 0)).map(|t| t.0);
    for (mut node, mut tint, bar) in &mut bars {
        let hull = |s: &Ship| s.hull / s.hull_max;
        let shield = |s: &Ship| s.shield / s.shield_max;
        let v = match bar {
            Bar::Hull => me.map_or(0.0, hull),
            Bar::Shield => me.map_or(0.0, shield),
            Bar::Heat => me.map_or(0.0, |s| s.heat),
            Bar::Throttle => hands.throttle,
            Bar::Fuel => life.0.fuel / life.0.range(),
            Bar::TargetHull => them.map_or(0.0, hull),
            Bar::TargetShield => them.map_or(0.0, shield),
            Bar::Lesson => tutor.done,
        };
        node.width = percent(v.clamp(0.0, 1.0) * 100.0);
        match bar {
            Bar::Hull => tint.0 = if v < FAILING { RED } else { PAPER },
            Bar::Heat => tint.0 = if me.is_some_and(|s| s.jammed) { RED } else { AMBER },
            _ => {}
        }
    }
}

/// Says in words what the bars only hint at.
fn alert(life: Res<Life>, drift: Res<Drift>, course: Res<Course>, player: Query<&Ship, With<Player>>, mut lines: Query<(&mut Text, &mut TextColor, &WarnLine)>) {
    if lines.is_empty() {
        return;
    }
    let now = player.single().map_or(vec![], |s| warnings(&gauges(s, &life.0, &drift.0, &course)));
    for (mut text, mut tint, line) in &mut lines {
        let what = now.get(line.0);
        let words = what.map_or(String::new(), |w| w.text());
        if text.0 != words {
            text.0 = words;
        }
        tint.set_if_neq(TextColor(match what {
            Some(Warning::ShieldCharging) => TEAL,
            Some(Warning::LowFuel) => AMBER,
            _ => RED,
        }));
    }
}

#[allow(clippy::too_many_arguments)]
fn marks(
    camera: Single<(&Camera, &Transform), With<MainCamera>>,
    hands: Res<Hands>,
    target: Res<Target>,
    traffic: Res<Traffic>,
    player: Query<(&Transform, &Motion), With<Player>>,
    ships: Query<(Entity, &Transform, &Motion, &Side), With<Ship>>,
    pods: Query<&Transform, With<Pod>>,
    mut marks: Query<(&Mark, &mut Node, &mut Visibility, &mut UiTransform, &mut BorderColor)>,
    mut threats: Query<&mut BackgroundColor, With<Mark>>,
) {
    let _ = &mut threats;
    let Ok((me, motion)) = player.single() else { return };
    let (camera, eye) = *camera;
    let Some(size) = camera.logical_viewport_size() else { return };
    let eye_global = GlobalTransform::from(*eye);
    let project = |at: Vec3| {
        let ahead = (at - eye.translation).dot(*eye.forward()) > 0.0;
        camera.world_to_viewport(&eye_global, at).ok().filter(|p| ahead && p.x > 0.0 && p.y > 0.0 && p.x < size.x && p.y < size.y)
    };
    // Direction on screen towards something that may be behind.
    let bearing = |at: Vec3| {
        let v = eye.rotation.inverse() * (at - eye.translation);
        Vec2::new(v.x, -v.y).normalize_or(Vec2::Y)
    };
    let quarrel = traffic.quarrel();
    let hostile = |s: &Side| enemies(*s, Side::Player, quarrel);
    let mut foes: Vec<_> = ships.iter().filter(|(_, _, _, s)| hostile(s)).map(|(_, t, ..)| t.translation).collect();
    foes.sort_by(|a, b| a.distance(me.translation).total_cmp(&b.distance(me.translation)));
    let crates: Vec<Vec3> = pods.iter().map(|t| t.translation).filter(|t| t.distance(me.translation) < radar::CRATES).take(8).collect();
    let chosen = target.0.and_then(|t| ships.get(t).ok());

    for (mark, mut node, mut seen, mut turn, mut border) in &mut marks {
        let half = |n: &Node| match n.width { Val::Px(w) => w / 2.0, _ => 0.0 };
        let spot = match mark {
            Mark::Stick => (hands.stick.length() > 0.03).then(|| size / 2.0 + hands.stick * 120.0),
            Mark::Target => chosen.and_then(|(_, t, _, side)| {
                *border = BorderColor::all(if hostile(side) { RED } else if side.visitor().is_some() { PAPER } else { TEAL });
                let near = (3200.0 / t.translation.distance(me.translation).max(1.0) * 6.0).clamp(34.0, 190.0);
                node.width = px(near);
                node.height = px(near);
                project(t.translation)
            }),
            Mark::Lead => chosen.filter(|c| hostile(c.3) && c.1.translation.distance(me.translation) < 1100.0).and_then(|(_, t, m, _)| {
                flight::lead(me.translation, t.translation, m.velocity - motion.velocity, SHOT_SPEED).and_then(project)
            }),
            Mark::Station => project(STATION).filter(|_| me.translation.distance(STATION) > 400.0),
            Mark::Crate(i) => crates.get(*i).copied().and_then(project),
            Mark::Threat(i) => foes.get(*i).filter(|f| project(**f).is_none_or(|p| p.distance(size / 2.0) > 190.0)).map(|f| {
                let d = bearing(*f);
                turn.rotation = Rot2::radians(d.y.atan2(d.x) + std::f32::consts::FRAC_PI_2);
                size / 2.0 + d * 170.0
            }),
        };
        match spot {
            Some(at) => {
                let (w, h) = (half(&node), match node.height { Val::Px(h) => h / 2.0, _ => 0.0 });
                node.left = px(at.x - w);
                node.top = px(at.y - h);
                seen.set_if_neq(Visibility::Inherited);
            }
            None => {
                seen.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// Half the width of the radar, and how many things it can show at once.
const DISC: f32 = 124.0;
const DOTS: usize = 28;
/// A shape has this much room, whatever its size.
const GLYPH: f32 = 16.0;

fn draw_glyphs(mut images: ResMut<Assets<Image>>, mut commands: Commands) {
    // Two pixels per unit, which is what sharp displays have.
    let n = GLYPH as u32 * 2;
    let mut draw = |outside: &dyn Fn(Vec2) -> f32| {
        let cover = |i: u32| (0.5 - outside((Vec2::new((i % n) as f32, (i / n) as f32) + 0.5) / 2.0 - GLYPH / 2.0) * 2.0).clamp(0.0, 1.0);
        let data = (0..n * n).flat_map(|i| [255, 255, 255, (cover(i) * 255.0) as u8]).collect();
        images.add(Image::new(Extent3d { width: n, height: n, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD))
    };
    let blips = Blip::ALL.map(|b| draw(&move |p| b.edge(p / (b.size() / 2.0)) * b.size() / 2.0));
    // A dart, so that nobody takes it for a foe.
    let me = draw(&|p| (p.x.abs() * 0.92 - (p.y + 6.5) * 0.38).max((p.y - 5.5 + p.x.abs() * -0.75 + 2.5) * 0.8));
    commands.insert_resource(Glyphs { blips, me });
}

/// The radar without anything on it: a disc seen from behind and above, with the player's ship in the middle.
fn disc(p: &mut ChildSpawnerCommands, glyphs: &Glyphs) {
    let high = DISC * radar::TILT.hypot(radar::RISE);
    let at = |x: f32, y: f32, w: f32, h: f32| Node { position_type: PositionType::Absolute, left: px(x), top: px(y), width: px(w), height: px(h), ..default() };
    let ring = |r: f32| (Node { border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, ..at(DISC - r, high - r, r * 2.0, r * 2.0) }, UiTransform { scale: Vec2::new(1.0, radar::TILT), ..default() });
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, bottom: px(14), width: percent(100), justify_content: JustifyContent::Center, ..default() })).with_children(|p| {
        p.spawn(Node { width: px(DISC * 2.0), height: px(high * 2.0), ..default() }).with_children(|p| {
            p.spawn((ring(DISC), BackgroundColor(INK.with_alpha(0.94)), BorderColor::all(PAPER.with_alpha(0.34))));
            // Half the range.
            p.spawn((ring(DISC * radar::stretch(0.5)), BorderColor::all(PAPER.with_alpha(0.16))));
            // Straight ahead.
            p.spawn((at(DISC - 0.5, high - DISC * radar::TILT, 1.0, DISC * radar::TILT), BackgroundColor(PAPER.with_alpha(0.16))));
            p.spawn((at(DISC * 2.0 - 30.0, high * 2.0 - 22.0, 60.0, 16.0), Reach, text("", body(12.0), MUTED)));
            for i in 0..DOTS {
                p.spawn((Stalk(i), Visibility::Hidden, UiTransform::default(), at(DISC - 0.75, high - 0.5, 1.5, 1.0), BackgroundColor(PAPER)));
            }
            let middle = at(DISC - GLYPH / 2.0, high - GLYPH / 2.0, GLYPH, GLYPH);
            // The first one matters most, so it goes on top. Only the player's own ship is never covered.
            for i in (0..DOTS).rev() {
                p.spawn((Dot(i), Visibility::Hidden, UiTransform::default(), middle.clone(), ImageNode::default()));
            }
            p.spawn((middle, ImageNode { color: PAPER, image: glyphs.me.clone(), ..default() }));
        });
    });
}

/// Puts everything around the ship on the radar.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn scan(
    time: Res<Time>,
    traffic: Res<Traffic>,
    course: Res<Course>,
    glyphs: Res<Glyphs>,
    player: Query<&Transform, With<Player>>,
    ships: Query<(&Transform, &Side), With<Ship>>,
    pods: Query<&Transform, With<Pod>>,
    crafts: Query<(&Transform, &Craft)>,
    mut scope: Local<Scope>,
    mut dots: Query<(&Dot, &mut UiTransform, &mut ImageNode, &mut Visibility)>,
    mut stalks: Query<(&Stalk, &mut UiTransform, &mut BackgroundColor, &mut Visibility), Without<Dot>>,
    mut reach: Query<&mut Text, With<Reach>>,
) {
    let (Ok(me), Ok(mut reach)) = (player.single(), reach.single_mut()) else { return };
    let far = |at: &Transform| at.translation.distance(me.translation);
    let quarrel = traffic.quarrel();
    let mut around: Vec<(Blip, Vec3, f32)> = ships.iter().filter_map(|(t, side)| Some((Blip::ship(*side, quarrel, far(t))?, t.translation, far(t)))).collect();
    around.extend(pods.iter().filter(|t| far(t) < radar::CRATES).map(|t| (Blip::Crate, t.translation, far(t))));
    around.extend(crafts.iter().filter_map(|(t, craft)| Some((Blip::craft(*craft)?, t.translation, far(t)))));
    around.push((Blip::Station, STATION, STATION.distance(me.translation)));
    // Between two systems there is nothing around.
    if matches!(course.leap, Leap::Tunnel(..)) {
        around.clear();
    }
    around.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.total_cmp(&b.2)));
    scope.watch(around.first().filter(|a| a.0 == Blip::Foe).map(|a| a.2), time.delta_secs());
    let shown: Vec<(Blip, Spot)> = around.into_iter().filter_map(|(blip, at, _)| Some((blip, radar::spot(blip, me, at, scope.range)?))).take(DOTS).collect();

    let tint = |blip: Blip, spot: &Spot| {
        let colour = match blip {
            Blip::Foe => RED,
            Blip::Station | Blip::Friend => TEAL,
            Blip::Stranger => PAPER,
            Blip::Crate => AMBER,
            Blip::Relic => MUTED,
        };
        colour.with_alpha(if spot.beyond { 0.55 } else { 1.0 })
    };
    let to = |v: Vec2| Val2::px(v.x * DISC, v.y * DISC);
    for (dot, mut place, mut image, mut seen) in &mut dots {
        seen.set_if_neq(if dot.0 < shown.len() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((blip, spot)) = shown.get(dot.0) else { continue };
        place.translation = to(spot.head);
        let shape = &glyphs.blips[*blip as usize];
        if image.image != *shape {
            image.image = shape.clone();
        }
        image.color = tint(*blip, spot);
    }
    for (stalk, mut place, mut colour, mut seen) in &mut stalks {
        seen.set_if_neq(if stalk.0 < shown.len() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((blip, spot)) = shown.get(stalk.0) else { continue };
        place.translation = to((spot.foot + spot.head) / 2.0);
        place.scale.y = (spot.foot.y - spot.head.y).abs() * DISC;
        colour.0 = tint(*blip, spot).with_alpha(if spot.beyond { 0.4 } else { 0.75 });
    }
    let now = format!("{} m", credits(scope.goal() as i64));
    if reach.0 != now {
        reach.0 = now;
    }
}

fn log(time: Res<Time<Real>>, mut log: ResMut<Log>, mut notes: MessageReader<Note>, mut lines: Query<(&mut Text, &mut TextColor, &LogLine)>) {
    let now = time.elapsed_secs();
    for n in notes.read() {
        // Repeating yourself does not make it more true.
        log.0.retain(|(t, _)| *t != n.0);
        log.0.push((n.0.clone(), now));
    }
    log.0.retain(|(_, at)| now - at < 6.0);
    let extra = log.0.len().saturating_sub(3);
    log.0.drain(..extra);
    for (mut text, mut tint, line) in &mut lines {
        let (now_text, alpha) = log.0.get(line.0).map_or((String::new(), 0.0), |(t, at)| (t.clone(), ((6.0 - (now - at)) / 1.2).clamp(0.0, 1.0)));
        if text.0 != now_text {
            text.0 = now_text;
        }
        tint.0 = PAPER.with_alpha(alpha);
    }
}

fn skins(mut q: Query<(&Hovered, Has<Pressed>, &Skin, &mut BackgroundColor)>) {
    for (h, pressed, skin, mut bg) in &mut q {
        let want = if pressed { skin.0.mix(&Color::BLACK, 0.25) } else if h.get() { skin.1 } else { skin.0 };
        bg.set_if_neq(BackgroundColor(want));
    }
}

#[cfg(test)]
mod checks;
