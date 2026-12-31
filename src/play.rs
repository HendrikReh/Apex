//! Flying: the player's hands, everyone else's minds, shots, wrecks, salvage, berthing and jumping.

pub mod clock;
pub mod docking;
mod encounters;
mod helm;
pub mod input;
mod projectiles;
pub mod salvage;
mod trading;
mod weapons;

use clock::{Present, Rules, Simulation, Tick};
use weapons::{guns, tend_ships};
use input::{Contact, Input};
use projectiles::shots;
use salvage::{Scrap, crates};

use bevy::{gltf::GltfMaterialName, input::mouse::AccumulatedMouseMotion, prelude::*};

use crate::{
    adrift::{self, ARRIVAL},
    effects::{Ball, Blast, Flame, explode, lathe, ripple},
    career::{Career, Fitting, Jump, Refusal, settlement::Loss},
    duty::{self, Claims, Errand, Quarry, Ward},
    law::{Check, Dent, Law},
    flight::{self, Berth, Foe, Handling, LANE, Mind, Motion, Stick},
    folk::{Quarrel, Side, VISITORS, WORTH_IT, enemies, haunt},
    galaxy::{Galaxy, Rng},
    market::{CAPTIVES, GOODS, ICE, UNSTAMPED},
    menu::Ring,
    pad::Pad,
    scene::{Arrive, Drift, FOV, MainCamera, Models, Plated, Rock, STATION},
    settings::Settings,
    solid,
    sky::Local as InSystem,
    voice::Line,
    warn::Gauges,
    combat::{Loadout, Ship},
    ships::{Exhaust, SALTWING},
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
    pub patrol_rng: Rng,
    pub loot_rng: Rng,
    pub muster: bool,
    pub clock: f32,
    pub raid_in: f32,
    raids: u32,
    pub hauler_in: f32,
    pub law: Law,
    pub check: Check<Entity>,
    /// For test runs: the patrol always wants a look.
    pub nosy: bool,
    /// Crates on their way out of the airlock.
    pub jetsam: Vec<usize>,
    /// Fewest raiders the next raid may bring, because somebody's job depends on it.
    pub least: u32,
    /// Has been told how to rob a hauler.
    pub hinted: bool,
    pub berth: BerthState,
    pub calm: bool,
    /// Seconds until each of these turns up, or never.
    hunter_in: f32,
    smuggler_in: f32,
    muster_in: f32,
    visitor_in: f32,
    /// A headhunter is here, and it is about the player.
    writ: Option<(Entity, crate::career::Writ)>,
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
        Quarrel { wanted: self.law.wanted(), writ: self.writ.is_some(), warm: self.warmth > WARM, kin: self.law.kin() }
    }
    /// Told to hold still by a patrol.
    pub fn stopped(&self) -> bool {
        matches!(self.check, Check::Hailed { .. } | Check::Aboard { .. })
    }
    /// What to tell the pilot about the approach. Nothing on the way out, and nothing while somebody else flies or worse is going on.
    pub fn lane(&self, hired: bool, velocity: Vec3) -> Berth {
        if hired || self.law.wanted() || self.stopped() || velocity.z < 0.0 { Berth::Away } else { self.berth.0 }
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
        Self { rng: Rng::new(1), patrol_rng: Rng::new(2), loot_rng: Rng::new(3), muster: false, clock: 0.0, raid_in: 20.0, raids: 0, hauler_in: 3.0, law: Law::default(), check: Check::Unseen, nosy: false, jetsam: vec![], least: 0, hinted: false, berth: BerthState(Berth::Away), calm: false, hunter_in: f32::MAX, smuggler_in: f32::MAX, muster_in: f32::MAX, visitor_in: f32::MAX, writ: None, stock: 3, offered: false, warmth: 0.0, felt: false, watched: 0.0, learned: false, still: 0.0, gift: false }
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
        hull: s.hull_share(),
        shield: s.shield_share(),
        rest: s.rest(),
        heat: s.heat(),
        jammed: s.jammed(),
        cooling: s.cooling(),
        fuel: life.ship.fuel,
        tank: life.ship.range(),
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

/// Features share one clock. Cross-feature ordering belongs here, local chains in each plugin.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Step {
    Helm, Visitors, Move, Salvage, Traffic, Boarding, Deal, Demand, Dock, Jump, Arrival, Camera,
}

pub struct GameplayPlugin;

impl Plugin for GameplayPlugin {
    fn build(&self, app: &mut App) {
        clock::install(app);
        app.init_state::<Screen>()
            .init_resource::<Target>()
            .init_resource::<Hands>()
            .init_resource::<Course>()
            .init_resource::<Traffic>()
            .add_message::<Cue>()
            .add_message::<Note>()
            .add_message::<Deed>()
            .add_message::<input::Outcome>()
            .configure_sets(Tick, (
                (Step::Helm, Step::Visitors, Step::Move, Step::Salvage, Step::Traffic, Step::Boarding, Step::Deal, Step::Demand, Step::Dock)
                    .chain().run_if(outside_tunnel),
                Step::Jump, Step::Arrival, Step::Camera,
            ).chain().in_set(Rules))
            .add_plugins((helm::FlightPlugin, docking::DockingPlugin, encounters::EncounterPlugin, trading::TradingPlugin, crate::ui::ControlsPlugin));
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

pub struct Pilot<'a> {
    side: Side,
    loadout: Loadout<'a>,
    skill: f32,
}

impl Pilot<'_> {
    pub fn stock(side: Side, skill: f32) -> Self {
        Self { side, loadout: Loadout::Stock(side.design()), skill }
    }
}

pub fn spawn_ship(commands: &mut Commands, models: &Models, fx: &Sparks, pilot: Pilot, at: Transform, velocity: Vec3) -> Entity {
    let Pilot { side, loadout, skill } = pilot;
    let id = loadout.id();
    let design = id.design();
    let flame = match design.exhaust {
        Exhaust::Blue => &fx.blue, Exhaust::Ember => &fx.ember, Exhaust::Teal => &fx.teal, Exhaust::Amber => &fx.amber,
    };
    let ship = Ship::new(loadout, skill);
    let mut spawned = commands.spawn((side, ship, design.handling, Stick::default(), Motion { velocity, spin: Vec3::ZERO }, WorldAssetRoot(models.ship(id).clone()), Plated(design.plating), at));
    spawned.with_children(|p| {
        for &(at, r) in &design.nozzles {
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
    let pilot = Pilot { side: Side::Player, loadout: Loadout::Owned(&life.0.ship), skill: 1.0 };
    let ship = spawn_ship(&mut commands, &models, &fx, pilot, at, Vec3::NEG_Z * 70.0);
    commands.entity(ship).insert(Player);
    **camera = at * Transform::from_xyz(0.0, 4.0, 17.0);
    *hands = Hands { throttle: 0.45, cockpit: hands.cockpit, ..default() };
    *traffic = fresh_traffic(&life.0, &drift, traffic.calm);
    course.leap = Leap::Idle;
    // A new drive may have made the way shorter.
    if let Some(goal) = course.goal {
        course.plot(&drift.0, life.0.system, Some(goal), life.0.ship.range());
    }
    target.0 = None;
    cues.write(Cue::Launch);
    cues.write(Cue::Say(Line::Launch));
    deeds.write(Deed::Launched);
}

pub(crate) fn fresh_traffic(life: &Career, drift: &Drift, calm: bool) -> Traffic {
    let seed = drift.0.systems[life.system].seed ^ (life.day * 100.0) as u64 ^ life.record.jumps as u64;
    let mut rng = Rng::new(seed);
    let system = &drift.0.systems[life.system];
    let mut due = |chance: f32, from: f32, to: f32| if !calm && rng.unit() < chance { rng.range(from, to) } else { f32::MAX };
    let guest = haunt(&drift.0, life.system);
    // The higher the price, the likelier that somebody has done the sums.
    let bounty = life.writs.bounty();
    let hunter_in = due(if bounty >= WORTH_IT { (0.25 + bounty as f32 / 3000.0).min(0.85) } else { 0.0 }, 30.0, 100.0);
    let smuggler_in = due(if system.order < 0.75 { 0.45 } else { 0.12 }, 14.0, 60.0);
    let muster_in = due(if guest == Some(crate::folk::DiscoveryId::Shard) { 0.6 } else if system.order > 0.6 { 0.3 } else { 0.05 }, 2.0, 30.0);
    let visitor_in = due(if guest.is_some() { 0.75 } else { 0.0 }, 8.0, 35.0);
    Traffic { raid_in: rng.range(9.0, 24.0), hauler_in: rng.range(1.0, 5.0), rng, patrol_rng: Rng::new(seed ^ 0x7061_7472_6f6c), loot_rng: Rng::new(seed ^ 0x6c6f_6f74), muster: true, calm, hunter_in, smuggler_in, muster_in, visitor_in, law: Law::arrival(life, system.order), ..default() }
}

// Shield ripples are children of the ship. Only free-standing explosions need their own cleanup.
type FlightObjects = Or<(With<Ship>, With<Shot>, With<Pod>, With<Scrap>, With<Spark>, (With<crate::effects::Puff>, With<InSystem>))>;

fn clear_flight(mut course: ResMut<Course>, mut commands: Commands, gone: Query<Entity, FlightObjects>) {
    course.leap = Leap::Idle;
    for e in &gone {
        commands.entity(e).despawn();
    }
}

// --- camera and light show ------------------------------------------------------

fn chase_camera(
    time: Res<Time<Simulation>>,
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
    use super::docking::berth_pilot;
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
