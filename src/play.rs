//! Flying: the player's hands, everyone else's minds, shots, wrecks, salvage, berthing and jumping.

use bevy::{gltf::GltfMaterialName, input::mouse::AccumulatedMouseMotion, prelude::*};

use crate::{
    adrift::{self, ARRIVAL},
    effects::{Ball, Blast, Flame, explode, lathe, ripple},
    career::{Career, Fitting, Jump, Refusal},
    duty::{self, Check, Down, Errand, Quarry, Ward},
    flight::{self, BURR, Berth, COIL, DRAYMAN, Foe, Handling, LANE, LANTERN, MOTH, Mind, Motion, RAMPART, REEDS, SALTWING, SHARD, SNARE, Stick},
    folk::{Quarrel, Side, VISITORS, WORTH_IT, enemies, haunt},
    galaxy::{Galaxy, Rng},
    market::{CAPTIVES, GOODS, ICE, LAWLESS, UNSTAMPED},
    menu::Ring,
    pad::Pad,
    scene::{Arrive, Drift, FOV, MainCamera, Models, Plated, Rock, STATION},
    settings::Settings,
    solid,
    sky::Local as InSystem,
    voice::Line,
    warn::{COOLED, Gauges},
};

pub const SHOT_SPEED: f32 = 900.0;
pub const JUMP_CHARGE: f32 = 4.0;
pub const JUMP_TUNNEL: f32 = 2.6;
/// No jumping this close to a station.
const JUMP_CLEAR: f32 = 700.0;

#[derive(States, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Screen {
    #[default]
    Title,
    Flight,
    Docked,
    Over,
}

#[derive(Component)]
pub struct Player;

#[derive(Component)]
pub struct Ship {
    pub hull: f32,
    pub hull_max: f32,
    pub shield: f32,
    pub shield_max: f32,
    pub radius: f32,
    /// 0 to 1. At 1 the lances shut down until they cool to a third.
    pub heat: f32,
    pub jammed: bool,
    pub cooling: f32,
    damage: f32,
    muzzles: &'static [Vec3],
    next: usize,
    reload: f32,
    /// Seconds until the shield starts to come back.
    pub rest: f32,
    skill: f32,
    pub struck_by: Option<Side>,
}

#[derive(Component)]
pub struct Shot {
    velocity: Vec3,
    left: f32,
    side: Side,
    damage: f32,
}

/// A drifting crate, free to whoever scoops it.
#[derive(Component)]
pub struct Pod(pub usize);

/// Thrown out on purpose.
#[derive(Component)]
pub struct Shunned;

#[derive(Component)]
pub struct Plume;

#[derive(Component)]
pub struct Spark {
    velocity: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

#[derive(Resource)]
pub struct Life(pub Career);

/// Whatever the player is looking at.
#[derive(Resource, Default)]
pub struct Target(pub Option<Entity>);

/// Mouse steering works like a stick: the offset stays until you move back.
#[derive(Resource, Default)]
pub struct Hands {
    pub stick: Vec2,
    pub throttle: f32,
    pub cockpit: bool,
    /// Taken over by the tutorial, a menu or a test.
    pub auto: Option<Stick>,
    /// The hired berthing pilot is the one doing it.
    pub hired: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Leap {
    #[default]
    Idle,
    Charging(f32),
    Tunnel(f32, Jump),
}

#[derive(Resource, Default)]
pub struct Course {
    /// Where the next jump goes.
    pub to: Option<usize>,
    /// Where the pilot wants to end up, and how many jumps that takes from here.
    pub goal: Option<usize>,
    left: usize,
    pub leap: Leap,
}

impl Course {
    /// Finds the next jump on the way to the goal. On arrival there, or if there is no way, the course is done.
    pub fn plot(&mut self, galaxy: &Galaxy, here: usize, goal: Option<usize>, range: f32) {
        let path = goal.and_then(|g| galaxy.route(here, g, range)).filter(|p| p.len() > 1);
        self.to = path.as_ref().map(|p| p[1]);
        self.goal = goal.filter(|_| path.is_some());
        self.left = path.map_or(0, |p| p.len() - 1);
    }
    /// Jumps left, for the pilot to read.
    pub fn jumps(&self) -> String {
        if self.left > 1 { format!("{} jumps", self.left) } else { "1 jump".into() }
    }
}

/// What is going on around the player in this system.
#[derive(Resource)]
pub struct Traffic {
    pub rng: Rng,
    pub clock: f32,
    pub raid_in: f32,
    raids: u32,
    pub hauler_in: f32,
    /// Shot at the wrong people. Wardens will not forget until you leave.
    pub wanted: bool,
    /// The patrol and the player's hold.
    pub check: Check,
    /// For test runs: the patrol always wants a look.
    pub nosy: bool,
    /// Crates on their way out of the airlock.
    pub jetsam: Vec<usize>,
    /// Fewest raiders the next raid may bring, because somebody's job depends on it.
    pub least: u32,
    /// Has been told how to rob a hauler.
    pub hinted: bool,
    /// Raiders take the player for one of theirs.
    kin: bool,
    /// Has fired on a lawful ship during this visit.
    fired: bool,
    strays: u32,
    pub berth: BerthState,
    pub calm: bool,
    /// Seconds until each of these turns up, or never.
    hunter_in: f32,
    smuggler_in: f32,
    muster_in: f32,
    visitor_in: f32,
    /// A headhunter is here, and it is about the player.
    writ: bool,
    /// Crates the smuggler has left, and whether the offer has been made.
    stock: u32,
    offered: bool,
    /// How warm the player's ship looks from outside. The Shard comes for anything above `WARM`.
    warmth: f32,
    felt: bool,
    /// Seconds spent watching a visitor, and whether this visit has taught anything yet.
    pub watched: f32,
    learned: bool,
    /// Seconds spent lying still among the Reeds.
    still: f32,
    gift: bool,
}

const WARM: f32 = 0.30;
/// How long a visitor has to be kept in sight before something about it becomes clear.
pub const STUDY: f32 = 10.0;
const STUDY_RANGE: f32 = 1300.0;

impl Traffic {
    pub fn quarrel(&self) -> Quarrel {
        Quarrel { wanted: self.wanted, writ: self.writ, warm: self.warmth > WARM, kin: self.kin }
    }
    /// Told to hold still by a patrol.
    pub fn stopped(&self) -> bool {
        matches!(self.check, Check::Hailed { .. } | Check::Aboard { .. })
    }
    /// What to tell the pilot about the approach. Nothing on the way out, and nothing while somebody else flies or worse is going on.
    pub fn lane(&self, hired: bool, velocity: Vec3) -> Berth {
        if hired || self.wanted || self.stopped() || velocity.z < 0.0 { Berth::Away } else { self.berth.0 }
    }
    /// For test runs: everyone who could turn up does so now, one after the other.
    pub fn hurry(&mut self) {
        (self.smuggler_in, self.visitor_in, self.muster_in, self.hunter_in) = (0.5, 1.5, 6.0, 9.0);
    }
    /// 0 to 1 while there is something to find out, `None` when this visit has given all it will.
    pub fn insight(&self, known: u8) -> Option<f32> {
        (!self.learned && known < 3).then_some((self.watched / STUDY).min(1.0))
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BerthState(pub Berth);

impl Default for Traffic {
    fn default() -> Self {
        Self { rng: Rng::new(1), clock: 0.0, raid_in: 20.0, raids: 0, hauler_in: 3.0, wanted: false, check: Check::Unseen, nosy: false, jetsam: vec![], least: 0, hinted: false, kin: false, fired: false, strays: 0, berth: BerthState(Berth::Away), calm: false, hunter_in: f32::MAX, smuggler_in: f32::MAX, muster_in: f32::MAX, visitor_in: f32::MAX, writ: false, stock: 3, offered: false, warmth: 0.0, felt: false, watched: 0.0, learned: false, still: 0.0, gift: false }
    }
}

#[derive(Message, Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Fire(Vec3),
    Hit(Vec3),
    ShieldHit(Vec3),
    Boom(Vec3),
    Hurt,
    Scoop,
    Charge,
    Leap,
    Arrive,
    Clamp,
    Launch,
    Deny,
    Coin,
    Click,
    Alarm,
    /// The ship's computer has something to say about it.
    Say(Line),
}

/// What the instruments say about the player's ship.
pub fn gauges(s: &Ship, life: &Career, galaxy: &Galaxy, course: &Course) -> Gauges {
    Gauges {
        hull: s.hull / s.hull_max,
        shield: s.shield / s.shield_max,
        rest: s.rest,
        heat: s.heat,
        jammed: s.jammed,
        cooling: s.cooling,
        fuel: life.fuel,
        tank: life.range(),
        leg: course.to.map(|to| galaxy.distance(life.system, to)),
    }
}

/// A line of text for the player.
#[derive(Message, Clone)]
pub struct Note(pub String);

pub fn note(out: &mut MessageWriter<Note>, text: impl Into<String>) {
    out.write(Note(text.into()));
}

/// Things that happened, for the tutorial to watch.
#[derive(Message, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Deed {
    Launched,
    Berthed,
    Killed,
    Scooped,
    Jumped,
    Traded,
}

#[derive(Resource)]
#[cfg_attr(test, derive(Default))]
pub struct Sparks {
    bolt: Handle<Mesh>,
    ours: Handle<StandardMaterial>,
    theirs: Handle<StandardMaterial>,
    lawful: Handle<StandardMaterial>,
    strange: Handle<StandardMaterial>,
    chip: Handle<Mesh>,
    hot: Handle<StandardMaterial>,
    plume: Handle<Mesh>,
    blue: Handle<Flame>,
    ember: Handle<Flame>,
    teal: Handle<Flame>,
    amber: Handle<Flame>,
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FlightStep;

pub fn outside_tunnel(course: Res<Course>) -> bool {
    !matches!(course.leap, Leap::Tunnel(..))
}

pub struct PlayPlugin;

impl Plugin for PlayPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<Screen>()
            .init_resource::<Target>()
            .init_resource::<Hands>()
            .init_resource::<Course>()
            .init_resource::<Traffic>()
            .add_message::<Cue>()
            .add_message::<Note>()
            .add_message::<Deed>()
            .configure_sets(Update, FlightStep.after(crate::ui::Controls).run_if(in_state(Screen::Flight)).run_if(crate::ui::uncovered))
            .add_systems(Startup, load_sparks)
            .add_systems(OnEnter(Screen::Flight), launch)
            .add_systems(OnExit(Screen::Flight), clear_flight)
            .add_systems(
                Update,
                (
                    (
                        (player_input, visitors, pilots, fly, bump, guns, shots, tend_ships, reap).chain(),
                        ((pods, scraps), (traffic, duty::convoy, duty::settle).chain(), (duty::patrol, jettison, deals, duty::rob).chain(), study, berthing).chain(),
                    ).chain().run_if(outside_tunnel),
                    leap.run_if(|next: Res<NextState<Screen>>| matches!(*next, NextState::Unchanged)),
                    (duty::muster_up, duty::toughen).chain().run_if(outside_tunnel),
                    chase_camera,
                )
                    .chain()
                    .in_set(FlightStep),
            )
            .add_systems(Update, (plumes, nozzles, sparks));
    }
}

fn load_sparks(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut flames: ResMut<Assets<Flame>>) {
    let mut glow = |r: f32, g: f32, b: f32| materials.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(r, g, b), ..default() });
    let (ours, theirs, lawful) = (glow(60.0, 26.0, 5.0), glow(70.0, 5.0, 3.0), glow(4.0, 60.0, 42.0));
    let (hot, strange) = (glow(48.0, 17.0, 4.0), glow(58.0, 44.0, 66.0));
    let mut flame = |r: f32, g: f32, b: f32| flames.add(Flame { colour: Vec4::new(r, g, b, 1.0) });
    commands.insert_resource(Sparks {
        bolt: meshes.add(Capsule3d::new(0.10, 9.0).mesh().build().rotated_by(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))),
        chip: meshes.add(Cuboid::new(0.07, 0.07, 1.0)),
        plume: meshes.add(lathe(28, 16, |t| ((1.0 - t * t).sqrt() * (1.0 - 0.45 * t), t))),
        blue: flame(1.6, 4.4, 9.0),
        ember: flame(9.0, 2.2, 0.6),
        teal: flame(0.8, 7.0, 5.0),
        amber: flame(8.0, 4.4, 0.9),
        ours,
        theirs,
        lawful,
        strange,
        hot,
    });
}

// --- ships ------------------------------------------------------------------

const SALTWING_GUNS: [Vec3; 2] = [Vec3::new(1.86, -0.48, -5.2), Vec3::new(-1.86, -0.48, -5.2)];
const SNARE_GUNS: [Vec3; 2] = [Vec3::new(1.66, -0.44, -5.9), Vec3::new(-1.66, -0.44, -5.9)];
const RAMPART_GUNS: [Vec3; 4] = [Vec3::new(3.05, -0.60, -6.9), Vec3::new(-3.05, -0.92, -6.9), Vec3::new(3.05, -0.92, -6.9), Vec3::new(-3.05, -0.60, -6.9)];
const SHARD_GUNS: [Vec3; 1] = [Vec3::new(0.0, 0.0, -4.2)];
const BURR_GUNS: [Vec3; 1] = [Vec3::new(0.0, 0.0, -3.0)];
const LANTERN_GUNS: [Vec3; 2] = [Vec3::new(1.45, -0.5, -6.6), Vec3::new(-1.45, -0.5, -6.6)];

pub fn spawn_ship(commands: &mut Commands, models: &Models, fx: &Sparks, side: Side, at: Transform, velocity: Vec3, life: Option<&Career>, skill: f32) -> Entity {
    // Engine nozzles: position and radius.
    let (model, handling, nozzles, flame): (_, Handling, Vec<(Vec3, f32)>, _) = match side {
        Side::Player => (&models.saltwing, SALTWING, vec![(Vec3::new(-0.95, 0.12, 5.62), 0.52), (Vec3::new(0.95, 0.12, 5.62), 0.52), (Vec3::new(-1.62, 0.95, 5.5), 0.30), (Vec3::new(1.62, 0.95, 5.64), 0.39)], &fx.blue),
        Side::Raider => {
            let mut n = vec![(Vec3::new(0.0, 0.0, 2.7), 0.5)];
            n.extend((0..3).map(|k| {
                let a = std::f32::consts::TAU * k as f32 / 3.0 + std::f32::consts::FRAC_PI_2;
                (Vec3::new(a.cos() * 1.75, a.sin() * 1.75, 2.5), 0.33)
            }));
            (&models.burr, BURR, n, &fx.ember)
        }
        Side::Warden => (&models.lantern, LANTERN, [(0.85, 1.05), (-0.85, 1.05), (0.85, -0.75), (-0.85, -0.75)].map(|(x, y)| (Vec3::new(x, y, 4.8), 0.38)).to_vec(), &fx.teal),
        Side::Hauler => (
            &models.drayman,
            DRAYMAN,
            (0..5).map(|k| std::f32::consts::TAU * k as f32 / 5.0 + 0.3).map(|a| (Vec3::new(a.cos() * 1.55, a.sin() * 1.55, 14.4), 0.6)).collect(),
            &fx.blue,
        ),
        Side::Hunter => (&models.snare, SNARE, vec![(Vec3::new(-0.72, 0.02, 5.44), 0.50), (Vec3::new(0.72, 0.02, 5.44), 0.50)], &fx.amber),
        Side::Smuggler => (&models.moth, MOTH, (0..4).map(|k| (Vec3::new(-0.84 + k as f32 * 0.56, 0.02, 3.62), 0.22)).collect(), &fx.blue),
        Side::Muster => (&models.rampart, RAMPART, [(0.82, 0.62), (-0.82, 0.62), (0.82, -0.62), (-0.82, -0.62)].map(|(x, y)| (Vec3::new(x, y, 8.1), 0.55)).to_vec(), &fx.blue),
        // Whatever moves these, it is not fire.
        Side::Reeds => (&models.reeds, REEDS, vec![], &fx.teal),
        Side::Coil => (&models.coil, COIL, vec![], &fx.teal),
        Side::Shard => (&models.shard, SHARD, vec![], &fx.teal),
    };
    let fitted = |f| life.map_or(0, |l| l.fitted(f)) as f32;
    let (hull_max, shield_max, radius, damage, reload, muzzles): (f32, f32, f32, f32, f32, &'static [Vec3]) = match side {
        Side::Player => (100.0, 80.0 * (1.0 + 0.5 * fitted(Fitting::Shield)), 5.5, 9.0 * (1.0 + 0.33 * fitted(Fitting::Lance)), 0.11, &SALTWING_GUNS),
        Side::Raider => (52.0, 26.0 + 30.0 * skill, 4.4, 5.0 + 3.0 * skill, 0.26, &BURR_GUNS),
        Side::Warden => (130.0, 120.0, 5.5, 10.0, 0.18, &LANTERN_GUNS),
        Side::Hauler => (260.0, 60.0, 13.0, 0.0, 1.0, &[]),
        Side::Hunter => (105.0, 90.0 + 60.0 * skill, 5.2, 7.0 + 3.0 * skill, 0.17, &SNARE_GUNS),
        Side::Smuggler => (85.0, 90.0, 5.6, 0.0, 1.0, &[]),
        Side::Muster => (420.0, 260.0, 8.5, 12.0, 0.15, &RAMPART_GUNS),
        Side::Reeds => (60.0, 0.0, 5.0, 0.0, 1.0, &[]),
        Side::Coil => (500.0, 0.0, 5.0, 0.0, 1.0, &[]),
        Side::Shard => (62.0, 70.0, 4.8, 6.0 + 2.0 * skill, 0.24, &SHARD_GUNS),
    };
    let ship = Ship {
        hull: hull_max * life.map_or(1.0, |l| l.hull),
        hull_max,
        shield: shield_max,
        shield_max,
        radius,
        heat: 0.0,
        jammed: false,
        cooling: 0.22 * (1.0 + 0.45 * fitted(Fitting::Radiator)),
        damage,
        muzzles,
        next: 0,
        reload,
        rest: 0.0,
        skill,
        struck_by: None,
    };
    let mut spawned = commands.spawn((side, ship, handling, Stick::default(), Motion { velocity, spin: Vec3::ZERO }, WorldAssetRoot(model.clone()), Plated(match side { Side::Hauler => 2.4, Side::Muster => 1.5, _ => 1.0 }), at));
    spawned.with_children(|p| {
        for (at, r) in nozzles {
            p.spawn((Plume, Mesh3d(fx.plume.clone()), MeshMaterial3d(flame.clone()), bevy::light::NotShadowCaster, Transform::from_translation(at).with_scale(Vec3::new(r, r, 0.01))));
        }
    });
    // Everyone else is left behind on a jump. The player's own ship must not be.
    if side != Side::Player {
        spawned.insert(InSystem);
    }
    spawned.id()
}

#[allow(clippy::too_many_arguments)]
fn launch(
    mut commands: Commands,
    models: Res<Models>,
    fx: Res<Sparks>,
    life: Res<Life>,
    drift: Res<Drift>,
    mut hands: ResMut<Hands>,
    mut traffic: ResMut<Traffic>,
    mut course: ResMut<Course>,
    mut target: ResMut<Target>,
    mut camera: Single<&mut Transform, With<MainCamera>>,
    mut cues: MessageWriter<Cue>,
    mut deeds: MessageWriter<Deed>,
) {
    let at = Transform::from_translation(STATION + Vec3::new(0.0, 0.0, -205.0));
    let ship = spawn_ship(&mut commands, &models, &fx, Side::Player, at, Vec3::NEG_Z * 70.0, Some(&life.0), 1.0);
    commands.entity(ship).insert(Player);
    **camera = at * Transform::from_xyz(0.0, 4.0, 17.0);
    *hands = Hands { throttle: 0.45, cockpit: hands.cockpit, ..default() };
    *traffic = fresh_traffic(&life.0, &drift, traffic.calm);
    course.leap = Leap::Idle;
    // A new drive may have made the way shorter.
    if let Some(goal) = course.goal {
        course.plot(&drift.0, life.0.system, Some(goal), life.0.range());
    }
    target.0 = None;
    cues.write(Cue::Launch);
    cues.write(Cue::Say(Line::Launch));
    deeds.write(Deed::Launched);
}

fn fresh_traffic(life: &Career, drift: &Drift, calm: bool) -> Traffic {
    let mut rng = Rng::new(drift.0.systems[life.system].seed ^ (life.day * 100.0) as u64 ^ life.record.jumps as u64);
    let system = &drift.0.systems[life.system];
    let mut due = |chance: f32, from: f32, to: f32| if !calm && rng.unit() < chance { rng.range(from, to) } else { f32::MAX };
    let guest = haunt(&drift.0, life.system);
    // The higher the price, the likelier that somebody has done the sums.
    let hunter_in = due(if life.price >= WORTH_IT { (0.25 + life.price as f32 / 3000.0).min(0.85) } else { 0.0 }, 30.0, 100.0);
    let smuggler_in = due(if system.order < 0.75 { 0.45 } else { 0.12 }, 14.0, 60.0);
    let muster_in = due(if guest == Some(2) { 0.6 } else if system.order > 0.6 { 0.3 } else { 0.05 }, 2.0, 30.0);
    let visitor_in = due(if guest.is_some() { 0.75 } else { 0.0 }, 8.0, 35.0);
    Traffic { raid_in: rng.range(9.0, 24.0), hauler_in: rng.range(1.0, 5.0), rng, calm, hunter_in, smuggler_in, muster_in, visitor_in, wanted: life.outlaw() && system.order > 0.45, kin: life.outlaw(), ..default() }
}

fn clear_flight(mut course: ResMut<Course>, mut commands: Commands, gone: Query<Entity, Or<(With<Ship>, With<Shot>, With<Pod>, With<Scrap>)>>) {
    course.leap = Leap::Idle;
    for e in &gone {
        commands.entity(e).despawn();
    }
}

// --- control ----------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn player_input(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    windows: Query<&Window>,
    settings: Res<Settings>,
    time: Res<Time>,
    mut hands: ResMut<Hands>,
    mut target: ResMut<Target>,
    mut course: ResMut<Course>,
    life: Res<Life>,
    drift: Res<Drift>,
    mut player: Query<(&Transform, &Motion, &mut Stick), With<Player>>,
    others: Query<(Entity, &Transform, &Motion, &Side), Without<Player>>,
    traffic: Res<Traffic>,
    (pad, ring, mut notes, mut cues): (Res<Pad>, Res<Ring>, MessageWriter<Note>, MessageWriter<Cue>),
) {
    let Ok((at, motion, mut stick)) = player.single_mut() else { return };
    let dt = time.delta_secs();
    if dt == 0.0 {
        return;
    }
    if let Some(auto) = hands.auto {
        *stick = auto;
        return;
    }
    let axis = |neg: &[KeyCode], pos: &[KeyCode]| keys.any_pressed(pos.iter().copied()) as i32 as f32 - keys.any_pressed(neg.iter().copied()) as i32 as f32;
    use KeyCode::*;
    // The mouse is only ours while the window is in front.
    if windows.iter().any(|w| w.focused) {
        hands.stick = (hands.stick + mouse.delta * settings.mouse()).clamp_length_max(1.0);
    }
    // Drifts back to the middle, slowly enough to hold a turn.
    hands.stick *= (-1.1 * dt).exp();
    let mut helm = pad.helm(settings.stick_speed);
    let engines = pad.engines();
    hands.throttle = (hands.throttle + (axis(&[KeyS], &[KeyW]) + engines.y) * dt * 0.8).clamp(0.0, 1.0);
    if keys.just_pressed(KeyX) {
        hands.throttle = 0.0;
    }
    if keys.just_pressed(KeyV) {
        hands.cockpit = !hands.cockpit;
    }
    let hostile = |side: &Side| enemies(*side, Side::Player, traffic.quarrel());
    if helm != Vec2::ZERO
        && let Some((_, t, m, _)) = target.0.and_then(|t| others.get(t).ok()).filter(|o| hostile(o.3) && o.1.translation.distance(at.translation) < 1100.0)
        && let Some(goal) = flight::lead(at.translation, t.translation, m.velocity - motion.velocity, SHOT_SPEED)
    {
        helm *= crate::pad::steady(at.forward().angle_between(goal - at.translation));
    }
    let pull = |v: f32| v.signum() * (v.abs() - 0.04).max(0.0) / 0.96;
    *stick = Stick {
        turn: Vec3::new((axis(&[ArrowDown], &[ArrowUp]) + helm.y) * settings.up() - pull(hands.stick.y), axis(&[ArrowRight], &[ArrowLeft]) - helm.x - pull(hands.stick.x), axis(&[KeyD], &[KeyA]) - engines.x),
        throttle: hands.throttle,
        strafe: Vec2::new(axis(&[KeyQ], &[KeyE]), axis(&[KeyF], &[KeyR])),
        boost: keys.any_pressed([ShiftLeft, ShiftRight]),
        drift: keys.pressed(Space),
        fire: !ring.held && (buttons.pressed(MouseButton::Left) || keys.pressed(ControlLeft) || keys.pressed(Enter)),
    };

    if keys.just_pressed(KeyT) || buttons.just_pressed(MouseButton::Right) {
        // Whatever is closest to the crosshair, enemies first.
        target.0 = others
            .iter()
            .map(|(e, t, _, side)| {
                let gap = t.translation - at.translation;
                (e, at.forward().angle_between(gap) - if hostile(side) { 0.6 } else { 0.0 })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|t| t.0);
    }
    if keys.just_pressed(KeyJ) {
        match (course.leap, course.to) {
            (Leap::Charging(_), _) => {
                course.leap = Leap::Idle;
                note(&mut notes, "Jump called off.");
            }
            (Leap::Idle, None) => {
                note(&mut notes, if pad.flying { "No course set. The touchpad opens the chart." } else { "No course set. Open the chart with M." });
                cues.write(Cue::Deny);
            }
            (Leap::Idle, Some(to)) => match life.0.can_jump(&drift.0, to) {
                Err(why) => {
                    note(&mut notes, why.text());
                    cues.write(Cue::Deny);
                }
                Ok(_) if at.translation.distance(STATION) < JUMP_CLEAR => {
                    note(&mut notes, "Too close to the station to jump.");
                    cues.write(Cue::Deny);
                }
                Ok(_) => {
                    course.leap = Leap::Charging(0.0);
                    cues.write(Cue::Charge);
                    cues.write(Cue::Say(Line::Charge));
                }
            },
            _ => {}
        }
    }
}

fn pilots(time: Res<Time>, traffic: Res<Traffic>, mut ships: Query<(Entity, &Transform, &Motion, &Side, &Ship, Option<&mut Mind>, &mut Stick, Option<&Errand>)>) {
    let dt = time.delta_secs();
    let quarrel = traffic.quarrel();
    let seen: Vec<_> = ships.iter().map(|(e, t, m, s, ..)| (e, t.translation, m.velocity, *s)).collect();
    for (me, at, motion, side, ship, mind, mut stick, errand) in &mut ships {
        let Some(mut mind) = mind else { continue };
        let foe = seen
            .iter()
            // Raiders pick on the weak. They leave anyone in a uniform alone until it shoots first.
            .filter(|(e, _, _, s)| *e != me && enemies(*side, *s, quarrel) && !(*side == Side::Raider && matches!(s, Side::Warden | Side::Muster | Side::Hunter) && ship.struck_by != Some(*s)))
            .map(|f| (f, f.1.distance(at.translation)))
            // A smuggler only runs once the law is close.
            .filter(|(_, d)| *d < if *side == Side::Smuggler { 1500.0 } else { 5000.0 } && !side.meek())
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(f, _)| Foe { at: f.1, velocity: f.2 });
        // Raiders lose their nerve. Smugglers never had any.
        let nerve = match side { Side::Raider => ship.hull / ship.hull_max, Side::Smuggler => 0.0, _ => 1.0 };
        let busy = foe.is_some();
        let (next, mut wish) = flight::think(*mind, at, motion, foe, nerve, ship.skill, SHOT_SPEED, dt);
        *mind = next;
        if let (Some(errand), false) = (errand, busy) {
            let far = at.translation.distance(errand.to) - errand.near;
            let (turn, angle) = flight::steer(at, motion.spin, errand.to);
            wish = match far {
                f if f <= 0.0 => Stick::default(),
                f => Stick { turn, throttle: if angle > 0.9 { 0.2 } else { (f / 260.0).clamp(0.12, 1.0) }, boost: f > 450.0 && angle < 0.3, ..default() },
            };
        }
        // Steer clear of the station.
        let gap = at.translation - STATION;
        let ahead = gap + motion.velocity * 2.5;
        if !side.meek() && ahead.length() < 330.0 {
            wish.turn = flight::steer(at, motion.spin, at.translation + gap.normalize_or(Vec3::Y) * 1000.0).0;
            wish.fire = false;
        }
        *stick = wish;
    }
}

fn fly(time: Res<Time>, mut ships: Query<(&mut Transform, &mut Motion, &Stick, &Handling, Has<Player>)>) {
    for (mut at, mut motion, stick, hull, _) in &mut ships {
        flight::advance(&mut at, &mut motion, stick, hull, time.delta_secs());
    }
}

/// Rocks and the station are hard.
fn bump(drift: Res<Drift>, life: Res<Life>, mut ships: Query<(&mut Transform, &mut Motion, &mut Ship, Has<Player>)>, rocks: Query<(&Transform, &Rock), Without<Ship>>, mut cues: MessageWriter<Cue>) {
    let harbour = drift.0.systems[life.0.system].harbour();
    for (mut at, mut motion, mut ship, mine) in &mut ships {
        let mut push = None;
        for (rock, r) in &rocks {
            let gap = at.translation - rock.translation;
            let near = r.radius * 0.92 + ship.radius * 0.6;
            if gap.length_squared() < near * near {
                push = Some((gap.normalize_or(Vec3::Y), near - gap.length()));
            }
        }
        let (out, gap) = solid::nearest(harbour, at.translation - STATION);
        if gap < ship.radius * 0.6 {
            push = Some((out, ship.radius * 0.6 - gap));
        }
        let Some((normal, depth)) = push else { continue };
        at.translation += normal * depth;
        let into = -motion.velocity.dot(normal);
        if into > 0.0 {
            motion.velocity += normal * into * 1.5;
            if into > 18.0 {
                hurt(&mut ship, into * 0.35, None);
                cues.write(Cue::Hit(at.translation));
                if mine {
                    cues.write(Cue::Hurt);
                }
            }
        }
    }
}

// --- guns -------------------------------------------------------------------

/// Shields first, then hull. Returns true if the shield took all of it.
fn hurt(ship: &mut Ship, damage: f32, by: Option<Side>) -> bool {
    let soaked = damage.min(ship.shield);
    ship.shield -= soaked;
    ship.hull -= damage - soaked;
    ship.rest = 4.0;
    ship.struck_by = by.or(ship.struck_by);
    soaked >= damage
}

fn guns(
    time: Res<Time>,
    fx: Res<Sparks>,
    target: Res<Target>,
    mut commands: Commands,
    mut ships: Query<(&Transform, &Motion, &Stick, &Side, &mut Ship, &mut Reload)>,
    marks: Query<(&Transform, &Motion), With<Ship>>,
    mut cues: MessageWriter<Cue>,
) {
    for (at, motion, stick, side, mut ship, mut reload) in &mut ships {
        reload.0 -= time.delta_secs();
        if !stick.fire || reload.0 > 0.0 || ship.jammed || ship.muzzles.is_empty() {
            continue;
        }
        reload.0 = ship.reload;
        let muzzle = at.transform_point(ship.muzzles[ship.next % ship.muzzles.len()]);
        ship.next += 1;
        let mut aim = *at.forward();
        if *side == Side::Player {
            ship.heat += 0.032;
            if ship.heat >= 1.0 {
                ship.jammed = true;
            }
            // Gimbals: near the lead point, the lances finish the aiming.
            if let Some((t, m)) = target.0.and_then(|t| marks.get(t).ok())
                && let Some(lead) = flight::lead(muzzle, t.translation, m.velocity - motion.velocity, SHOT_SPEED)
            {
                let want = (lead - muzzle).normalize();
                if want.angle_between(aim) < 0.055 {
                    aim = want;
                }
            }
        }
        let paint = match side {
            Side::Raider | Side::Hunter => &fx.theirs,
            Side::Warden | Side::Muster => &fx.lawful,
            Side::Shard => &fx.strange,
            _ => &fx.ours,
        };
        commands.spawn((
            InSystem,
            Shot { velocity: aim * SHOT_SPEED + motion.velocity, left: 1.5, side: *side, damage: ship.damage },
            Mesh3d(fx.bolt.clone()),
            MeshMaterial3d(paint.clone()),
            bevy::light::NotShadowCaster,
            Transform::from_translation(muzzle).looking_to(aim, at.up()),
        ));
        cues.write(Cue::Fire(muzzle));
    }
}

/// Seconds until the next shot.
#[derive(Component, Default)]
pub struct Reload(f32);

#[allow(clippy::too_many_arguments)]
fn shots(
    time: Res<Time>,
    fx: Res<Sparks>,
    mut commands: Commands,
    mut traffic: ResMut<Traffic>,
    mut shots: Query<(Entity, &mut Transform, &mut Shot), Without<Ship>>,
    mut ships: Query<(Entity, &Transform, &Motion, &Side, &mut Ship)>,
    target: Res<Target>,
    (ball, mut blasts): (Res<Ball>, ResMut<Assets<Blast>>),
    rocks: Query<(&Transform, &Rock), (Without<Shot>, Without<Ship>)>,
    settings: Res<Settings>,
    drift: Res<Drift>,
    mut life: ResMut<Life>,
    mut cues: MessageWriter<Cue>,
    mut notes: MessageWriter<Note>,
) {
    let dt = time.delta_secs();
    for (e, mut at, mut shot) in &mut shots {
        shot.left -= dt;
        let (from, to) = (at.translation, at.translation + shot.velocity * dt);
        at.translation = to;
        let mut first: Option<(f32, Vec3)> = None;
        for (who, ship_at, motion, side, mut ship) in &mut ships {
            // The player can hit anyone. Everyone else has learnt to shoot past their friends.
            if *side == shot.side || (shot.side != Side::Player && !enemies(shot.side, *side, traffic.quarrel())) {
                continue;
            }
            // Swept against where the ship was, so nothing slips through between frames.
            if let Some(t) = flight::strike(from, to, ship_at.translation - motion.velocity * dt * 0.5, ship.radius) {
                let place = from.lerp(to, t);
                let harm = if *side == Side::Player { settings.level.rules().harm } else { 1.0 };
                let soaked = hurt(&mut ship, shot.damage * harm, Some(shot.side));
                cues.write(if soaked { Cue::ShieldHit(place) } else { Cue::Hit(place) });
                if *side == Side::Player {
                    cues.write(Cue::Hurt);
                }
                if shot.side == Side::Player && *side == Side::Raider && traffic.kin {
                    traffic.kin = false;
                    note(&mut notes, "The raiders took you for one of theirs. Not any more.");
                }
                // Stray bolts happen. A lawful ship in the sights is no accident, and neither is the fifth bolt.
                if shot.side == Side::Player && side.lawful() && target.0 != Some(who) && traffic.strays < 4 && !traffic.fired {
                    traffic.strays += 1;
                    if traffic.strays == 1 {
                        note(&mut notes, "That was a lawful ship. Mind where you shoot.");
                    }
                } else if shot.side == Side::Player && side.lawful() && !traffic.fired {
                    traffic.fired = true;
                    let order = drift.0.systems[life.0.system].order;
                    traffic.wanted = order >= LAWLESS;
                    life.0.crime(250, order);
                    note(&mut notes, if traffic.wanted { "You fired on a lawful ship. The wardens want a word, and there is a price on you." } else { "You fired on a lawful ship. Out here, hardly anyone will hear of it." });
                    if traffic.wanted {
                        cues.write(Cue::Say(Line::Price));
                    }
                }
                if soaked {
                    ripple(&mut commands, &ball, &mut blasts, who, ship.radius, place - ship_at.translation);
                } else {
                    burst(&mut commands, &fx, place, motion.velocity, &fx.hot, 9, 26.0, 0.5);
                }
                first = Some((t, place));
                break;
            }
        }
        if first.is_none() {
            for (rock, r) in &rocks {
                if let Some(t) = flight::strike(from, to, rock.translation, r.radius * 0.9) {
                    let place = from.lerp(to, t);
                    burst(&mut commands, &fx, place, Vec3::ZERO, &fx.hot, 4, 20.0, 0.4);
                    first = Some((t, place));
                    break;
                }
            }
        }
        if first.is_some() || shot.left <= 0.0 {
            commands.entity(e).despawn();
        }
    }
}

fn tend_ships(time: Res<Time>, mut ships: Query<&mut Ship>, new: Query<Entity, (With<Ship>, Without<Reload>)>, mut commands: Commands) {
    for e in &new {
        commands.entity(e).insert(Reload::default());
    }
    let dt = time.delta_secs();
    for mut ship in &mut ships {
        ship.rest -= dt;
        if ship.rest <= 0.0 {
            ship.shield = (ship.shield + ship.shield_max * 0.10 * dt).min(ship.shield_max);
        }
        ship.heat = (ship.heat - ship.cooling * dt).max(0.0);
        if ship.jammed && ship.heat < COOLED {
            ship.jammed = false;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn reap(
    mut commands: Commands,
    fx: Res<Sparks>,
    models: Res<Models>,
    ball: Res<Ball>,
    mut blasts: ResMut<Assets<Blast>>,
    mut traffic: ResMut<Traffic>,
    mut life: ResMut<Life>,
    mut target: ResMut<Target>,
    dead: Query<(Entity, &Transform, &Motion, &Side, &Ship, Option<&Quarry>, Option<&Ward>)>,
    drift: Res<Drift>,
    mut downs: MessageWriter<Down>,
    mut next: ResMut<NextState<Screen>>,
    mut cues: MessageWriter<Cue>,
    mut notes: MessageWriter<Note>,
    mut deeds: MessageWriter<Deed>,
) {
    let order = drift.0.systems[life.0.system].order;
    for (e, at, motion, side, ship, mark, ward) in &dead {
        if *side == Side::Player {
            life.0.hull = (ship.hull / ship.hull_max).clamp(0.0, 1.0);
        }
        if ship.hull > 0.0 {
            continue;
        }
        explode(&mut commands, &ball, &mut blasts, at.translation, motion.velocity * 0.4, ship.radius);
        burst(&mut commands, &fx, at.translation, motion.velocity * 0.4, &fx.hot, 70, ship.radius * 14.0, 1.9);
        cues.write(Cue::Boom(at.translation));
        commands.entity(e).despawn();
        if target.0 == Some(e) {
            target.0 = None;
        }
        let mine = ship.struck_by == Some(Side::Player);
        downs.write(Down { side: *side, mine, mark: mark.map(|m| m.job), ward: ward.map(|w| w.job) });
        match side {
            Side::Player => next.set(Screen::Over),
            Side::Raider if mine => {
                // Nobody pays an outlaw for it.
                let bounty = if life.0.outlaw() { 0 } else { 90 + (ship.skill * 260.0) as i64 };
                life.0.credits += bounty;
                life.0.record.raiders += 1;
                // They pool their money. Headhunters do not ask who is paying.
                life.0.price += 25;
                note(&mut notes, if bounty > 0 { format!("Raider down. {bounty} credits from the wardens.") } else { "Raider down. The wardens do not pay outlaws.".into() });
                deeds.write(Deed::Killed);
            }
            Side::Hunter if mine => {
                life.0.price = 0;
                traffic.writ = false;
                note(&mut notes, "The headhunter is gone, and the writ on you with it.");
            }
            Side::Muster | Side::Warden | Side::Hauler if mine => {
                life.0.crime(if *side == Side::Hauler { 500 } else { 900 }, order);
                note(&mut notes, format!("People will remember this. The price on you is {} credits.", life.0.price));
                cues.write(Cue::Say(Line::Price));
            }
            Side::Shard if mine => note(&mut notes, "The light goes out, and the blades drift apart."),
            _ => {}
        }
        let n = match side {
            Side::Raider => 1 + traffic.rng.below(3),
            Side::Hauler => 4 + traffic.rng.below(4),
            Side::Smuggler => 2 + traffic.rng.below(3),
            Side::Hunter => 2,
            Side::Shard => 1,
            _ => 0,
        };
        let goods: Vec<_> = {
            // The practice drone carries nothing that needs explaining.
            let side = if traffic.calm { Side::Hunter } else { *side };
            (0..n).map(|_| duty::loot(side, &mut traffic.rng)).collect()
        };
        crates(&mut commands, &models, &mut traffic.rng, at.translation, motion.velocity * 0.08, &goods);
        // Whatever the visitors fly, it does not leave girders behind.
        for i in 0..if side.visitor().is_some() { 0 } else { 8 + ship.radius as usize / 2 } {
            let rng = &mut traffic.rng;
            let out = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)).normalize_or(Vec3::Y);
            commands.spawn((
                InSystem,
                Scrap(rng.range(25.0, 50.0)),
                Motion { velocity: motion.velocity * 0.3 + out * rng.range(2.0, 15.0), spin: out.cross(Vec3::Y) * rng.range(0.3, 1.8) },
                Plated(1.2),
                WorldAssetRoot(models.scrap[i % 4].clone()),
                Transform { translation: at.translation + out * ship.radius * 0.5, rotation: Quat::from_scaled_axis(out * 5.0), scale: Vec3::splat(rng.range(0.8, 1.9) * (ship.radius / 6.0).clamp(0.9, 1.8)) },
            ));
        }
    }
}

/// A piece of a ship, for as long as anyone cares to look.
#[derive(Component)]
pub struct Scrap(f32);

fn scraps(time: Res<Time>, mut commands: Commands, mut pieces: Query<(Entity, &mut Transform, &Motion, &mut Scrap)>) {
    let dt = time.delta_secs();
    for (e, mut at, motion, mut scrap) in &mut pieces {
        scrap.0 -= dt;
        at.translation += motion.velocity * dt;
        at.rotate(Quat::from_scaled_axis(motion.spin * dt));
        if scrap.0 < 1.5 {
            at.scale *= (-2.0 * dt).exp();
        }
        if scrap.0 <= 0.0 {
            commands.entity(e).despawn();
        }
    }
}

/// Crates tumbling away from one point.
pub fn crates(commands: &mut Commands, models: &Models, rng: &mut Rng, at: Vec3, velocity: Vec3, goods: &[usize]) {
    for good in goods {
        let kick = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * 9.0;
        commands.spawn((
            InSystem,
            Pod(*good),
            Motion { velocity: velocity + kick, spin: kick * 0.08 },
            Plated(1.6),
            WorldAssetRoot(models.cargo[*good].clone()),
            Transform::from_translation(at + kick * 0.6).with_scale(Vec3::splat(1.4)),
        ));
    }
}

/// What the player throws out leaves by the back, and the scoop knows better than to take it in again.
fn jettison(mut commands: Commands, models: Res<Models>, mut state: ResMut<Traffic>, player: Query<(&Transform, &Motion), With<Player>>) {
    let Ok((me, motion)) = player.single() else { return };
    for good in std::mem::take(&mut state.jetsam) {
        let kick = Vec3::new(state.rng.range(-1.0, 1.0), state.rng.range(-1.0, 1.0), 0.0) * 8.0;
        commands.spawn((
            InSystem,
            Pod(good),
            Shunned,
            Motion { velocity: motion.velocity * 0.6 + me.back() * 35.0 + me.rotation * kick, spin: kick * 0.1 },
            Plated(1.6),
            WorldAssetRoot(models.cargo[good].clone()),
            Transform::from_translation(me.translation + me.back() * 12.0 + me.rotation * kick * 0.3).with_scale(Vec3::splat(1.4)),
        ));
    }
}

// --- salvage, traffic, wardens ------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn pods(
    time: Res<Time>,
    mut commands: Commands,
    mut life: ResMut<Life>,
    mut pods: Query<(Entity, &mut Transform, &mut Motion, &Pod, Has<Shunned>), Without<Player>>,
    player: Query<(&Transform, &Motion), With<Player>>,
    mut cues: MessageWriter<Cue>,
    mut notes: MessageWriter<Note>,
    mut deeds: MessageWriter<Deed>,
    mut told: Local<f32>,
) {
    let dt = time.delta_secs();
    *told -= dt;
    for (e, mut at, mut motion, pod, shunned) in &mut pods {
        motion.velocity *= (-0.4 * dt).exp();
        at.translation += motion.velocity * dt;
        at.rotate(Quat::from_scaled_axis(motion.spin * dt));
        let Ok((ship, ship_motion)) = player.single() else { continue };
        if shunned {
            continue;
        }
        let gap = ship.translation - at.translation;
        if gap.length() < 90.0 && life.0.loaded() < life.0.space() {
            // The scoop draws crates in, so nobody has to hit a two-metre drum by eye.
            motion.velocity = motion.velocity.lerp(gap.normalize_or_zero() * 45.0 + ship_motion.velocity, (dt * 3.0).min(1.0));
        } else if gap.length() < 90.0 {
            // Once, however many crates there are and however long the pilot circles them.
            if *told <= 0.0 {
                note(&mut notes, "The hold is full.");
                cues.write(Cue::Say(Line::Full));
            }
            *told = 12.0;
        }
        if gap.length() < 9.0 {
            match life.0.scoop(pod.0) {
                Ok(()) => {
                    note(&mut notes, match pod.0 {
                        CAPTIVES => "That was no crate. Someone is alive in there. A station with wardens will take them home.".into(),
                        UNSTAMPED => "Scooped an unstamped crate.".into(),
                        good => format!("Scooped a crate of {}.", GOODS[good].name.to_lowercase()),
                    });
                    cues.write(Cue::Scoop);
                    deeds.write(Deed::Scooped);
                    commands.entity(e).despawn();
                }
                Err(Refusal::Space) => {}
                Err(_) => {}
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn traffic(
    time: Res<Time>,
    mut commands: Commands,
    models: Res<Models>,
    fx: Res<Sparks>,
    drift: Res<Drift>,
    life: Res<Life>,
    settings: Res<Settings>,
    mut state: ResMut<Traffic>,
    player: Query<&Transform, With<Player>>,
    sides: Query<&Side>,
    mut notes: MessageWriter<Note>,
    mut cues: MessageWriter<Cue>,
) {
    let Ok(me) = player.single() else { return };
    let dt = time.delta_secs();
    let system = &drift.0.systems[life.0.system];
    state.clock += dt;
    state.hauler_in -= dt;
    state.raid_in -= dt;
    let count = |s: Side| sides.iter().filter(|x| **x == s).count();

    if state.hauler_in <= 0.0 && count(Side::Hauler) < 2 {
        state.hauler_in = state.rng.range(50.0, 110.0);
        let turn = state.rng.range(0.0, std::f32::consts::TAU);
        let from = STATION + Vec3::new(turn.cos() * 1800.0, state.rng.range(150.0, 420.0), turn.sin() * 1800.0);
        // Passes well over the station, not through it.
        let to = STATION + Vec3::new(-turn.cos() * 9000.0, 900.0, -turn.sin() * 9000.0);
        let at = Transform::from_translation(from).looking_at(STATION + Vec3::Y * 520.0, Vec3::Y);
        let ship = spawn_ship(&mut commands, &models, &fx, Side::Hauler, at, at.forward() * 40.0, None, 0.3);
        commands.entity(ship).insert(Mind::Cruise(to));
    }
    if count(Side::Warden) == 0 && state.clock > 1.0 && system.order > 0.45 && state.clock < 3.0 {
        for i in 0..if system.order > 0.75 { 2 } else { 1 } {
            let at = Transform::from_translation(STATION + Vec3::new(260.0 + 60.0 * i as f32, 140.0, -520.0)).looking_to(Vec3::NEG_Z, Vec3::Y);
            let ship = spawn_ship(&mut commands, &models, &fx, Side::Warden, at, at.forward() * 60.0, None, 0.8);
            commands.entity(ship).insert(Mind::Cruise(STATION + Vec3::new(700.0, 200.0, -2600.0)));
        }
    }
    for wait in ["hunter", "smuggler", "muster", "visitor"] {
        let state = &mut *state;
        let left = match wait { "hunter" => &mut state.hunter_in, "smuggler" => &mut state.smuggler_in, "muster" => &mut state.muster_in, _ => &mut state.visitor_in };
        *left -= dt;
        if *left > 0.0 {
            continue;
        }
        *left = f32::MAX;
        let turn = state.rng.range(0.0, std::f32::consts::TAU);
        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
        let mut send = |side: Side, from: Vec3, to: Vec3, skill: f32| {
            let at = Transform::from_translation(from).looking_at(to, Vec3::Y);
            let ship = spawn_ship(&mut commands, &models, &fx, side, at, at.forward() * 20.0, None, skill);
            commands.entity(ship).insert(Mind::Cruise(to));
        };
        match wait {
            "hunter" => {
                state.writ = true;
                send(Side::Hunter, me.translation + out * 2300.0 + Vec3::Y * 200.0, me.translation, (0.5 + life.0.price as f32 / 8000.0 + settings.level.rules().skill).clamp(0.2, 1.0));
                note(&mut notes, format!("A headhunter has found you. The writ says {} credits.", life.0.price));
                cues.write(Cue::Alarm);
                cues.write(Cue::Say(Line::Hunter));
            }
            // Keeps well away from the station and its lamps.
            "smuggler" => send(Side::Smuggler, STATION + out * 2100.0 - Vec3::Y * 350.0, STATION + Vec3::new(-out.z, -0.15, out.x) * 6000.0, 0.5),
            "muster" => {
                send(Side::Muster, STATION + out * 1500.0 + Vec3::Y * 300.0, STATION - out * 7000.0 + Vec3::Y * 1500.0, 0.8);
            }
            _ => {
                let Some(kind) = haunt(&drift.0, life.0.system) else { continue };
                let from = me.translation + out * 1700.0 + Vec3::Y * state.rng.range(-250.0, 350.0);
                let (side, n) = [(Side::Reeds, 3), (Side::Coil, 1), (Side::Shard, 2)][kind];
                for i in 0..n {
                    let beside = Vec3::new(-out.z, 0.35, out.x) * i as f32 * 60.0;
                    send(side, from + beside, from + beside + Vec3::new(-out.z, 0.05, out.x) * 9000.0, 0.45 + 0.1 * i as f32);
                }
                note(&mut notes, if life.0.known[kind] == 0 { "Something is out there. It answers no hail.".to_string() } else { format!("{} on the scope.", VISITORS[kind].name) });
                cues.write(Cue::Arrive);
                if life.0.known[kind] == 0 {
                    cues.write(Cue::Say(Line::Contact));
                }
            }
        }
    }
    if state.raid_in <= 0.0 && !state.calm && count(Side::Raider) == 0 {
        let danger = system.danger();
        let rules = settings.level.rules();
        state.raids += 1;
        state.raid_in = state.rng.range(55.0, 120.0) * (1.0 + state.raids as f32 * 0.5) * rules.peace;
        // The Drift gets rougher as your name gets around.
        let fame = (life.0.score() as f32 / 700.0).min(1.0);
        let n = ((danger * state.rng.range(0.35, 1.0) + fame * 1.4) * rules.raiders).floor() as i32;
        let n = n.clamp(0, 5).max(state.least as i32);
        if state.least > 0 {
            state.raid_in = state.raid_in.min(state.rng.range(28.0, 45.0));
        }
        if n == 0 {
            return;
        }
        let side = Quat::from_rotation_y(state.rng.range(-0.8, 0.8)) * *me.forward();
        for i in 0..n {
            let from = me.translation + side * 1900.0 + Vec3::new(i as f32 * 70.0 - 140.0, state.rng.range(-160.0, 260.0), i as f32 * 50.0);
            let at = Transform::from_translation(from).looking_at(me.translation, Vec3::Y);
            let skill = (0.18 + 0.28 * (1.0 - system.order) + 0.4 * fame + rules.skill + state.rng.range(-0.1, 0.14)).clamp(0.05, 1.0);
            let ship = spawn_ship(&mut commands, &models, &fx, Side::Raider, at, at.forward() * 120.0, None, skill);
            commands.entity(ship).insert(Mind::Hunt);
        }
        if state.kin {
            note(&mut notes, "Raiders ahead. They know your name and leave you be.");
            return;
        }
        note(&mut notes, if n == 1 { "A raider is closing on you.".to_string() } else { format!("{n} raiders are closing on you.") });
        cues.write(Cue::Alarm);
        cues.write(Cue::Say(if n == 1 { Line::Raider } else { Line::Raiders }));
    }
}

/// What the visitors notice, what they do about it, and what they leave behind.
#[allow(clippy::too_many_arguments)]
fn visitors(
    time: Res<Time>,
    mut commands: Commands,
    mut state: ResMut<Traffic>,
    mut life: ResMut<Life>,
    mut target: ResMut<Target>,
    (ball, mut blasts): (Res<Ball>, ResMut<Assets<Blast>>),
    player: Query<(&Transform, &Motion, &Ship, &Stick), With<Player>>,
    mut guests: Query<(Entity, &Transform, &Side, &Ship, &mut Mind), Without<Player>>,
    shots: Query<&Transform, With<Shot>>,
    mut notes: MessageWriter<Note>,
    mut cues: MessageWriter<Cue>,
) {
    let Ok((me, motion, ship, stick)) = player.single() else { return };
    let dt = time.delta_secs();
    // Warms up faster than it cools down.
    let glow = stick.throttle * 0.5 + if stick.boost { 0.9 } else { 0.0 } + ship.heat;
    state.warmth += (glow - state.warmth) * (dt * if glow > state.warmth { 1.2 } else { 0.6 }).min(1.0);

    let mut among_reeds = false;
    let mut startled = None;
    for (e, at, side, body, mut mind) in &mut guests {
        let far = at.translation.distance(me.translation);
        match side {
            Side::Reeds => {
                among_reeds |= far < 170.0;
                if body.hull < body.hull_max || shots.iter().any(|s| s.translation.distance(at.translation) < 600.0) {
                    startled = Some(*side);
                }
            }
            Side::Coil => {
                if body.hull < body.hull_max {
                    startled = Some(*side);
                } else if far < 2600.0 && life.0.hold[ICE] > 0 && !state.gift {
                    // It smells water.
                    *mind = Mind::Cruise(me.translation);
                    if far < 130.0 && life.0.barter() {
                        state.gift = true;
                        *mind = Mind::Cruise(at.translation + *at.forward() * 9000.0);
                        note(&mut notes, "Threads slip into your hold. One crate of ice is gone, and a crate of memory glass stands in its place.");
                        cues.write(Cue::Scoop);
                    }
                }
            }
            Side::Shard if far < 3000.0 && state.warmth > WARM && !state.felt => {
                state.felt = true;
                note(&mut notes, "It has turned towards you.");
                cues.write(Cue::Alarm);
                let _ = e;
            }
            _ => {}
        }
    }
    // They do not fly away. They stop being there.
    if let Some(kind) = startled {
        for (e, at, side, ..) in &guests {
            if *side == kind {
                explode(&mut commands, &ball, &mut blasts, at.translation, Vec3::ZERO, 2.0);
                commands.entity(e).despawn();
                if target.0 == Some(e) {
                    target.0 = None;
                }
            }
        }
        note(&mut notes, "Gone. No trail, not even warmth.");
        return;
    }
    state.still = if among_reeds && motion.velocity.length() < 25.0 { state.still + dt } else { 0.0 };
    if state.still > 4.0 && !state.gift {
        state.gift = true;
        life.0.fuel = life.0.range();
        note(&mut notes, "A hum goes through the hull. The tank is full.");
        cues.write(Cue::Scoop);
    }
}

/// Keeping a visitor in sight teaches something, once per visit.
fn study(time: Res<Time>, target: Res<Target>, mut state: ResMut<Traffic>, mut life: ResMut<Life>, player: Query<&Transform, With<Player>>, ships: Query<(&Transform, &Side), Without<Player>>, mut notes: MessageWriter<Note>, mut cues: MessageWriter<Cue>) {
    let Ok(me) = player.single() else { return };
    let Some((at, kind)) = target.0.and_then(|t| ships.get(t).ok()).and_then(|(t, s)| Some((t, s.visitor()?))) else { return };
    if state.insight(life.0.known[kind]).is_none() || at.translation.distance(me.translation) > STUDY_RANGE {
        return;
    }
    state.watched += time.delta_secs();
    if state.watched >= STUDY {
        state.learned = true;
        if let Some(line) = life.0.study(kind) {
            note(&mut notes, line);
            cues.write(Cue::Coin);
        }
    }
}

/// Business with a smuggler, done in passing.
#[allow(clippy::too_many_arguments)]
fn deals(
    keys: Res<ButtonInput<KeyCode>>,
    drift: Res<Drift>,
    mut state: ResMut<Traffic>,
    mut life: ResMut<Life>,
    player: Query<&Transform, With<Player>>,
    ships: Query<(&Transform, &Side), Without<Player>>,
    mut notes: MessageWriter<Note>,
    mut cues: MessageWriter<Cue>,
) {
    let Ok(me) = player.single() else { return };
    let near = ships.iter().any(|(t, s)| *s == Side::Smuggler && t.translation.distance(me.translation) < 320.0);
    if !near || state.stock == 0 {
        return;
    }
    if !state.offered {
        state.offered = true;
        note(&mut notes, format!("A voice without a name: unstamped crates, {} credits each. G to take one.", life.0.whisper(&drift.0)));
    }
    if keys.just_pressed(KeyCode::KeyG) {
        match life.0.deal(&drift.0) {
            Ok(price) => {
                state.stock -= 1;
                note(&mut notes, if state.stock == 0 { format!("One crate for {price}. That was the last. We never met.") } else { format!("One crate for {price}. {} left.", state.stock) });
                cues.write(Cue::Coin);
            }
            Err(why) => {
                note(&mut notes, why.text());
                cues.write(Cue::Deny);
            }
        }
    }
}

// --- berthing and jumping -----------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn berthing(
    mut state: ResMut<Traffic>,
    mut life: ResMut<Life>,
    mut player: Query<(&mut Transform, &mut Motion, &Ship, &mut Stick), With<Player>>,
    mut hands: ResMut<Hands>,
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<Screen>>,
    mut notes: MessageWriter<Note>,
    mut cues: MessageWriter<Cue>,
    mut deeds: MessageWriter<Deed>,
) {
    let Ok((at, mut motion, ship, _)) = player.single_mut() else { return };
    let p = at.translation - STATION;
    let now = flight::berth(p, *at.forward(), motion.velocity);
    state.berth = BerthState(now);
    if keys.just_pressed(KeyCode::KeyB) {
        if life.0.fitted(Fitting::Pilot) == 0 {
            note(&mut notes, "You have no berthing pilot. Stations sell them.");
            cues.write(Cue::Deny);
        } else if hands.hired {
            (hands.auto, hands.hired) = (None, false);
            note(&mut notes, "You have the stick.");
        } else if p.length() > 3500.0 {
            note(&mut notes, "Too far out for the berthing pilot.");
        } else {
            hands.hired = true;
            note(&mut notes, "The berthing pilot has the stick.");
            cues.write(Cue::Say(Line::Pilot));
        }
    }
    if hands.hired {
        // A pilot with a licence to lose stops when a patrol says so.
        hands.auto = Some(if state.stopped() { Stick::default() } else { berth_pilot(&at, &motion) });
        hands.throttle = if state.stopped() { 0.0 } else { hands.throttle };
    }
    // A departing ship faces out, so only one that faces in is taken.
    if now == Berth::Clamped {
        if state.wanted {
            let paid = life.0.surrender();
            state.wanted = false;
            note(&mut notes, match life.0.price { 0 => format!("You gave yourself up. {paid} credits, and the slate is clean."), left => format!("You gave yourself up. They took {paid} credits, and {left} still stand against you.") });
        }
        (hands.auto, hands.hired) = (None, false);
        motion.velocity = Vec3::ZERO;
        life.0.hull = (ship.hull / ship.hull_max).clamp(0.05, 1.0);
        life.0.record.berths += 1;
        cues.write(Cue::Clamp);
        cues.write(Cue::Say(Line::Berthed));
        deeds.write(Deed::Berthed);
        next.set(Screen::Docked);
    }
}

/// Flies to the mouth of the lane, lines up, then creeps in.
pub fn berth_pilot(at: &Transform, motion: &Motion) -> Stick {
    let p = at.translation - STATION;
    let off = p.xy().length();
    let in_lane = p.z < -170.0 && p.z > LANE.z - 250.0 && off < 40.0 + (-p.z - 170.0).max(0.0) * 0.12;
    let goal = if in_lane {
        // Aim at a point sliding down the middle of the lane.
        Vec3::new(0.0, 0.0, (p.z + 170.0).min(-90.0))
    } else if p.z > -500.0 {
        // Behind or beside the station: go around, never through.
        let out = Vec3::new(p.x, p.y, 0.0).normalize_or(Vec3::Y) * 460.0;
        out + Vec3::Z * (p.z - 420.0).max(LANE.z - 60.0)
    } else {
        LANE
    };
    let (turn, angle) = flight::steer(at, motion.spin, STATION + goal);
    let speed = if in_lane { (0.10 + (-p.z - 250.0).max(0.0) * 0.0006).min(0.5) } else { 0.75 };
    Stick { turn, throttle: if angle > 0.7 { 0.12 } else { speed }, ..default() }
}

#[allow(clippy::too_many_arguments)]
fn leap(
    time: Res<Time>,
    mut course: ResMut<Course>,
    mut life: ResMut<Life>,
    drift: Res<Drift>,
    mut state: ResMut<Traffic>,
    mut target: ResMut<Target>,
    mut player: Query<(&mut Transform, &mut Motion), With<Player>>,
    mut camera: Single<(&mut Transform, &mut Projection), (With<MainCamera>, Without<Player>)>,
    (mut commands, models): (Commands, Res<Models>),
    mut arrivals: MessageWriter<Arrive>,
    mut cues: MessageWriter<Cue>,
    mut notes: MessageWriter<Note>,
    mut deeds: MessageWriter<Deed>,
) {
    let Ok((mut at, mut motion)) = player.single_mut() else { return };
    let dt = time.delta_secs();
    match course.leap {
        Leap::Idle => {}
        Leap::Charging(t) if t + dt < JUMP_CHARGE => course.leap = Leap::Charging(t + dt),
        Leap::Charging(_) => {
            let Some(to) = course.to else {
                course.leap = Leap::Idle;
                return;
            };
            match life.0.can_jump(&drift.0, to) {
                Ok(jump) => {
                    let order = drift.0.systems[life.0.system].order;
                    duty::evade(&mut state, &mut life.0, order, &mut notes, &mut cues);
                    course.leap = Leap::Tunnel(0.0, jump);
                    cues.write(Cue::Leap);
                }
                Err(why) => {
                    course.leap = Leap::Idle;
                    note(&mut notes, why.text());
                }
            }
        }
        Leap::Tunnel(t, jump) => {
            // The old system is swapped for the new one while the tunnel hides it.
            if t < JUMP_TUNNEL * 0.5 && t + dt >= JUMP_TUNNEL * 0.5 {
                life.0.jump(jump);
                *state = fresh_traffic(&life.0, &drift, state.calm);
                arrivals.write(Arrive(life.0.system));
                let from = STATION + ARRIVAL;
                *at = Transform::from_translation(from).looking_at(STATION + LANE, Vec3::Y);
                motion.velocity = at.forward() * SALTWING.speed;
                motion.spin = Vec3::ZERO;
                *camera.0 = *at * Transform::from_xyz(0.0, 4.0, 17.0);
                target.0 = None;
            }
            if t + dt < JUMP_TUNNEL {
                course.leap = Leap::Tunnel(t + dt, jump);
                return;
            }
            course.leap = Leap::Idle;
            let goal = course.goal;
            course.plot(&drift.0, life.0.system, goal, life.0.range());
            let s = &drift.0.systems[life.0.system];
            note(&mut notes, format!("{}. {}, {}.", s.name, s.trade.label(), s.order_label().to_lowercase()));
            cues.write(Cue::Say(Line::Arrive));
            if let Some((wreck, n)) = adrift::salvage(s, &mut state.rng) {
                let goods: Vec<_> = (0..n).map(|_| duty::loot(Side::Hauler, &mut state.rng)).collect();
                crates(&mut commands, &models, &mut state.rng, wreck, Vec3::ZERO, &goods);
                note(&mut notes, "A wreck on the way in. Not all of its cargo is gone.");
                cues.write(Cue::Say(Line::Wreck));
            }
            cues.write(Cue::Arrive);
            deeds.write(Deed::Jumped);
        }
    }
}

// --- camera and light show ------------------------------------------------------

fn chase_camera(
    time: Res<Time>,
    settings: Res<Settings>,
    hands: Res<Hands>,
    course: Res<Course>,
    player: Query<(&Transform, &Motion, &Stick), With<Player>>,
    mut camera: Single<(&mut Transform, &mut Projection), (With<MainCamera>, Without<Player>)>,
    mut hits: MessageReader<Cue>,
    mut shake: Local<f32>,
) {
    let Ok((ship, motion, stick)) = player.single() else { return };
    let dt = time.delta_secs();
    for cue in hits.read() {
        match cue {
            Cue::Hurt => *shake = (*shake + 0.35).min(1.0),
            Cue::Boom(at) => *shake = (*shake + 60.0 / at.distance(ship.translation).max(60.0)).min(1.2),
            _ => {}
        }
    }
    *shake *= if settings.shake { (-4.5 * dt).exp() } else { 0.0 };
    let (at, lens) = &mut *camera;
    let rush = motion.velocity.length() / SALTWING.boost;
    if hands.cockpit {
        // Just ahead of the foremost canopy hoop, looking down the nose.
        **at = *ship * Transform::from_xyz(-0.60, 0.98, -3.45);
    } else {
        // The ship slides within the frame as it turns, which shows where it is heading.
        let seat = Vec3::new(-motion.spin.y * 2.2, 3.7 + motion.spin.x * 1.4, 15.5 + rush * 5.0);
        let look = ship.rotation * Quat::from_euler(EulerRot::XYZ, -0.055, 0.0, 0.0);
        at.rotation = at.rotation.slerp(look, 1.0 - (-7.5 * dt).exp());
        at.translation = ship.translation + at.rotation * seat;
    }
    let t = time.elapsed_secs() * 31.0;
    at.rotate_local(Quat::from_euler(EulerRot::XYZ, (t * 1.3).sin() * *shake * 0.012, (t * 1.7).cos() * *shake * 0.012, (t * 0.9).sin() * *shake * 0.016));
    if let Projection::Perspective(p) = &mut **lens {
        let stretch = match course.leap {
            Leap::Charging(t) => -0.10 * (t / JUMP_CHARGE).powi(2),
            Leap::Tunnel(t, _) => 0.75 * (1.0 - t / JUMP_TUNNEL),
            _ => 0.0,
        };
        let want = FOV + rush * 0.16 + if stick.boost { 0.09 } else { 0.0 } + stretch;
        p.fov += (want - p.fov) * (1.0 - (-6.0 * dt).exp());
    }
}

/// The camera sits right behind the player's engines, so they go dark when the throttle does.
/// The model's glow is shared by every ship that uses it, so the player gets a copy.
#[allow(clippy::type_complexity)]
fn nozzles(
    time: Res<Time>,
    player: Query<(Entity, &Stick), With<Player>>,
    children: Query<&Children>,
    mut parts: Query<(&GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut own: Local<Option<(Entity, Handle<StandardMaterial>, LinearRgba)>>,
    mut level: Local<f32>,
) {
    let Ok((ship, stick)) = player.single() else { return };
    if own.as_ref().is_none_or(|(of, ..)| *of != ship) {
        let mut copy = None;
        for part in children.iter_descendants(ship) {
            let Ok((name, mut material)) = parts.get_mut(part) else { continue };
            if name.0 != "glow_engine" {
                continue;
            }
            if copy.is_none() {
                let Some(shared) = materials.get(&material.0).cloned() else { return };
                let glow = shared.emissive;
                copy = Some((ship, materials.add(shared), glow));
            }
            if let Some((_, mine, _)) = &copy {
                material.0 = mine.clone();
            }
        }
        *own = copy;
    }
    let Some((_, mine, glow)) = own.as_ref() else { return };
    *level += (stick.throttle.clamp(0.0, 1.0) - *level) * (1.0 - (-time.delta_secs() * 5.0).exp());
    if let Some(mut m) = materials.get_mut(mine) {
        m.emissive = *glow * (0.006 + 0.994 * level.powf(1.5));
    }
}

fn plumes(time: Res<Time>, ships: Query<(&Stick, &Children)>, mut flames: Query<&mut Transform, With<Plume>>) {
    let t = time.elapsed_secs();
    for (stick, children) in &ships {
        for (i, child) in children.iter().enumerate() {
            let Ok(mut at) = flames.get_mut(child) else { continue };
            let power = if stick.boost { 1.9 } else if stick.drift { 0.12 } else { 0.15 + stick.throttle * 0.95 };
            let flicker = 1.0 + 0.07 * (t * 47.0 + i as f32 * 2.1).sin() + 0.05 * (t * 83.0 + i as f32).sin();
            let want = at.scale.x * (0.8 + 9.0 * power) * flicker;
            at.scale.z += (want - at.scale.z) * (time.delta_secs() * 9.0).min(1.0);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn burst(commands: &mut Commands, fx: &Sparks, at: Vec3, drift: Vec3, paint: &Handle<StandardMaterial>, n: u32, speed: f32, life: f32) {
    let mut rng = Rng::new((at.x * 71.0 + at.y * 13.0 + at.z * 7.0).to_bits() as u64);
    for _ in 0..n {
        let d = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)).normalize_or(Vec3::Y);
        let velocity = d * speed * rng.range(0.3, 1.0);
        commands.spawn((
            InSystem,
            Spark { velocity: velocity + drift, age: 0.0, life: life * rng.range(0.5, 1.0), size: rng.range(0.7, 1.8) },
            Mesh3d(fx.chip.clone()),
            MeshMaterial3d(paint.clone()),
            bevy::light::NotShadowCaster,
            Transform::from_translation(at).looking_to(d, Vec3::Y),
        ));
    }
}

fn sparks(time: Res<Time>, mut commands: Commands, mut all: Query<(Entity, &mut Transform, &mut Spark)>) {
    let dt = time.delta_secs();
    for (e, mut at, mut s) in &mut all {
        s.age += dt;
        if s.age >= s.life {
            commands.entity(e).despawn();
            continue;
        }
        at.translation += s.velocity * dt;
        let left = 1.0 - s.age / s.life;
        at.scale = Vec3::new(left, left, (0.25 + s.velocity.length() * 0.012) * s.size) * left.sqrt();
    }
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{career::SYSTEMS, galaxy::{BASE_RANGE, HOME, Harbour}};

    #[test]
    fn a_course_counts_down_to_its_goal() {
        let galaxy = Galaxy::new(1984, SYSTEMS);
        let goal = (0..SYSTEMS).find(|to| galaxy.route(HOME, *to, BASE_RANGE).is_some_and(|r| r.len() == 5)).unwrap();
        let mut course = Course::default();
        course.plot(&galaxy, HOME, Some(goal), BASE_RANGE);
        let mut read = vec![];
        while let Some(next) = course.to {
            read.push(course.jumps());
            assert_eq!(course.goal, Some(goal));
            course.plot(&galaxy, next, course.goal, BASE_RANGE);
        }
        assert_eq!(read, ["4 jumps", "3 jumps", "2 jumps", "1 jump"]);
        assert_eq!((course.to, course.goal), (None, None));
    }

    #[test]
    fn a_better_drive_makes_a_course_shorter() {
        let galaxy = Galaxy::new(1984, SYSTEMS);
        let goal = (0..SYSTEMS).max_by_key(|to| galaxy.route(HOME, *to, BASE_RANGE).map_or(0, |r| r.len())).unwrap();
        let mut course = Course::default();
        course.plot(&galaxy, HOME, Some(goal), BASE_RANGE);
        let before = course.left;
        course.plot(&galaxy, HOME, course.goal, BASE_RANGE + 4.0);
        assert!(course.left < before && galaxy.distance(HOME, course.to.unwrap()) <= BASE_RANGE + 4.0);
        // Nowhere to go is no course.
        course.plot(&galaxy, HOME, Some(HOME), BASE_RANGE);
        assert_eq!((course.to, course.goal, course.left), (None, None, 0));
    }

    /// From every side of the station, the hired pilot has to end up clamped without hitting it.
    #[test]
    fn the_berthing_pilot_gets_home_from_anywhere() {
        for (i, start) in [Vec3::new(0.0, 0.0, -3000.0), Vec3::new(1500.0, 300.0, 900.0), Vec3::new(-900.0, -500.0, -200.0), Vec3::new(20.0, 900.0, 1400.0), Vec3::new(500.0, 260.0, -3300.0)].into_iter().enumerate() {
            let (mut at, mut motion) = (Transform::from_translation(start).looking_to(Vec3::X, Vec3::Y), Motion::default());
            let (mut clamped, mut closest) = (false, f32::MAX);
            for _ in 0..60 * 180 {
                let stick = berth_pilot(&at, &motion);
                flight::step(&mut at, &mut motion, &stick, &SALTWING, 1.0 / 60.0);
                // All seven stations at once, short of the cradle itself.
                if at.translation.z > -112.0 {
                    closest = Harbour::ALL.into_iter().map(|h| solid::nearest(h, at.translation).1).fold(closest, f32::min);
                }
                if flight::berth(at.translation, *at.forward(), motion.velocity) == Berth::Clamped {
                    clamped = true;
                    break;
                }
            }
            assert!(clamped, "start {i}: ended at {} doing {}", at.translation, motion.velocity.length());
            assert!(closest > 60.0, "start {i}: passed {closest} m from a station");
        }
    }
}
