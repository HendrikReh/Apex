//! A PlayStation 5 controller. It flies the ship and works the menus, so the keyboard can stay out of reach.
//!
//! Apple's framework reads it, shakes it, stiffens its triggers and lights it. The buttons press the keys that do
//! the same, so neither the rules of flying nor the menus need to know about them.

use bevy::{
    ecs::system::NonSendMarker,
    input::{InputSystems, keyboard::KeyboardInput, mouse::AccumulatedMouseMotion},
    prelude::*,
};
use objc2::{AnyThread, msg_send, rc::Retained, runtime::ProtocolObject};
use objc2_core_haptics::{CHHapticEngine, CHHapticEvent, CHHapticEventParameter, CHHapticEventParameterIDHapticIntensity, CHHapticEventParameterIDHapticSharpness, CHHapticEventTypeHapticContinuous, CHHapticPattern, CHHapticPatternPlayer};
use objc2_foundation::{NSActivityOptions, NSArray, NSObjectProtocol, NSProcessInfo, ns_string};
use objc2_game_controller::{GCColor, GCController, GCControllerDirectionPad, GCDualSenseAdaptiveTrigger, GCDualSenseGamepad, GCExtendedGamepad, GCHapticsLocalityDefault};

use crate::{
    dev::Dev,
    combat::Ship,
    play::{Cue, Note, Player, Screen},
    settings::Settings,
    ui::{Front, Sheet},
};

/// The buttons that do something, by the names Sony gives them. On other controllers their places count.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Knob {
    Cross,
    Circle,
    Square,
    Triangle,
    L1,
    R1,
    L2,
    R2,
    Up,
    Down,
    Left,
    Right,
    Options,
    /// Pressed, not stroked. Controllers without one use the small button on the left.
    Touchpad,
}

/// The key that does the same in flight. Whatever is needed in a fight can be reached without letting go of a stick.
const KEYS: [(Knob, KeyCode); 14] = [
    (Knob::Cross, KeyCode::KeyJ),
    (Knob::Circle, KeyCode::KeyX),
    (Knob::Square, KeyCode::KeyV),
    (Knob::Triangle, KeyCode::KeyB),
    (Knob::L1, KeyCode::Space),
    (Knob::R1, KeyCode::KeyT),
    (Knob::L2, KeyCode::ShiftLeft),
    (Knob::R2, KeyCode::ControlLeft),
    (Knob::Up, KeyCode::KeyR),
    (Knob::Down, KeyCode::KeyF),
    (Knob::Left, KeyCode::KeyQ),
    (Knob::Right, KeyCode::KeyE),
    (Knob::Options, KeyCode::Escape),
    (Knob::Touchpad, KeyCode::KeyM),
];

/// And in the menus, the station and the chart.
const MENU: [(Knob, &[KeyCode]); 10] = [
    (Knob::Up, &[KeyCode::ArrowUp]),
    (Knob::Down, &[KeyCode::ArrowDown]),
    (Knob::Left, &[KeyCode::ArrowLeft]),
    (Knob::Right, &[KeyCode::ArrowRight]),
    (Knob::Cross, &[KeyCode::Enter]),
    (Knob::Circle, &[KeyCode::Escape]),
    (Knob::L1, &[KeyCode::ShiftLeft, KeyCode::Tab]),
    (Knob::R1, &[KeyCode::Tab]),
    (Knob::Options, &[KeyCode::Escape]),
    (Knob::Touchpad, &[KeyCode::KeyM]),
];

/// The keys a button presses, at the helm or in a menu.
pub fn keys_of(knob: Knob, helm: bool) -> &'static [KeyCode] {
    if helm {
        KEYS.iter().find(|k| k.0 == knob).map_or(&[], |k| std::slice::from_ref(&k.1))
    } else {
        MENU.iter().find(|k| k.0 == knob).map_or(&[], |k| k.1)
    }
}

/// Keys that fly the ship. The others may be in use while the controller does.
const HELM: [KeyCode; 21] = [
    KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD, KeyCode::KeyQ, KeyCode::KeyE, KeyCode::KeyR, KeyCode::KeyF, KeyCode::KeyX, KeyCode::KeyT, KeyCode::KeyJ, KeyCode::KeyB, KeyCode::KeyV,
    KeyCode::Space, KeyCode::ShiftLeft, KeyCode::ShiftRight, KeyCode::ControlLeft, KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight,
];

/// What the controller looks like at one moment. Up and right are positive.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Reading {
    pub left: Vec2,
    pub right: Vec2,
    held: u16,
}

impl Reading {
    pub fn sticks(left: Vec2, right: Vec2) -> Self {
        Self { left, right, held: 0 }
    }
    pub fn hold(mut self, knob: Knob, down: bool) -> Self {
        self.held |= (down as u16) << knob as u16;
        self
    }
    fn without(mut self, knob: Knob) -> Self {
        self.held &= !(1 << knob as u16);
        self
    }
    fn in_use(&self) -> bool {
        self.held != 0 || self.left.length() > 0.3 || self.right.length() > 0.3
    }
}

/// The buttons whose keys are down. A button that is held while the helm and a menu change places does nothing more
/// until it is let go. Otherwise closing the pause with Circle would stop the ship, and Cross on "Launch" would jump.
#[derive(Default)]
struct Grasp {
    down: u16,
    spent: u16,
    helm: bool,
}

impl Grasp {
    fn turn(&mut self, now: &Reading, helm: bool, keys: &mut ButtonInput<KeyCode>) {
        self.spent &= now.held;
        if helm != self.helm {
            for (knob, _) in KEYS.iter().filter(|k| self.down & 1 << k.0 as u16 != 0) {
                keys_of(*knob, self.helm).iter().for_each(|key| keys.release(*key));
            }
            *self = Self { down: 0, spent: now.held, helm };
        }
        let want = now.held & !self.spent;
        for (knob, _) in KEYS {
            let bit = 1 << knob as u16;
            match (want & bit != 0, self.down & bit != 0) {
                (true, false) => keys_of(knob, helm).iter().for_each(|key| keys.press(*key)),
                (false, true) => keys_of(knob, helm).iter().for_each(|key| keys.release(*key)),
                _ => {}
            }
        }
        self.down = want;
    }
}

#[derive(Resource, Default)]
pub struct Pad {
    /// One is connected.
    pub here: bool,
    /// It was the last to steer, so hints name its buttons.
    pub flying: bool,
    /// It was the last to work a menu, or comes from the helm. The ring is then there without being asked for.
    pub leading: bool,
    now: Reading,
    grasp: Grasp,
    /// Test runs hold this one instead of a real one.
    pub sim: Option<Reading>,
}

impl Pad {
    /// Where the left stick points the nose.
    pub fn helm(&self, speed: u8) -> Vec2 {
        bend(self.now.left, speed)
    }
    /// Roll to the right and more throttle, from the right stick.
    pub fn engines(&self) -> Vec2 {
        apart(bend(self.now.right, 5))
    }
}

/// Nothing happens around the middle and everything at the rim. In between small moves stay small.
fn bend(raw: Vec2, speed: u8) -> Vec2 {
    const SLACK: f32 = 0.09;
    const RIM: f32 = 0.96;
    let far = raw.length();
    if far <= SLACK {
        return Vec2::ZERO;
    }
    let t = ((far - SLACK) / (RIM - SLACK)).min(1.0);
    raw / far * t.powf(2.3 - 0.13 * speed as f32)
}

/// Two controls share the right stick. The lesser push only counts once it is clearly meant.
fn apart(v: Vec2) -> Vec2 {
    let rest = |a: f32, b: f32| a.signum() * (a.abs() - 0.5 * b.abs()).max(0.0);
    Vec2::new(rest(v.x, v.y), rest(v.y, v.x))
}

/// How much of the stick counts this far off the point to aim at. A thumb is not as steady as a hand on a mouse.
pub fn steady(angle: f32) -> f32 {
    0.45 + 0.55 * ((angle - 0.03) / 0.13).clamp(0.0, 1.0)
}

/// What the hands feel: strength, sharpness and seconds.
fn thump(cue: Cue, me: Vec3) -> Option<(f32, f32, f32)> {
    match cue {
        Cue::Fire(at) if at.distance(me) < 12.0 => Some((0.28, 0.9, 0.05)),
        Cue::ShieldHit(at) if at.distance(me) < 25.0 => Some((0.45, 0.7, 0.10)),
        Cue::Hurt => Some((0.95, 0.35, 0.28)),
        Cue::Boom(at) => Some((60.0 / at.distance(me).max(60.0), 0.10, 0.55)).filter(|t| t.0 > 0.1),
        Cue::Scoop => Some((0.30, 0.6, 0.09)),
        Cue::Charge => Some((0.35, 0.15, 0.60)),
        Cue::Leap => Some((1.0, 0.2, 0.90)),
        Cue::Arrive => Some((0.75, 0.2, 0.45)),
        Cue::Clamp => Some((0.90, 0.8, 0.16)),
        Cue::Launch => Some((0.60, 0.3, 0.45)),
        Cue::Deny => Some((0.25, 0.9, 0.06)),
        Cue::Alarm => Some((0.50, 0.7, 0.20)),
        _ => None,
    }
}

/// The light bar says how the ship is: teal with its shield up, amber without, red when the hull goes.
fn glow(shield: f32, hull: f32) -> Vec3 {
    let (teal, amber, red) = (Vec3::new(0.02, 0.75, 0.50), Vec3::new(1.0, 0.42, 0.03), Vec3::new(1.0, 0.02, 0.0));
    if hull < crate::warn::FAILING { red } else { amber.lerp(teal, shield.clamp(0.0, 1.0)) }
}

/// How a trigger pushes back.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Grip {
    #[default]
    Loose,
    /// Gives way with a click, like the trigger of a gun.
    Click,
    /// Firm from the point where it starts to work.
    Firm,
    /// Hardly moves at all.
    Stuck,
}

/// What Apple's framework hands out. It wants to stay on the main thread.
#[derive(Default)]
struct Kit {
    controller: Option<Retained<GCController>>,
    engine: Option<Retained<CHHapticEngine>>,
    grips: (Grip, Grip),
    light: Vec3,
    /// Keeps the display on. To macOS a controller alone does not count as somebody being there.
    awake: Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
}

/// The controller is read and its buttons become keys. A made-up one has to be there before that.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Handled;

pub struct PadPlugin;
impl Plugin for PadPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pad>().init_non_send::<Kit>().add_systems(PreUpdate, (read, press).chain().in_set(Handled).after(InputSystems)).add_systems(Update, (feel, stay_awake).in_set(crate::play::clock::Present));
    }
}

fn read(_main_thread: NonSendMarker, dev: Res<Dev>, windows: Query<&Window>, mut pad: ResMut<Pad>, mut kit: NonSendMut<Kit>, mut notes: MessageWriter<Note>) {
    // Test runs must not depend on what lies on the desk.
    let found = if dev.view.is_some() || dev.active() { None } else { connected() };
    let here = found.is_some() || pad.sim.is_some();
    if here && !pad.here {
        (pad.flying, pad.leading) = (true, true);
        notes.write(Note("Controller connected. It flies the ship and works the menus.".into()));
    }
    pad.here = here;
    pad.leading &= here;
    let same = match (&found, &kit.controller) { (Some(a), Some(b)) => Retained::as_ptr(a) == Retained::as_ptr(b), (None, None) => true, _ => false };
    if !same {
        *kit = Kit { controller: found.clone(), awake: kit.awake.take(), ..default() };
    }
    let awake = windows.iter().any(|w| w.focused);
    // SAFETY: a plain read on the main thread, see `_main_thread`.
    let now = match (pad.sim, found.and_then(|c| unsafe { c.extendedGamepad() })) {
        (Some(sim), _) => sim,
        (None, Some(real)) if awake => look(&real),
        _ => default(),
    };
    pad.now = now;
}

/// The controller used last, if it has two sticks.
fn connected() -> Option<Retained<GCController>> {
    // SAFETY: called on the main thread, where the framework delivers its events.
    unsafe {
        let fits = |c: &Retained<GCController>| c.extendedGamepad().is_some();
        GCController::current().filter(fits).or_else(|| GCController::controllers().iter().find(fits))
    }
}

fn look(p: &GCExtendedGamepad) -> Reading {
    // SAFETY: plain reads of the latest values, on the main thread.
    unsafe {
        let stick = |d: Retained<GCControllerDirectionPad>| Vec2::new(d.xAxis().value(), d.yAxis().value());
        let cross = p.dpad();
        let chart = match p.downcast_ref::<GCDualSenseGamepad>() { Some(sense) => Some(sense.touchpadButton()), None => p.buttonOptions() };
        Reading::sticks(stick(p.leftThumbstick()), stick(p.rightThumbstick()))
            .hold(Knob::Cross, p.buttonA().isPressed())
            .hold(Knob::Circle, p.buttonB().isPressed())
            .hold(Knob::Square, p.buttonX().isPressed())
            .hold(Knob::Triangle, p.buttonY().isPressed())
            .hold(Knob::L1, p.leftShoulder().isPressed())
            .hold(Knob::R1, p.rightShoulder().isPressed())
            // The points where `Grip` starts to push back.
            .hold(Knob::L2, p.leftTrigger().value() > 0.35)
            .hold(Knob::R2, p.rightTrigger().value() > 0.45)
            .hold(Knob::Up, cross.up().isPressed())
            .hold(Knob::Down, cross.down().isPressed())
            .hold(Knob::Left, cross.left().isPressed())
            .hold(Knob::Right, cross.right().isPressed())
            .hold(Knob::Options, p.buttonMenu().isPressed())
            .hold(Knob::Touchpad, chart.is_some_and(|b| b.isPressed()))
    }
}

/// Buttons become keys, others at the helm than in a menu.
fn press(
    mut pad: ResMut<Pad>,
    screen: Res<State<Screen>>,
    front: Res<Front>,
    mouse: Res<AccumulatedMouseMotion>,
    mut typed: MessageReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut nudge: Local<f32>,
) {
    let up = *screen.get() == Screen::Flight;
    let helm = up && front.sheet == Sheet::None;
    // Options ends the pause it started. On the ground there is nothing to pause.
    let now = if up { pad.now } else { pad.now.without(Knob::Options) };
    pad.grasp.turn(&now, helm, &mut keys);
    // Real keys and a real push of the mouse, not a table that shakes.
    let (mut any, mut typing) = (false, false);
    for k in typed.read().filter(|k| k.state.is_pressed()) {
        (any, typing) = (true, typing || HELM.contains(&k.key_code));
    }
    *nudge = (*nudge + mouse.delta.length()) * 0.9;
    let used = pad.now.in_use();
    if helm {
        pad.flying = used || pad.flying && !typing && *nudge < 80.0;
        pad.leading = pad.flying;
    } else {
        // A key in a menu does not take the helm away, so `flying` stays as it is.
        pad.leading = used || pad.leading && !any && *nudge < 80.0;
    }
}

#[allow(clippy::too_many_arguments)]
fn feel(
    mut cues: MessageReader<Cue>,
    pad: Res<Pad>,
    settings: Res<Settings>,
    screen: Res<State<Screen>>,
    front: Res<Front>,
    player: Query<(&Transform, &Ship), With<Player>>,
    mut kit: NonSendMut<Kit>,
) {
    let kit = &mut *kit;
    let Some(controller) = &kit.controller else { return cues.clear() };
    let me = player.single().ok().filter(|_| *screen.get() == Screen::Flight);

    let light = me.map_or(Vec3::new(1.0, 0.42, 0.03), |(_, s)| glow(s.shield_share(), s.hull_share()));
    if light.distance(kit.light) > 0.03 {
        kit.light = light;
        // SAFETY: on the main thread. The framework copies the colour.
        unsafe {
            if let Some(bar) = controller.light() {
                bar.setColor(&GCColor::initWithRed_green_blue(GCColor::alloc(), light.x, light.y, light.z));
            }
        }
    }

    let on = settings.rumble && pad.flying;
    let grips = match me {
        Some((_, ship)) if on && front.sheet == Sheet::None => (Grip::Firm, if ship.jammed() { Grip::Stuck } else { Grip::Click }),
        _ => default(),
    };
    if grips != kit.grips {
        kit.grips = grips;
        // SAFETY: on the main thread, with positions and strengths between 0 and 1.
        unsafe {
            if let Some(sense) = controller.extendedGamepad().and_then(|p| p.downcast::<GCDualSenseGamepad>().ok()) {
                stiffen(&sense.leftTrigger(), grips.0);
                stiffen(&sense.rightTrigger(), grips.1);
            }
        }
    }

    // One at a time, the strongest. More of them only blur.
    let at = me.map_or(Vec3::INFINITY, |(t, _)| t.translation);
    let strongest = cues.read().filter_map(|c| thump(*c, at)).max_by(|a, b| a.0.total_cmp(&b.0));
    if let Some(what) = strongest.filter(|_| on)
        && shake(&mut kit.engine, controller, what).is_none()
    {
        // macOS stops the engine when it likes. The next one starts a new one.
        kit.engine = None;
    }
}

/// SAFETY: call on the main thread.
unsafe fn stiffen(trigger: &GCDualSenseAdaptiveTrigger, grip: Grip) {
    // SAFETY: the caller is on the main thread. Positions rise and all numbers lie between 0 and 1, as the framework asks.
    unsafe {
        match grip {
            Grip::Loose => trigger.setModeOff(),
            Grip::Click => trigger.setModeWeaponWithStartPosition_endPosition_resistiveStrength(0.25, 0.45, 0.55),
            Grip::Firm => trigger.setModeFeedbackWithStartPosition_resistiveStrength(0.35, 0.35),
            Grip::Stuck => trigger.setModeFeedbackWithStartPosition_resistiveStrength(0.05, 1.0),
        }
    }
}

fn shake(engine: &mut Option<Retained<CHHapticEngine>>, controller: &GCController, (strength, sharpness, seconds): (f32, f32, f32)) -> Option<()> {
    // SAFETY: on the main thread. The names of the parameters are constants of the framework, and the bindings only
    // leave out `createEngineWithLocality:` on macOS, which has had it since version 11.
    unsafe {
        if engine.is_none() {
            let new: Option<Retained<CHHapticEngine>> = msg_send![&*controller.haptics()?, createEngineWithLocality: GCHapticsLocalityDefault];
            let new = new?;
            new.startAndReturnError().ok()?;
            *engine = Some(new);
        }
        let part = |name, v| CHHapticEventParameter::initWithParameterID_value(CHHapticEventParameter::alloc(), name, v);
        let parts = NSArray::from_retained_slice(&[part(CHHapticEventParameterIDHapticIntensity, strength), part(CHHapticEventParameterIDHapticSharpness, sharpness)]);
        let event = CHHapticEvent::initWithEventType_parameters_relativeTime_duration(CHHapticEvent::alloc(), CHHapticEventTypeHapticContinuous, &parts, 0.0, seconds as f64);
        let pattern = CHHapticPattern::initWithEvents_parameters_error(CHHapticPattern::alloc(), &NSArray::from_retained_slice(&[event]), &NSArray::new()).ok()?;
        engine.as_ref()?.createPlayerWithPattern_error(&pattern).ok()?.startAtTime_error(0.0).ok()
    }
}

fn stay_awake(time: Res<Time<Real>>, pad: Res<Pad>, screen: Res<State<Screen>>, front: Res<Front>, windows: Query<&Window>, mut kit: NonSendMut<Kit>, mut quiet: Local<f32>) {
    *quiet = if pad.now.in_use() { 0.0 } else { *quiet + time.delta_secs() };
    let helm = pad.flying && *screen.get() == Screen::Flight && front.sheet == Sheet::None;
    // In a menu only for as long as somebody seems to be reading it.
    let busy = (helm || pad.leading && *quiet < 120.0) && kit.controller.is_some() && windows.iter().any(|w| w.focused);
    if busy == kit.awake.is_some() {
        return;
    }
    let process = NSProcessInfo::processInfo();
    match kit.awake.take() {
        // SAFETY: this is the token that came from the call below.
        Some(token) => unsafe { process.endActivity(&token) },
        None => kit.awake = Some(process.beginActivityWithOptions_reason(NSActivityOptions::UserInitiated | NSActivityOptions::IdleDisplaySleepDisabled, ns_string!("Playing with a controller"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_at_rest_does_nothing_and_at_the_rim_everything() {
        for speed in 1..=crate::settings::SWIFTEST {
            assert_eq!(bend(Vec2::new(0.06, -0.05), speed), Vec2::ZERO);
            assert!((bend(Vec2::X, speed).x - 1.0).abs() < 1e-5);
            // Pushed into a corner it reads more than 1 on some controllers.
            assert!(bend(Vec2::splat(0.9), speed).length() < 1.0001);
            let small = bend(Vec2::new(0.0, 0.4), speed);
            assert!(small.x == 0.0 && small.y > 0.0 && small.y < 0.4, "{speed}: {small}");
        }
        assert!(bend(Vec2::Y * 0.5, 9).y > bend(Vec2::Y * 0.5, 2).y);
    }

    #[test]
    fn throttle_does_not_roll_the_ship_by_accident() {
        assert_eq!(apart(Vec2::new(0.3, 0.9)).x, 0.0);
        assert_eq!(apart(Vec2::new(-1.0, 0.0)), Vec2::new(-1.0, 0.0));
        assert!(apart(Vec2::new(0.7, 0.7)).min_element() > 0.3);
    }

    #[test]
    fn every_button_has_a_key_of_its_own_that_flies() {
        for (i, (knob, key)) in KEYS.into_iter().enumerate() {
            assert!(KEYS[i + 1..].iter().all(|(k, c)| *k != knob && *c != key), "{knob:?}");
            assert!(HELM.contains(&key) || matches!(knob, Knob::Options | Knob::Touchpad), "{knob:?}");
            let r = Reading::default().hold(knob, true);
            assert!(r.in_use() && r.held.count_ones() == 1 && !r.without(knob).in_use());
        }
    }

    #[test]
    fn a_menu_can_be_worked_without_the_keyboard() {
        use KeyCode::*;
        // What `src/menu.rs` and the shortcuts in `src/ui.rs` listen to.
        for key in [ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Enter, Escape, Tab, KeyM] {
            assert!(MENU.iter().any(|(_, keys)| *keys == [key]), "{key:?}");
        }
        assert_eq!(keys_of(Knob::L1, false), [ShiftLeft, Tab]);
        assert!(MENU.iter().all(|(knob, _)| KEYS.iter().any(|k| k.0 == *knob)) && keys_of(Knob::R2, false).is_empty());
        let (mut grasp, mut keys) = (Grasp::default(), ButtonInput::default());
        for (knob, list) in MENU {
            grasp.turn(&Reading::default().hold(knob, true), false, &mut keys);
            assert!(list.iter().all(|k| keys.pressed(*k)) && keys.get_pressed().count() == list.len(), "{knob:?}");
            grasp.turn(&Reading::default(), false, &mut keys);
            assert_eq!(keys.get_pressed().count(), 0, "{knob:?}");
        }
    }

    #[test]
    fn a_button_held_from_a_menu_into_flight_does_nothing_there() {
        let (mut grasp, mut keys) = (Grasp::default(), ButtonInput::default());
        let (rest, back) = (Reading::default(), Reading::default().hold(Knob::Circle, true));
        grasp.turn(&back, false, &mut keys);
        assert!(keys.pressed(KeyCode::Escape));
        // The pause is over, the thumb still down.
        for _ in 0..3 {
            grasp.turn(&back, true, &mut keys);
            assert_eq!(keys.get_pressed().count(), 0);
        }
        // Another button works meanwhile, and this one once it was let go.
        grasp.turn(&back.hold(Knob::L2, true), true, &mut keys);
        assert!(keys.pressed(KeyCode::ShiftLeft) && !keys.pressed(KeyCode::KeyX));
        grasp.turn(&rest, true, &mut keys);
        grasp.turn(&back, true, &mut keys);
        assert!(keys.pressed(KeyCode::KeyX) && !keys.pressed(KeyCode::ShiftLeft));
        // And the other way: whoever stops the ship as a dialog opens does not close it.
        grasp.turn(&back, false, &mut keys);
        assert_eq!(keys.get_pressed().count(), 0);
    }

    #[test]
    fn aiming_gets_calmer_near_the_mark_but_never_stops() {
        assert_eq!((steady(0.0), steady(1.0)), (0.45, 1.0));
        assert!((0..20).all(|i| steady(i as f32 * 0.01) <= steady((i + 1) as f32 * 0.01)));
    }

    #[test]
    fn only_what_happens_to_this_ship_is_felt() {
        let far = Vec3::X * 4000.0;
        assert!([Cue::Fire(far), Cue::ShieldHit(far), Cue::Hit(far), Cue::Boom(far), Cue::Coin, Cue::Click].into_iter().all(|c| thump(c, Vec3::ZERO).is_none()));
        for cue in [Cue::Fire(Vec3::ZERO), Cue::ShieldHit(Vec3::ZERO), Cue::Hurt, Cue::Boom(Vec3::ZERO), Cue::Scoop, Cue::Charge, Cue::Leap, Cue::Arrive, Cue::Clamp, Cue::Launch, Cue::Deny, Cue::Alarm] {
            let (strength, sharpness, seconds) = thump(cue, Vec3::ZERO).unwrap();
            assert!((0.0..=1.0).contains(&strength) && (0.0..=1.0).contains(&sharpness) && seconds < 1.0, "{cue:?}");
        }
        assert!(glow(1.0, 1.0).y > glow(0.0, 1.0).y && glow(1.0, 0.2) == glow(0.0, 0.2));
    }

    #[test]
    fn held_buttons_need_a_fresh_press_after_a_menu() {
        let mut app = App::new();
        app.init_resource::<Pad>()
            .init_resource::<Front>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(State::new(Screen::Flight))
            .add_message::<KeyboardInput>()
            .add_systems(Update, press);
        let held = Reading::default().hold(Knob::Triangle, true).hold(Knob::R2, true);
        for (sheet, reading, active) in [(Sheet::Pause, held, false), (Sheet::None, held, false), (Sheet::None, Reading::default(), false), (Sheet::None, held, true)] {
            app.world_mut().resource_mut::<Front>().sheet = sheet;
            app.world_mut().resource_mut::<Pad>().now = reading;
            app.update();
            let keys = app.world().resource::<ButtonInput<KeyCode>>();
            assert_eq!(keys.just_pressed(KeyCode::KeyB), active);
            assert_eq!(keys.pressed(KeyCode::ControlLeft), active);
        }
    }

    /// Apple lets a program make up a controller. This one checks that each button ends up where it belongs.
    #[test]
    fn a_made_up_controller_reads_right() {
        // SAFETY: nobody else knows this controller, and it never leaves this thread.
        unsafe {
            let made = GCController::controllerWithExtendedGamepad();
            let p = made.extendedGamepad().unwrap();
            assert_eq!(look(&p), Reading::default());
            p.leftThumbstick().setValueForXAxis_yAxis(-0.5, 1.0);
            p.rightThumbstick().setValueForXAxis_yAxis(0.25, -1.0);
            for (button, knob) in [(p.buttonA(), Knob::Cross), (p.buttonB(), Knob::Circle), (p.buttonX(), Knob::Square), (p.buttonY(), Knob::Triangle), (p.leftShoulder(), Knob::L1), (p.rightShoulder(), Knob::R1), (p.leftTrigger(), Knob::L2), (p.rightTrigger(), Knob::R2), (p.buttonMenu(), Knob::Options)] {
                button.setValue(1.0);
                let r = look(&p);
                assert_eq!((r.held, r.left, r.right), (1 << knob as u16, Vec2::new(-0.5, 1.0), Vec2::new(0.25, -1.0)), "{knob:?}");
                button.setValue(0.0);
            }
            // It has no touchpad, so the small button on the left opens the chart.
            let small = p.buttonOptions().unwrap();
            small.setValue(1.0);
            assert_eq!(look(&p).held, 1 << Knob::Touchpad as u16);
            small.setValue(0.0);
            for (x, y, knob) in [(0.0, 1.0, Knob::Up), (0.0, -1.0, Knob::Down), (-1.0, 0.0, Knob::Left), (1.0, 0.0, Knob::Right)] {
                p.dpad().setValueForXAxis_yAxis(x, y);
                assert_eq!(look(&p).held, 1 << knob as u16, "{knob:?}");
            }
        }
    }
}
