//! Flying: the player's hands, everyone else's minds, shots, wrecks, salvage, berthing and jumping.

use bevy::{input::mouse::AccumulatedMouseMotion, prelude::*};

use crate::{
    effects::{Ball, Blast, Flame, explode, lathe, ripple},
    career::{Career, Fitting, Refusal},
    flight::{self, BURR, Berth, DRAYMAN, Foe, Handling, LANE, LANTERN, Mind, Motion, SALTWING, Stick},
    galaxy::Rng,
    market::GOODS,
    scene::{Arrive, Drift, FOV, MainCamera, Models, Plated, Rock, STATION},
    settings::Settings,
    sky::Local as InSystem,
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

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Player,
    Raider,
    Warden,
    Hauler,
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
    rest: f32,
    skill: f32,
    struck_by: Option<Side>,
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
    Tunnel(f32),
}

#[derive(Resource, Default)]
pub struct Course {
    pub to: Option<usize>,
    pub leap: Leap,
}

/// What is going on around the player in this system.
#[derive(Resource)]
pub struct Traffic {
    rng: Rng,
    clock: f32,
    raid_in: f32,
    raids: u32,
    hauler_in: f32,
    /// Shot at the wrong people. Wardens will not forget until you leave.
    pub wanted: bool,
    scanned: bool,
    pub berth: BerthState,
    pub calm: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BerthState(pub Berth);

impl Default for Traffic {
    fn default() -> Self {
        Self { rng: Rng::new(1), clock: 0.0, raid_in: 20.0, raids: 0, hauler_in: 3.0, wanted: false, scanned: false, berth: BerthState(Berth::Away), calm: false }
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
}

/// A line of text for the player.
#[derive(Message, Clone)]
pub struct Note(pub String);

fn note(out: &mut MessageWriter<Note>, text: impl Into<String>) {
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
pub struct Sparks {
    bolt: Handle<Mesh>,
    ours: Handle<StandardMaterial>,
    theirs: Handle<StandardMaterial>,
    lawful: Handle<StandardMaterial>,
    chip: Handle<Mesh>,
    hot: Handle<StandardMaterial>,
    plume: Handle<Mesh>,
    blue: Handle<Flame>,
    ember: Handle<Flame>,
    teal: Handle<Flame>,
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
            .add_systems(Startup, load_sparks)
            .add_systems(OnEnter(Screen::Flight), launch)
            .add_systems(OnExit(Screen::Flight), clear_flight)
            .add_systems(
                Update,
                (
                    (player_input, pilots, fly, bump, guns, shots, tend_ships, reap).chain(),
                    (pods, traffic, scan, berthing, leap, chase_camera).chain(),
                )
                    .chain()
                    .run_if(in_state(Screen::Flight)),
            )
            .add_systems(Update, (plumes, sparks));
    }
}

fn load_sparks(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut flames: ResMut<Assets<Flame>>) {
    let mut glow = |r: f32, g: f32, b: f32| materials.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(r, g, b), ..default() });
    let (ours, theirs, lawful) = (glow(60.0, 26.0, 5.0), glow(70.0, 5.0, 3.0), glow(4.0, 60.0, 42.0));
    let hot = glow(48.0, 17.0, 4.0);
    let mut flame = |r: f32, g: f32, b: f32| flames.add(Flame { colour: Vec4::new(r, g, b, 1.0) });
    commands.insert_resource(Sparks {
        bolt: meshes.add(Capsule3d::new(0.10, 9.0).mesh().build().rotated_by(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))),
        chip: meshes.add(Cuboid::new(0.07, 0.07, 1.0)),
        plume: meshes.add(lathe(28, 16, |t| ((1.0 - t * t).sqrt() * (1.0 - 0.45 * t), t))),
        blue: flame(1.6, 4.4, 9.0),
        ember: flame(9.0, 2.2, 0.6),
        teal: flame(0.8, 7.0, 5.0),
        ours,
        theirs,
        lawful,
        hot,
    });
}

// --- ships ------------------------------------------------------------------

const SALTWING_GUNS: [Vec3; 2] = [Vec3::new(0.55, -0.62, -5.4), Vec3::new(-0.75, -0.62, -5.4)];
const BURR_GUNS: [Vec3; 1] = [Vec3::new(0.0, 0.0, -3.0)];
const LANTERN_GUNS: [Vec3; 2] = [Vec3::new(1.45, -0.5, -6.6), Vec3::new(-1.45, -0.5, -6.6)];

pub fn spawn_ship(commands: &mut Commands, models: &Models, fx: &Sparks, side: Side, at: Transform, velocity: Vec3, life: Option<&Career>, skill: f32) -> Entity {
    // Engine nozzles: position and radius.
    let (model, handling, nozzles, flame): (_, Handling, Vec<(Vec3, f32)>, _) = match side {
        Side::Player => (&models.saltwing, SALTWING, vec![(Vec3::new(-0.62, 0.0, 6.0), 0.62), (Vec3::new(0.78, -0.05, 5.7), 0.43), (Vec3::new(4.25, 0.15, 4.9), 0.35)], &fx.blue),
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
    };
    let fitted = |f| life.map_or(0, |l| l.fitted(f)) as f32;
    let (hull_max, shield_max, radius, damage, reload, muzzles): (f32, f32, f32, f32, f32, &'static [Vec3]) = match side {
        Side::Player => (100.0, 80.0 * (1.0 + 0.5 * fitted(Fitting::Shield)), 5.5, 9.0 * (1.0 + 0.33 * fitted(Fitting::Lance)), 0.11, &SALTWING_GUNS),
        Side::Raider => (52.0, 26.0 + 30.0 * skill, 4.4, 5.0 + 3.0 * skill, 0.26, &BURR_GUNS),
        Side::Warden => (130.0, 120.0, 5.5, 10.0, 0.18, &LANTERN_GUNS),
        Side::Hauler => (260.0, 60.0, 13.0, 0.0, 1.0, &[]),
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
    let mut spawned = commands.spawn((side, ship, handling, Stick::default(), Motion { velocity, spin: Vec3::ZERO }, WorldAssetRoot(model.clone()), Plated(if side == Side::Hauler { 2.4 } else { 1.0 }), at));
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
    target.0 = None;
    cues.write(Cue::Launch);
    deeds.write(Deed::Launched);
}

fn fresh_traffic(life: &Career, drift: &Drift, calm: bool) -> Traffic {
    let mut rng = Rng::new(drift.0.systems[life.system].seed ^ (life.day * 100.0) as u64 ^ life.record.jumps as u64);
    Traffic { raid_in: rng.range(9.0, 24.0), hauler_in: rng.range(1.0, 5.0), rng, calm, ..default() }
}

fn clear_flight(mut commands: Commands, gone: Query<Entity, Or<(With<Ship>, With<Shot>, With<Pod>)>>) {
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
    mut player: Query<(&Transform, &mut Stick), With<Player>>,
    others: Query<(Entity, &Transform, &Side), Without<Player>>,
    mut notes: MessageWriter<Note>,
    mut cues: MessageWriter<Cue>,
) {
    let Ok((at, mut stick)) = player.single_mut() else { return };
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
    hands.throttle = (hands.throttle + axis(&[KeyS], &[KeyW]) * dt * 0.8).clamp(0.0, 1.0);
    if keys.just_pressed(KeyX) {
        hands.throttle = 0.0;
    }
    if keys.just_pressed(KeyV) {
        hands.cockpit = !hands.cockpit;
    }
    let pull = |v: f32| v.signum() * (v.abs() - 0.04).max(0.0) / 0.96;
    *stick = Stick {
        turn: Vec3::new(axis(&[ArrowDown], &[ArrowUp]) * settings.up() - pull(hands.stick.y), axis(&[ArrowRight], &[ArrowLeft]) - pull(hands.stick.x), axis(&[KeyD], &[KeyA])),
        throttle: hands.throttle,
        strafe: Vec2::new(axis(&[KeyQ], &[KeyE]), axis(&[KeyF], &[KeyR])),
        boost: keys.any_pressed([ShiftLeft, ShiftRight]),
        drift: keys.pressed(Space),
        fire: buttons.pressed(MouseButton::Left) || keys.any_pressed([ControlLeft, Enter]),
    };

    if keys.just_pressed(KeyT) || buttons.just_pressed(MouseButton::Right) {
        // Whatever is closest to the crosshair, enemies first.
        target.0 = others
            .iter()
            .map(|(e, t, side)| {
                let gap = t.translation - at.translation;
                (e, at.forward().angle_between(gap) - if *side == Side::Raider { 0.6 } else { 0.0 })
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
                note(&mut notes, "No course set. Open the chart with M.");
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
                }
            },
            _ => {}
        }
    }
}

fn enemies(a: Side, b: Side, wanted: bool) -> bool {
    use Side::*;
    match (a, b) {
        (Raider, Player | Warden | Hauler) | (Player | Warden | Hauler, Raider) => true,
        (Warden, Player) | (Player, Warden) => wanted,
        _ => false,
    }
}

fn pilots(time: Res<Time>, traffic: Res<Traffic>, mut ships: Query<(Entity, &Transform, &Motion, &Side, &Ship, Option<&mut Mind>, &mut Stick)>) {
    let dt = time.delta_secs();
    let seen: Vec<_> = ships.iter().map(|(e, t, m, s, ..)| (e, t.translation, m.velocity, *s)).collect();
    for (me, at, motion, side, ship, mind, mut stick) in &mut ships {
        let Some(mut mind) = mind else { continue };
        let foe = seen
            .iter()
            .filter(|(e, _, _, s)| *e != me && enemies(*side, *s, traffic.wanted) && !(*side == Side::Raider && *s == Side::Warden && ship.struck_by != Some(Side::Warden)))
            .map(|f| (f, f.1.distance(at.translation)))
            .filter(|(_, d)| *d < 5000.0 && *side != Side::Hauler)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(f, _)| Foe { at: f.1, velocity: f.2 });
        // Only raiders lose their nerve.
        let nerve = if *side == Side::Raider { ship.hull / ship.hull_max } else { 1.0 };
        let (next, mut wish) = flight::think(*mind, at, motion, foe, nerve, ship.skill, SHOT_SPEED, dt);
        *mind = next;
        // Steer clear of the station.
        let gap = at.translation - STATION;
        let ahead = gap + motion.velocity * 2.5;
        if *side != Side::Hauler && ahead.length() < 330.0 {
            wish.turn = flight::steer(at, motion.spin, at.translation + gap.normalize_or(Vec3::Y) * 1000.0).0;
            wish.fire = false;
        }
        *stick = wish;
    }
}

fn fly(time: Res<Time>, course: Res<Course>, mut ships: Query<(&mut Transform, &mut Motion, &Stick, &Handling, Has<Player>)>) {
    if matches!(course.leap, Leap::Tunnel(_)) {
        return;
    }
    for (mut at, mut motion, stick, hull, _) in &mut ships {
        flight::step(&mut at, &mut motion, stick, hull, time.delta_secs().min(0.05));
    }
}

/// Rocks and the station are hard. The station is approximated by its axle and largest ring.
fn bump(mut ships: Query<(&mut Transform, &mut Motion, &mut Ship, Has<Player>)>, rocks: Query<(&Transform, &Rock), Without<Ship>>, mut cues: MessageWriter<Cue>) {
    for (mut at, mut motion, mut ship, mine) in &mut ships {
        let mut push = None;
        for (rock, r) in &rocks {
            let gap = at.translation - rock.translation;
            let near = r.radius * 0.92 + ship.radius * 0.6;
            if gap.length_squared() < near * near {
                push = Some((gap.normalize_or(Vec3::Y), near - gap.length()));
            }
        }
        let p = at.translation - STATION;
        let axis = Vec3::new(p.x, p.y, 0.0);
        if (-112.0..195.0).contains(&p.z) && axis.length() < 24.0 + ship.radius * 0.6 {
            push = Some((axis.normalize_or(Vec3::Y), 24.0 + ship.radius * 0.6 - axis.length()));
        }
        for (z, major, minor) in [(-12.0, 104.0, 11.5), (108.0, 62.0, 10.0)] {
            let hoop = axis.normalize_or(Vec3::X) * major + Vec3::Z * z;
            let gap = p - hoop;
            if gap.length() < minor + ship.radius * 0.6 {
                push = Some((gap.normalize_or(Vec3::Y), minor + ship.radius * 0.6 - gap.length()));
            }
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
            Side::Raider => &fx.theirs,
            Side::Warden => &fx.lawful,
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
    (ball, mut blasts): (Res<Ball>, ResMut<Assets<Blast>>),
    rocks: Query<(&Transform, &Rock), (Without<Shot>, Without<Ship>)>,
    settings: Res<Settings>,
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
            if *side == shot.side || (*side == Side::Hauler && shot.side == Side::Warden) || (*side == Side::Player && shot.side == Side::Warden && !traffic.wanted) {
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
                if shot.side == Side::Player && matches!(side, Side::Hauler | Side::Warden) && !traffic.wanted {
                    traffic.wanted = true;
                    note(&mut notes, "You fired on a lawful ship. The wardens want a word.");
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
        if ship.jammed && ship.heat < 0.33 {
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
    dead: Query<(Entity, &Transform, &Motion, &Side, &Ship)>,
    mut next: ResMut<NextState<Screen>>,
    mut cues: MessageWriter<Cue>,
    mut notes: MessageWriter<Note>,
    mut deeds: MessageWriter<Deed>,
) {
    for (e, at, motion, side, ship) in &dead {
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
        match side {
            Side::Player => next.set(Screen::Over),
            Side::Raider if mine => {
                let bounty = 90 + (ship.skill * 260.0) as i64;
                life.0.credits += bounty;
                life.0.record.raiders += 1;
                note(&mut notes, format!("Raider down. {bounty} credits from the wardens."));
                deeds.write(Deed::Killed);
            }
            _ => {}
        }
        let crates = match side {
            Side::Raider => 1 + traffic.rng.below(3),
            Side::Hauler => 4 + traffic.rng.below(4),
            _ => 0,
        };
        for _ in 0..crates {
            let good = traffic.rng.below(GOODS.len() - 1);
            let kick = Vec3::new(traffic.rng.range(-1.0, 1.0), traffic.rng.range(-1.0, 1.0), traffic.rng.range(-1.0, 1.0)) * 9.0;
            commands.spawn((
                InSystem,
                Pod(good),
                Motion { velocity: motion.velocity * 0.08 + kick, spin: kick * 0.08 },
                WorldAssetRoot(models.creel.clone()),
                Transform::from_translation(at.translation + kick * 0.6).with_scale(Vec3::splat(1.4)),
            ));
        }
    }
}

// --- salvage, traffic, wardens ------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn pods(
    time: Res<Time>,
    mut commands: Commands,
    mut life: ResMut<Life>,
    mut pods: Query<(Entity, &mut Transform, &mut Motion, &Pod), Without<Player>>,
    player: Query<(&Transform, &Motion), With<Player>>,
    mut cues: MessageWriter<Cue>,
    mut notes: MessageWriter<Note>,
    mut deeds: MessageWriter<Deed>,
) {
    let dt = time.delta_secs();
    for (e, mut at, mut motion, pod) in &mut pods {
        motion.velocity *= (-0.4 * dt).exp();
        at.translation += motion.velocity * dt;
        at.rotate(Quat::from_scaled_axis(motion.spin * dt));
        let Ok((ship, ship_motion)) = player.single() else { continue };
        let gap = ship.translation - at.translation;
        if gap.length() < 90.0 && life.0.loaded() < life.0.space() {
            // The scoop draws crates in, so nobody has to hit a two-metre drum by eye.
            motion.velocity = motion.velocity.lerp(gap.normalize_or_zero() * 45.0 + ship_motion.velocity, (dt * 3.0).min(1.0));
        }
        if gap.length() < 9.0 {
            match life.0.scoop(pod.0) {
                Ok(()) => {
                    note(&mut notes, format!("Scooped a crate of {}.", GOODS[pod.0].name.to_lowercase()));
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
    if state.raid_in <= 0.0 && !state.calm && count(Side::Raider) == 0 {
        let danger = system.danger();
        let rules = settings.level.rules();
        state.raids += 1;
        state.raid_in = state.rng.range(55.0, 120.0) * (1.0 + state.raids as f32 * 0.5) * rules.peace;
        // The Drift gets rougher as your name gets around.
        let fame = (life.0.score() as f32 / 700.0).min(1.0);
        let n = ((danger * state.rng.range(0.35, 1.0) + fame * 1.4) * rules.raiders).floor() as i32;
        let n = n.clamp(0, 5);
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
        note(&mut notes, if n == 1 { "A raider is closing on you.".to_string() } else { format!("{n} raiders are closing on you.") });
        cues.write(Cue::Alarm);
    }
}

fn scan(
    mut state: ResMut<Traffic>,
    mut life: ResMut<Life>,
    player: Query<&Transform, With<Player>>,
    ships: Query<(&Transform, &Side)>,
    mut notes: MessageWriter<Note>,
    mut cues: MessageWriter<Cue>,
) {
    let Ok(me) = player.single() else { return };
    if state.scanned || !life.0.smuggling() {
        return;
    }
    if ships.iter().any(|(t, s)| *s == Side::Warden && t.translation.distance(me.translation) < 420.0) {
        state.scanned = true;
        if state.rng.unit() < 0.5 {
            let fine = life.0.confiscate();
            note(&mut notes, format!("Wardens found unstamped crates. They took them and fined you {fine} credits."));
            cues.write(Cue::Deny);
        } else {
            note(&mut notes, "A warden looked you over and lost interest.");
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
        }
    }
    if hands.hired {
        hands.auto = Some(berth_pilot(&at, &motion));
    }
    // A departing ship faces out, so only one that faces in is taken.
    if now == Berth::Clamped {
        if state.wanted {
            return;
        }
        (hands.auto, hands.hired) = (None, false);
        motion.velocity = Vec3::ZERO;
        life.0.hull = (ship.hull / ship.hull_max).clamp(0.05, 1.0);
        life.0.record.berths += 1;
        cues.write(Cue::Clamp);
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
            match life.0.jump(&drift.0, to) {
                Ok(()) => {
                    course.leap = Leap::Tunnel(0.0);
                    cues.write(Cue::Leap);
                }
                Err(why) => {
                    course.leap = Leap::Idle;
                    note(&mut notes, why.text());
                }
            }
        }
        Leap::Tunnel(t) if t + dt < JUMP_TUNNEL => {
            // The old system is swapped for the new one while the tunnel hides it.
            if t < JUMP_TUNNEL * 0.5 && t + dt >= JUMP_TUNNEL * 0.5 {
                arrivals.write(Arrive(life.0.system));
                let from = STATION + Vec3::new(500.0, 260.0, -4200.0);
                *at = Transform::from_translation(from).looking_at(STATION + LANE, Vec3::Y);
                motion.velocity = at.forward() * SALTWING.speed;
                motion.spin = Vec3::ZERO;
                *camera.0 = *at * Transform::from_xyz(0.0, 4.0, 17.0);
                target.0 = None;
            }
            course.leap = Leap::Tunnel(t + dt);
        }
        Leap::Tunnel(_) => {
            course.leap = Leap::Idle;
            course.to = None;
            *state = fresh_traffic(&life.0, &drift, state.calm);
            let s = &drift.0.systems[life.0.system];
            note(&mut notes, format!("{}. {}, {}.", s.name, s.trade.label(), s.order_label().to_lowercase()));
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
        **at = *ship * Transform::from_xyz(-0.93, 1.05, -2.75);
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
            Leap::Tunnel(t) => 0.75 * (1.0 - t / JUMP_TUNNEL),
            _ => 0.0,
        };
        let want = FOV + rush * 0.16 + if stick.boost { 0.09 } else { 0.0 } + stretch;
        p.fov += (want - p.fov) * (1.0 - (-6.0 * dt).exp());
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
mod tests {
    use super::*;

    /// From every side of the station, the hired pilot has to end up clamped without hitting it.
    #[test]
    fn the_berthing_pilot_gets_home_from_anywhere() {
        for (i, start) in [Vec3::new(0.0, 0.0, -3000.0), Vec3::new(1500.0, 300.0, 900.0), Vec3::new(-900.0, -500.0, -200.0), Vec3::new(20.0, 900.0, 1400.0), Vec3::new(500.0, 260.0, -3300.0)].into_iter().enumerate() {
            let (mut at, mut motion) = (Transform::from_translation(start).looking_to(Vec3::X, Vec3::Y), Motion::default());
            let (mut clamped, mut closest) = (false, f32::MAX);
            for _ in 0..60 * 180 {
                let stick = berth_pilot(&at, &motion);
                flight::step(&mut at, &mut motion, &stick, &SALTWING, 1.0 / 60.0);
                if at.translation.z > -112.0 && at.translation.z < 195.0 {
                    closest = closest.min(at.translation.xy().length());
                }
                if flight::berth(at.translation, *at.forward(), motion.velocity) == Berth::Clamped {
                    clamped = true;
                    break;
                }
            }
            assert!(clamped, "start {i}: ended at {} doing {}", at.translation, motion.velocity.length());
            assert!(closest > 130.0, "start {i}: passed {closest} m from the axle");
        }
    }

    #[test]
    fn nobody_shoots_their_own_side() {
        for s in [Side::Player, Side::Raider, Side::Warden, Side::Hauler] {
            assert!(!enemies(s, s, true));
        }
        assert!(enemies(Side::Warden, Side::Player, true) && !enemies(Side::Warden, Side::Player, false));
    }
}
