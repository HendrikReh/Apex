//! Start screen, HUD, station, chart, dialogs and the end of a career.

mod actions;
mod dialogs;
mod hud;
mod pilots;
mod station;
pub(crate) mod trading;

use actions::act;
use dialogs::{title, about_dialog, pause, quit_dialog, settings_dialog, ending};
use hud::{notes_column, hud, live_text, bars, alert, marks, scan, draw_glyphs, log};
use station::{station, chart};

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
    diary::{self, Diary, Task},
    career::{Career, Fitting, station::Order},
    flight::{self, Berth, Motion},
    market::{CAPTIVES, Counter, GOODS},
    menu,
    pad::Pad,
    radar::{self, Blip, Scope, Spot},
    combat::Ship,
    play::{Course, Cue, Deed, Hands, Leap, Life, Note, Player, Pod, SHOT_SPEED, Screen, Target, Traffic, gauges},
    duty::Quarry,
    law::Check,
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
    Order(Order),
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
    /// Only successful orders change the goods or the pilot's account.
    orders: u32,
    has_save: bool,
    pilots: pilots::Pilots,
    /// The day this career was last saved, to say what quitting would lose. None before its first berth.
    saved_day: Option<f32>,
    /// Whether the details for a bug report made it to the clipboard. None before anyone asked.
    copied: Option<bool>,
    /// What went wrong in this frame, until the diary picks it up.
    pub troubles: Vec<(Task, std::io::ErrorKind)>,
}

impl Front {
    pub fn covered(&self) -> bool {
        self.covered || self.sheet != Sheet::None
    }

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
    !front.covered()
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Log>()
            .init_resource::<Diary>()
            .add_systems(Startup, draw_glyphs)
            .add_systems(Last, trim_fonts.run_if(bevy::time::common_conditions::on_real_timer(std::time::Duration::from_secs(2))))
            .add_systems(Startup, pilots::startup)
            .add_systems(Update, pilots::type_name.before(Controls))
            .add_systems(OnEnter(Screen::Over), |mut front: ResMut<Front>| front.sheet = Sheet::None)
            .add_systems(Update, (diary::keep, write_report.pipe(copy_report)).chain().after(Controls).before(redraw))
            .add_systems(Update, (grab_mouse, title_camera, redraw, menu::paint, live_text, bars, alert, marks, scan, log, skins).chain().in_set(crate::play::clock::Present));
    }
}

/// System fonts can return under a new ID after a pause between changes to a HUD line.
/// Layouts hold image IDs, not handles. Keep every page still in use, even on hidden text.
fn trim_fonts(mut fonts: ResMut<bevy::text::FontAtlasSet>, images: Res<Assets<Image>>, layouts: Query<&bevy::text::TextLayoutInfo>) {
    if fonts.total_bytes(&images) <= 32 * 1024 * 1024 { return; }
    let used: bevy::platform::collections::HashSet<_> = layouts.iter()
        .flat_map(|layout| layout.glyphs.iter().map(|glyph| glyph.atlas_info.texture)).collect();
    fonts.retain(|_, pages| {
        pages.retain(|page| used.contains(&page.texture.id()));
        !pages.is_empty()
    });
}

pub(crate) struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Front>()
            .init_resource::<menu::Ring>()
            .add_message::<Do>()
            .add_observer(on_activate)
            .add_systems(Update, (menu::steer, shortcuts, closing, act, looking_away, hold_time).chain().in_set(Controls));
    }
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

/// What a bug report needs, once the player asks for it. Everything in it is a number or one of our own words.
#[allow(clippy::too_many_arguments)]
fn write_report(
    run: Res<Run>,
    mut todo: MessageReader<Do>,
    front: Res<Front>,
    graphics: Option<Res<RenderAdapterInfo>>,
    picture: Option<Res<crate::picture::Picture>>,
    stats: Res<DiagnosticsStore>,
    settings: Res<Settings>,
    screen: Res<State<Screen>>,
    life: Res<Life>,
    drift: Res<Drift>,
    pad: Res<Pad>,
    (diary, time): (Res<Diary>, Res<Time<Real>>),
) -> Option<String> {
    if !todo.read().any(|d| *d == Do::Report) || front.sheet != Sheet::About {
        return None;
    }
    let mode = if run.folder().is_none() { "test run" } else if front.pilots.training { "training" } else { "career" };
    let mut more = vec![("Mode", format!("{mode}, {} build", if cfg!(debug_assertions) { "debug" } else { "release" }))];
    more.extend(picture.map(|p| ("Picture", p.describe())));
    more.push(("Settings", settings.describe()));
    more.extend(pad.here.then(|| ("Controller", "connected".to_string())));
    // With the galaxy and the system, the place can be visited again.
    more.extend(diary::place(*screen.get()).map(|at| ("Place", format!("galaxy {}, system {} ({}), day {:.0}, {at}", life.0.seed, life.0.system, drift.0.systems[life.0.system].name, life.0.day + 1.0))));
    more.extend(diary.lines(time.elapsed_secs()));
    let frame = stats.get(&FrameTimeDiagnosticsPlugin::FRAME_TIME).and_then(|d| d.average());
    Some(about::report(graphics.as_deref(), frame, &more))
}

/// The clipboard is the only way out.
fn copy_report(In(report): In<Option<String>>, run: Res<Run>, mut front: ResMut<Front>, clipboard: Option<ResMut<Clipboard>>) {
    let Some(report) = report else { return };
    front.copied = Some(if run.folder().is_none() {
        // Test runs keep their hands off the clipboard too.
        info!("report:\n{report}");
        true
    } else {
        clipboard.is_some_and(|mut c| c.set_text(report).inspect_err(|e| warn!("could not copy: {e:?}")).is_ok())
    });
    if front.copied == Some(false) { front.troubles.push((Task::Copy, std::io::ErrorKind::Other)); }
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

#[derive(Clone, Copy, PartialEq)]
struct Drawn {
    base: (Screen, Option<usize>, bool, bool, bool),
    sheet: Sheet,
    stamp: u32,
    orders: u32,
    desk: Desk,
    wide: bool,
    picked: Option<usize>,
}

#[allow(clippy::too_many_arguments)]
fn redraw(
    mut commands: Commands,
    old: Query<Entity, With<Root>>,
    dialogs: Query<Entity, With<Modal>>,
    mut mounted: station::Mounted,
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
    mut last: Local<Option<Drawn>>,
) {
    let now = Drawn {
        base: (*screen.get(), tutor.step, tutor.passed, pad.here, settings.frame_rate),
        sheet: front.sheet, stamp: front.stamp, orders: front.orders, desk: front.desk, wide: front.wide, picked: front.picked,
    };
    let previous = last.replace(now);
    if previous == Some(now) || dev.posing() || dev.film.is_some() { return; }
    let root = if let Some(before) = previous && before.base == now.base
        && matches!(screen.get(), Screen::Docked | Screen::Flight) && let Ok(root) = old.single() {
        let order = before.orders != now.orders;
        if order || before.desk != now.desk {
            mounted.counter(&mut commands, &front, &life.0, &drift, order);
        }
        // Keep the map's hit targets, names and focus while the selected route changes.
        if now.sheet == Sheet::Chart && before.sheet == Sheet::Chart && before.wide == now.wide && !order {
            if before.picked != now.picked {
                mounted.select(&mut commands, &front, &life.0, &drift, &course, before.picked);
            }
            return;
        }
        for e in &dialogs { commands.entity(e).despawn(); }
        root
    } else {
        for e in &old { commands.entity(e).despawn(); }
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
        }).id()
    };
    if now.sheet == Sheet::None { return; }
    commands.entity(root).with_children(|p| {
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

fn skins(mut q: Query<(&Hovered, Has<Pressed>, &Skin, &mut BackgroundColor)>) {
    for (h, pressed, skin, mut bg) in &mut q {
        let want = if pressed { skin.0.mix(&Color::BLACK, 0.25) } else if h.get() { skin.1 } else { skin.0 };
        bg.set_if_neq(BackgroundColor(want));
    }
}

#[cfg(test)]
mod checks;
