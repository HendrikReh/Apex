//! The 3D picture is drawn at a size of its own and stretched to the window. When the machine
//! cannot keep up it gets smaller, when there is room to spare it grows. Text and menus are drawn
//! on top at full size, so they stay sharp.

use bevy::{
    anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening,
    camera::{ImageRenderTarget, RenderTarget, Viewport},
    prelude::*,
    render::render_resource::{Extent3d, TextureFormat},
    window::{Monitor, PrimaryMonitor, WindowMode},
};

use crate::{
    scene::{Arrive, MainCamera},
    settings::Settings,
};

const STEPS: [f32; 9] = [0.30, 0.36, 0.42, 0.50, 0.58, 0.67, 0.77, 0.88, 1.0];
/// Where to start: about as many pixels as a recent chip manages at 60 pictures a second.
const COMFORT: f32 = 2_300_000.0;
/// Milliseconds. A picture that took longer than the first missed its turn on a display with 60 a second.
const LATE: f32 = 18.6;
const KEEPS_UP: f32 = 17.2;
/// The share of late pictures nobody minds, and how far above it things may add up before the size has to go down.
const SOME: f32 = 0.03;
const TOO_MANY: f32 = 0.12;

#[derive(Resource)]
pub struct Picture {
    /// Size of the window in real pixels, the part of it the picture covers, and how many of them make
    /// one unit of the interface.
    window: UVec2,
    view: UVec2,
    density: f32,
    /// The resolution the player asked for, and whether every pixel of it has to be drawn.
    chosen: (Option<UVec2>, bool),
    /// All the pixels there would be to draw.
    whole: UVec2,
    governor: Governor,
    /// Test runs measure one size, so it must not wander.
    pub fixed: Option<f32>,
    canvas: Handle<Image>,
    drawn: UVec2,
}

impl Picture {
    pub fn drawn(&self) -> UVec2 { self.drawn }

    pub fn describe(&self) -> String {
        let (d, w) = (self.drawn, self.view);
        if d == w { format!("{} × {}", w.x, w.y) } else { format!("{} × {}, shown at {} × {}", d.x, d.y, w.x, w.y) }
    }
}

/// How long pictures have to come smoothly before a size that was once too much gets another chance.
const PATIENCE: f32 = 20.0;

/// While a place is being furnished, pictures are late at any size. Seconds before the first judgement.
const SETTLE: f32 = 5.0;

/// Decides how large to draw from how long the last pictures took.
#[derive(Debug)]
struct Governor {
    step: usize,
    /// The largest step not yet known to be too much.
    ceiling: usize,
    frames: Vec<f32>,
    /// Seconds in a row that went well.
    calm: f32,
    /// Seconds to wait before the next try above the ceiling. Grows with every try that fails.
    patience: f32,
    /// Looking whether the ceiling still holds.
    trying: bool,
    /// Late pictures beyond `SOME`, added up. A few late ones for long weigh as much as many at once.
    strain: f32,
    /// Where it began to go down, and how many milliseconds pictures took there.
    fall: Option<(usize, f32)>,
    /// Seconds left in which it judges nothing.
    hold: f32,
}

impl Governor {
    fn new(pixels: f32) -> Self {
        let step = STEPS.iter().rposition(|s| s * s * pixels <= COMFORT).unwrap_or(0);
        Self { step, ceiling: STEPS.len() - 1, frames: vec![], calm: 0.0, patience: PATIENCE, trying: false, strain: 0.0, fall: None, hold: SETTLE }
    }

    /// Another place, another workload: what was too much may not be any more.
    fn forget(&mut self) {
        *self = Self { step: self.step, ceiling: STEPS.len() - 1, frames: vec![], calm: 0.0, patience: PATIENCE, trying: false, strain: 0.0, fall: None, hold: SETTLE };
    }

    /// Takes one frame time in milliseconds. True if the size changed.
    fn feed(&mut self, ms: f32) -> bool {
        self.frames.push(ms);
        // A try that fails should be over before anyone minds.
        if self.frames.len() < if self.trying { 20 } else { 50 } {
            return false;
        }
        // Late ones are counted. The middle value alone would call it smooth while almost every second picture is
        // late, and an average would panic over one long frame while something loads.
        let count = self.frames.len() as f32;
        let late = self.frames.iter().filter(|ms| **ms > LATE).count() as f32 / count;
        self.frames.sort_by(f32::total_cmp);
        let middle = self.frames[self.frames.len() / 2];
        let took = self.frames.iter().sum::<f32>() / 1000.0;
        self.frames.clear();
        if self.hold > 0.0 {
            self.hold -= took;
            return false;
        }
        self.strain = (self.strain + late - SOME).max(0.0);
        if self.strain > TOO_MANY {
            (self.calm, self.strain) = (0.0, 0.0);
            let each = took * 1000.0 / count;
            let (from, at_first) = *self.fall.get_or_insert((self.step, each));
            // If the picture is what takes so long, fewer pixels must show. If not, the Mac is busy with something else,
            // and a coarse picture would be late just as often.
            let fewer = (STEPS[self.step] / STEPS[from]).powi(2);
            if self.step < from && each > at_first * (1.0 + fewer) / 2.0 {
                (self.step, self.ceiling, self.fall, self.trying, self.hold) = (from, self.ceiling.max(from), None, false, 20.0);
                return true;
            }
            self.ceiling = self.step.saturating_sub(1);
            if self.trying {
                self.trying = false;
                self.patience *= 3.0;
            }
            if self.step > 0 {
                self.step -= 1;
                return true;
            }
        } else if middle < KEEPS_UP && late < SOME * 2.0 {
            self.calm += took;
            if self.calm > 5.0 {
                self.fall = None;
            }
            if self.calm > 5.0 && self.trying {
                // It was not the picture that was too large, something else kept the chip busy for a while.
                self.trying = false;
                self.ceiling = STEPS.len() - 1;
            }
            if self.calm > 5.0 && self.step < self.ceiling {
                self.calm = 0.0;
                self.step += 1;
                return true;
            }
            if self.calm > self.patience && self.step + 1 < STEPS.len() {
                self.calm = 0.0;
                self.trying = true;
                self.step += 1;
                return true;
            }
        }
        false
    }
}

/// The camera that puts the picture and the interface on the window.
#[derive(Component)]
pub struct Glass;

pub struct PicturePlugin;
impl Plugin for PicturePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, setup).add_systems(First, fit.after(bevy::time::TimeSystems)).add_systems(Update, arrange);
    }
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, camera: Single<Entity, With<MainCamera>>, dev: Res<crate::dev::Dev>) {
    let canvas = images.add(Image::new_target_texture(64, 36, TextureFormat::Rgba8UnormSrgb, None));
    commands.entity(*camera).insert((
        RenderTarget::Image(ImageRenderTarget { handle: canvas.clone(), scale_factor: 1.0 }),
        // Gives back some of the bite that stretching and smoothing take away.
        ContrastAdaptiveSharpening { sharpening_strength: 0.35, ..default() },
    ));
    let mut front = commands.spawn((Glass, Camera2d, Camera { order: 1, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() }, Msaa::Off, IsDefaultUiCamera));
    if dev.canvas().is_some() {
        front.insert(dev.target());
    }
    commands.spawn((
        Pickable::IGNORE,
        GlobalZIndex(-1000),
        ImageNode::new(canvas.clone()).with_mode(NodeImageMode::Stretch),
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
    ));
    commands.insert_resource(Picture { window: UVec2::ZERO, view: UVec2::ZERO, density: 1.0, chosen: (None, false), whole: UVec2::ZERO, governor: Governor::new(1.0), fixed: dev.scale(), canvas, drawn: UVec2::ZERO });
}

#[allow(clippy::too_many_arguments)]
fn fit(
    time: Res<Time<Real>>,
    dev: Res<crate::dev::Dev>,
    settings: Res<Settings>,
    windows: Query<&Window>,
    picture: Option<ResMut<Picture>>,
    mut images: ResMut<Assets<Image>>,
    mut camera: Query<&mut RenderTarget, With<MainCamera>>,
    mut glass: Query<&mut Camera, With<Glass>>,
    mut arrivals: MessageReader<Arrive>,
    mut ui: ResMut<UiScale>,
) {
    let Some(mut picture) = picture else { return };
    let picture = &mut *picture;
    let (size, density, awake) = match (dev.canvas().map(|_| dev.size()), windows.iter().next()) {
        (Some(size), _) => (size, dev.density(), true),
        (None, Some(w)) => (w.physical_size(), w.scale_factor(), w.focused),
        _ => return,
    };
    if size.x < 16 || size.y < 16 {
        return;
    }
    let mut stale = false;
    let chosen = (settings.resolution, settings.every_pixel);
    if size != picture.window || density != picture.density || chosen != picture.chosen {
        (picture.window, picture.density, picture.chosen) = (size, density, chosen);
        let (corner, view) = place(size, chosen.0);
        picture.view = view;
        picture.whole = chosen.0.map_or(view, |c| pixels(c, view));
        picture.governor = Governor::new((picture.whole.x * picture.whole.y) as f32);
        ui.0 = interface_scale(view.as_vec2() / density);
        for mut glass in &mut glass {
            glass.viewport = (view != size).then(|| Viewport { physical_position: corner, physical_size: view, ..default() });
        }
        stale = true;
    }
    if arrivals.read().last().is_some() {
        picture.governor.forget();
    }
    // macOS slows down windows nobody is looking at. That is no reason to draw them worse.
    let fixed = picture.fixed.or(settings.every_pixel.then_some(1.0));
    if awake && fixed.is_none() {
        stale |= picture.governor.feed(time.delta_secs() * 1000.0);
    }
    if !stale {
        return;
    }
    let drawn = (picture.whole.as_vec2() * fixed.unwrap_or(STEPS[picture.governor.step])).round().as_uvec2().max(UVec2::splat(16));
    if drawn != picture.drawn
        && let Some(mut image) = images.get_mut(&picture.canvas)
    {
        image.resize(Extent3d { width: drawn.x, height: drawn.y, depth_or_array_layers: 1 });
        picture.drawn = drawn;
        info!("picture: {}", picture.describe());
    }
    // With this factor, places on the picture and places in the interface are the same numbers.
    let factor = density * ui.0 * drawn.x as f32 / picture.view.x as f32;
    for mut target in &mut camera {
        *target = RenderTarget::Image(ImageRenderTarget { handle: picture.canvas.clone(), scale_factor: factor });
    }
}

/// Corner and size of the picture on the window. A chosen resolution keeps its shape, with black bars
/// where the window has another one. Shapes that differ by a hair fill the window: a MacBook's full
/// screen ends below the camera, and thin bars at the sides would help nobody.
fn place(window: UVec2, chosen: Option<UVec2>) -> (UVec2, UVec2) {
    let Some(chosen) = chosen else { return (UVec2::ZERO, window) };
    let (w, c) = (window.as_vec2(), chosen.as_vec2());
    let ratio = (c.x / c.y) / (w.x / w.y);
    if (0.94..1.06).contains(&ratio) {
        return (UVec2::ZERO, window);
    }
    let view = (c * (w / c).min_element()).round().as_uvec2().min(window);
    ((window - view) / 2, view)
}

/// As wide as asked for, and as high as the view's shape makes it.
fn pixels(chosen: UVec2, view: UVec2) -> UVec2 {
    UVec2::new(chosen.x, (chosen.x as f32 * view.y as f32 / view.x as f32).round() as u32)
}

/// Size of a window for this resolution on a display with that many pixels.
fn window_size(chosen: UVec2, display: UVec2) -> UVec2 {
    // Room for the menu bar, the title bar and the Dock.
    let room = display.as_vec2() * Vec2::new(0.96, 0.88);
    let c = chosen.as_vec2();
    (c * (room / c).min_element().min(1.0)).round().as_uvec2()
}

/// Brings the window in line with the settings: full screen, or in the shape of the chosen resolution.
fn arrange(
    time: Res<Time<Real>>,
    dev: Res<crate::dev::Dev>,
    settings: Res<Settings>,
    monitors: Query<(&Monitor, Has<PrimaryMonitor>)>,
    mut windows: Query<&mut Window>,
    mut before: Local<Option<(bool, Option<UVec2>)>>,
    mut due: Local<Option<f32>>,
) {
    let now = (settings.full_screen, settings.resolution);
    let (Ok(mut window), false) = (windows.single_mut(), dev.active()) else { return };
    if *before != Some(now) {
        let mode = if now.0 { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
        let leaving = window.mode != WindowMode::Windowed && !now.0;
        if window.mode != mode {
            window.mode = mode;
        }
        // macOS takes its time to leave full screen, and ignores other wishes until it has.
        *due = (!now.0 && now.1.is_some()).then(|| time.elapsed_secs() + if leaving { 1.6 } else { 0.0 });
        *before = Some(now);
    }
    if let (Some(at), Some(chosen)) = (*due, now.1)
        && time.elapsed_secs() >= at
        && let Some((monitor, _)) = monitors.iter().max_by_key(|(_, primary)| *primary)
    {
        let size = window_size(chosen, UVec2::new(monitor.physical_width, monitor.physical_height));
        window.resolution.set_physical_resolution(size.x, size.y);
        window.position = WindowPosition::Centered(MonitorSelection::Current);
        *due = None;
    }
}

/// Screens are laid out for 1920 by 1080. Other windows get the same layout, larger or smaller.
fn interface_scale(window: Vec2) -> f32 {
    (window / Vec2::new(1920.0, 1080.0)).min_element().clamp(0.45, 3.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chosen_resolutions_keep_their_shape_and_stay_on_the_window() {
        let windows = [UVec2::new(3840, 2160), UVec2::new(3024, 1890), UVec2::new(1600, 900), UVec2::new(3840, 1600), UVec2::new(960, 600)];
        for (name, w, h) in crate::settings::DISPLAYS {
            let chosen = UVec2::new(w, h);
            for window in windows {
                let (corner, view) = place(window, Some(chosen));
                assert!((corner + view).cmple(window).all(), "{name} on {window}");
                assert!(view.x == window.x || view.y == window.y, "{name} on {window} leaves a frame all round");
                let drawn = pixels(chosen, view);
                assert_eq!(drawn.x, w);
                assert!((drawn.y as f32 / h as f32 - 1.0).abs() < 0.065, "{name} on {window}: {drawn}");
                // Nothing is squashed.
                assert!((drawn.x as f32 / drawn.y as f32 / (view.x as f32 / view.y as f32) - 1.0).abs() < 0.002);
            }
            // On its own display it fills the screen, dot for dot.
            assert_eq!(place(chosen, Some(chosen)), (UVec2::ZERO, chosen));
            assert_eq!(pixels(chosen, chosen), chosen);
        }
        assert_eq!(place(UVec2::new(3840, 2160), None), (UVec2::ZERO, UVec2::new(3840, 2160)));
    }

    #[test]
    fn windows_fit_the_display_they_are_on() {
        for display in [UVec2::new(3024, 1964), UVec2::new(3840, 2160), UVec2::new(6016, 3384)] {
            for (_, w, h) in crate::settings::DISPLAYS {
                let size = window_size(UVec2::new(w, h), display);
                assert!(size.x < display.x && size.y < display.y && size.x <= w && size.y <= h);
                assert!((size.x as f32 / size.y as f32 / (w as f32 / h as f32) - 1.0).abs() < 0.002);
            }
        }
    }

    #[test]
    fn the_layout_fits_every_window() {
        for (w, h) in [(960.0, 600.0), (1280.0, 720.0), (1600.0, 900.0), (3440.0, 1440.0)] {
            let s = interface_scale(Vec2::new(w, h));
            assert!(1920.0 * s <= w + 0.1 && 1080.0 * s <= h + 0.1);
        }
    }

    /// A chip that needs this long per million pixels, behind a display with 60 pictures a second. It works ahead by
    /// a picture, so a little too much work makes some of them late and not all.
    fn play(g: &mut Governor, pixels: f32, ms_per_million: f32, seconds: f32) -> usize {
        const TURN: f64 = 1000.0 / 60.0;
        let (mut done, mut shown, mut changes) = (0.0, 0.0, 0);
        while shown * TURN < seconds as f64 * 1000.0 {
            let s = STEPS[g.step];
            done = f64::max(done, (shown - 1.0) * TURN) + (s * s * pixels / 1e6 * ms_per_million + 1.0) as f64;
            let next = f64::max(shown + 1.0, (done / TURN).ceil());
            changes += g.feed(((next - shown) * TURN) as f32) as usize;
            shown = next;
        }
        changes
    }

    #[test]
    fn a_slow_chip_ends_up_smooth_and_stays_put() {
        let pixels = 3840.0 * 2160.0;
        for ms_per_million in [2.0, 4.5, 6.0, 9.0, 14.0, 20.0] {
            let mut g = Governor::new(pixels);
            play(&mut g, pixels, ms_per_million, 90.0);
            // It may be looking one size up at this very moment.
            let s = STEPS[g.step - g.trying as usize];
            // Off by a hair is one late picture in twenty.
            assert!(s * s * pixels / 1e6 * ms_per_million + 1.0 <= 17.5 || g.step == 0, "{ms_per_million}: {g:?}");
            // Now and then it looks whether more is possible by now, less and less often.
            assert!(play(&mut g, pixels, ms_per_million, 120.0) <= 2, "{ms_per_million}: still hunting");
            assert!(play(&mut g, pixels, ms_per_million, 1800.0) <= 8, "{ms_per_million}: still hunting after minutes");
        }
    }

    #[test]
    fn a_busy_neighbour_does_not_shrink_the_picture_for_good() {
        let mut g = Governor::new(3840.0 * 2160.0);
        play(&mut g, 3840.0 * 2160.0, 1.0, 60.0);
        assert_eq!(STEPS[g.step], 1.0);
        // For twenty seconds another program takes what it can get.
        play(&mut g, 3840.0 * 2160.0, 10.0, 20.0);
        assert!(STEPS[g.step] < 0.6, "{g:?}");
        play(&mut g, 3840.0 * 2160.0, 1.0, 75.0);
        assert_eq!(STEPS[g.step], 1.0, "{g:?}");
    }

    #[test]
    fn a_fast_chip_gets_every_pixel() {
        let mut g = Governor::new(3840.0 * 2160.0);
        play(&mut g, 3840.0 * 2160.0, 1.0, 60.0);
        assert_eq!(STEPS[g.step], 1.0);
        assert_eq!(STEPS[Governor::new(1280.0 * 720.0).step], 1.0);
    }

    #[test]
    fn a_busy_mac_is_no_reason_for_a_coarse_picture() {
        // Something else takes the processor for a minute. No size would help.
        let mut g = Governor::new(3840.0 * 2160.0);
        let (first, mut there) = (g.step, 0);
        for i in 0..2400 {
            g.feed([16.7, 33.3, 16.7, 50.0][i % 4]);
            assert!(g.step + 2 >= first, "{g:?}");
            there += (g.step == first) as usize;
        }
        assert!(there > 1800, "{there}");
    }

    #[test]
    fn it_notices_when_only_some_pictures_are_late() {
        // Measured at 3379 by 1901: 43 pictures a second, and still a middle value of 17 milliseconds.
        let mut g = Governor::new(1e6);
        assert!((0..500).any(|i| g.feed(if i % 5 < 2 { 33.3 } else { 16.7 })));
        // One in twelve is a stutter as well, if it does not stop.
        let mut g = Governor::new(1e6);
        assert!((0..700).any(|i| g.feed(if i % 12 == 0 { 33.3 } else { 16.7 })));
    }

    #[test]
    fn one_hiccup_changes_nothing() {
        let mut g = Governor::new(1e6);
        assert!(!(0..500).any(|i| g.feed(if i % 40 == 0 { 90.0 } else { 9.0 })));
    }
}
