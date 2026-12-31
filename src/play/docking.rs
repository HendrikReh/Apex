//! The docking lane, automatic approach and jumps.

use super::*;

pub(super) struct DockingPlugin;

impl Plugin for DockingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Tick, (
            berthing.in_set(Step::Dock),
            leap.run_if(|next: Res<NextState<Screen>>| matches!(*next, NextState::Unchanged)).in_set(Step::Jump),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn berthing(
    mut state: ResMut<Traffic>,
    mut life: ResMut<Life>,
    mut player: Query<(&mut Transform, &mut Motion, &Ship, &mut Stick), With<Player>>,
    mut hands: ResMut<Hands>,
    input: Res<Input>,
    mut next: ResMut<NextState<Screen>>,
    mut notes: MessageWriter<Note>,
    mut cues: MessageWriter<Cue>,
    mut deeds: MessageWriter<Deed>,
) {
    let Ok((at, mut motion, ship, _)) = player.single_mut() else { return };
    let p = at.translation - STATION;
    let now = flight::berth(p, *at.forward(), motion.velocity);
    state.berth = BerthState(now);
    if input.taps.pilot {
        if life.0.ship.fitted(Fitting::Pilot) == 0 {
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
        if let Some(paid) = state.law.berth(&mut life.0, ship.hull_share()) {
            note(&mut notes, match life.0.writs.due() { 0 => format!("You gave yourself up. {paid} credits, and the wardens are paid."), left => format!("You gave yourself up. They took {paid} credits, and {left} still stand against you.") });
        }
        (hands.auto, hands.hired) = (None, false);
        motion.velocity = Vec3::ZERO;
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
    time: Res<Time<Simulation>>,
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
            course.plot(&drift.0, life.0.system, goal, life.0.ship.range());
            let s = &drift.0.systems[life.0.system];
            note(&mut notes, format!("{}. {}, {}.", s.name, s.trade.label(), s.order_label().to_lowercase()));
            cues.write(Cue::Say(Line::Arrive));
            if let Some((wreck, n)) = adrift::salvage(s, &mut state.loot_rng) {
                let goods: Vec<_> = (0..n).map(|_| duty::loot(Side::Hauler, &mut state.loot_rng)).collect();
                crates(&mut commands, &models, &mut state.loot_rng, wreck, Vec3::ZERO, &goods);
                note(&mut notes, "A wreck on the way in. Not all of its cargo is gone.");
                cues.write(Cue::Say(Line::Wreck));
            }
            cues.write(Cue::Arrive);
            deeds.write(Deed::Jumped);
        }
    }
}
