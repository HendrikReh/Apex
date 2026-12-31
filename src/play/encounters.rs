//! Local traffic, encounters and observations.

use super::*;

pub(super) struct EncounterPlugin;

impl Plugin for EncounterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Claims>()
            .add_systems(Tick, (
                visitors.in_set(Step::Visitors),
                (traffic, duty::convoy, duty::settle).chain().in_set(Step::Traffic),
                (input::resolve, duty::patrol, salvage::jettison).chain().in_set(Step::Boarding),
                (duty::rob, input::feedback, study).chain().in_set(Step::Demand),
                (duty::muster_up, duty::toughen).chain().run_if(outside_tunnel).in_set(Step::Arrival),
            ));
    }
}

#[allow(clippy::too_many_arguments)]
fn traffic(
    time: Res<Time<Simulation>>,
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
        let ship = spawn_ship(&mut commands, &models, &fx, Pilot::stock(Side::Hauler, 0.3), at, at.forward() * 40.0);
        commands.entity(ship).insert(Mind::Cruise(to));
    }
    if count(Side::Warden) == 0 && state.clock > 1.0 && system.order > 0.45 && state.clock < 3.0 {
        for i in 0..if system.order > 0.75 { 2 } else { 1 } {
            let at = Transform::from_translation(STATION + Vec3::new(260.0 + 60.0 * i as f32, 140.0, -520.0)).looking_to(Vec3::NEG_Z, Vec3::Y);
            let ship = spawn_ship(&mut commands, &models, &fx, Pilot::stock(Side::Warden, 0.8), at, at.forward() * 60.0);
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
            let ship = spawn_ship(&mut commands, &models, &fx, Pilot::stock(side, skill), at, at.forward() * 20.0);
            commands.entity(ship).insert(Mind::Cruise(to));
            ship
        };
        match wait {
            "hunter" => {
                let bounty = life.0.writs.bounty();
                let hunter = send(Side::Hunter, me.translation + out * 2300.0 + Vec3::Y * 200.0, me.translation, (0.5 + bounty as f32 / 8000.0 + settings.level.rules().skill).clamp(0.2, 1.0));
                state.writ = Some((hunter, life.0.writs.issue()));
                note(&mut notes, format!("A headhunter has found you. The writ says {bounty} credits."));
                cues.write(Cue::Alarm);
                cues.write(Cue::Say(Line::Hunter));
            }
            // Keeps well away from the station and its lamps.
            "smuggler" => { send(Side::Smuggler, STATION + out * 2100.0 - Vec3::Y * 350.0, STATION + Vec3::new(-out.z, -0.15, out.x) * 6000.0, 0.5); }
            "muster" => {
                send(Side::Muster, STATION + out * 1500.0 + Vec3::Y * 300.0, STATION - out * 7000.0 + Vec3::Y * 1500.0, 0.8);
            }
            _ => {
                let Some(kind) = haunt(&drift.0, life.0.system) else { continue };
                let from = me.translation + out * 1700.0 + Vec3::Y * state.rng.range(-250.0, 350.0);
                let (side, n) = [(Side::Reeds, 3), (Side::Coil, 1), (Side::Shard, 2)][kind.slot()];
                for i in 0..n {
                    let beside = Vec3::new(-out.z, 0.35, out.x) * i as f32 * 60.0;
                    send(side, from + beside, from + beside + Vec3::new(-out.z, 0.05, out.x) * 9000.0, 0.45 + 0.1 * i as f32);
                }
                note(&mut notes, if life.0.known[kind.slot()] == 0 { "Something is out there. It answers no hail.".to_string() } else { format!("{} on the scope.", VISITORS[kind.slot()].name) });
                cues.write(Cue::Arrive);
                if life.0.known[kind.slot()] == 0 {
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
            let ship = spawn_ship(&mut commands, &models, &fx, Pilot::stock(Side::Raider, skill), at, at.forward() * 120.0);
            commands.entity(ship).insert(Mind::Hunt);
        }
        if state.law.kin() {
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
    time: Res<Time<Simulation>>,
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
    let glow = stick.throttle * 0.5 + if stick.boost { 0.9 } else { 0.0 } + ship.heat();
    state.warmth += (glow - state.warmth) * (dt * if glow > state.warmth { 1.2 } else { 0.6 }).min(1.0);

    let mut among_reeds = false;
    let mut startled = None;
    for (e, at, side, body, mut mind) in &mut guests {
        let far = at.translation.distance(me.translation);
        match side {
            Side::Reeds => {
                among_reeds |= far < 170.0;
                if body.hull_share() < 1.0 || shots.iter().any(|s| s.translation.distance(at.translation) < 600.0) {
                    startled = Some(*side);
                }
            }
            Side::Coil => {
                if body.hull_share() < 1.0 {
                    startled = Some(*side);
                } else if far < 2600.0 && life.0.ship.hold[ICE] > 0 && !state.gift {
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
        life.0.ship.fuel = life.0.ship.range();
        note(&mut notes, "A hum goes through the hull. The tank is full.");
        cues.write(Cue::Scoop);
    }
}

/// Keeping a visitor in sight teaches something, once per visit.
fn study(time: Res<Time<Simulation>>, target: Res<Target>, mut state: ResMut<Traffic>, mut life: ResMut<Life>, player: Query<&Transform, With<Player>>, ships: Query<(&Transform, &Side), Without<Player>>, mut notes: MessageWriter<Note>, mut cues: MessageWriter<Cue>) {
    let Ok(me) = player.single() else { return };
    let Some((at, kind)) = target.0.and_then(|t| ships.get(t).ok()).and_then(|(t, s)| Some((t, s.visitor()?))) else { return };
    if state.insight(life.0.known[kind.slot()]).is_none() || at.translation.distance(me.translation) > STUDY_RANGE {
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
