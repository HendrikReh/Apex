//! Player and NPC controls, movement and collisions.

use super::*;

pub(super) struct FlightPlugin;

impl Plugin for FlightPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_sparks)
            .add_systems(OnEnter(Screen::Flight), launch)
            .add_systems(OnExit(Screen::Flight), clear_flight)
            .add_systems(Tick, (
                player_input.in_set(Step::Helm),
                (pilots, fly, bump, guns, shots, tend_ships, salvage::reap).chain().in_set(Step::Move),
                (salvage::pods, salvage::scraps).in_set(Step::Salvage),
                chase_camera.in_set(Step::Camera),
            ))
            .add_systems(Update, (plumes, nozzles, sparks).in_set(Present));
    }
}

#[allow(clippy::too_many_arguments)]
fn player_input(
    input: Res<Input>,
    settings: Res<Settings>,
    time: Res<Time<Simulation>>,
    mut hands: ResMut<Hands>,
    mut target: ResMut<Target>,
    mut course: ResMut<Course>,
    life: Res<Life>,
    drift: Res<Drift>,
    mut player: Query<(&Transform, &Motion, &mut Stick), With<Player>>,
    others: Query<(Entity, &Transform, &Motion, &Side), Without<Player>>,
    traffic: Res<Traffic>,
    mut notes: MessageWriter<Note>,
    mut cues: MessageWriter<Cue>,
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
    let hostile = |side: &Side| enemies(*side, Side::Player, traffic.quarrel());
    let assist = if let Some((_, t, m, _)) = target.0.and_then(|t| others.get(t).ok()).filter(|o| hostile(o.3) && o.1.translation.distance(at.translation) < 1100.0)
        && let Some(goal) = flight::lead(at.translation, t.translation, m.velocity - motion.velocity, SHOT_SPEED)
    {
        crate::pad::steady(at.forward().angle_between(goal - at.translation))
    } else { 1.0 };
    *stick = input.steer(&mut hands, &settings, dt, assist);

    if input.taps.target {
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
    if input.taps.jump {
        match (course.leap, course.to) {
            (Leap::Charging(_), _) => {
                course.leap = Leap::Idle;
                note(&mut notes, "Jump called off.");
            }
            (Leap::Idle, None) => {
                note(&mut notes, if input.held.pad { "No course set. The touchpad opens the chart." } else { "No course set. Open the chart with M." });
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

fn pilots(time: Res<Time<Simulation>>, traffic: Res<Traffic>, mut ships: Query<(Entity, &Transform, &Motion, &Side, &Ship, Option<&mut Mind>, &mut Stick, Option<&Errand>)>) {
    let dt = time.delta_secs();
    let quarrel = traffic.quarrel();
    let seen: Vec<_> = ships.iter().map(|(e, t, m, s, ..)| (e, t.translation, m.velocity, *s)).collect();
    for (me, at, motion, side, ship, mind, mut stick, errand) in &mut ships {
        let Some(mut mind) = mind else { continue };
        let foe = seen
            .iter()
            // Raiders pick on the weak. They leave anyone in a uniform alone until it shoots first.
            .filter(|(e, _, _, s)| *e != me && enemies(*side, *s, quarrel) && !(*side == Side::Raider && matches!(s, Side::Warden | Side::Muster | Side::Hunter) && ship.struck_by() != Some(*s)))
            // During the lessons the only raider is the practice drone, and that one is for the pilot.
            .filter(|(_, _, _, s)| !(traffic.calm && *s == Side::Raider))
            .map(|f| (f, f.1.distance(at.translation)))
            // A smuggler only runs once the law is close.
            .filter(|(_, d)| *d < if *side == Side::Smuggler { 1500.0 } else { 5000.0 } && !side.meek())
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(f, _)| Foe { at: f.1, velocity: f.2 });
        // Raiders lose their nerve. Smugglers never had any.
        let nerve = match side { Side::Raider => ship.hull_share(), Side::Smuggler => 0.0, _ => 1.0 };
        let busy = foe.is_some();
        let (next, mut wish) = flight::think(*mind, at, motion, foe, nerve, ship.skill(), SHOT_SPEED, dt);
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

fn fly(time: Res<Time<Simulation>>, mut ships: Query<(&mut Transform, &mut Motion, &Stick, &Handling)>) {
    for (mut at, mut motion, stick, hull) in &mut ships {
        flight::step(&mut at, &mut motion, stick, hull, time.delta_secs());
    }
}

/// Rocks and the station are hard. The station also minds.
fn bump(
    drift: Res<Drift>,
    mut life: ResMut<Life>,
    mut traffic: ResMut<Traffic>,
    mut ships: Query<(&mut Transform, &mut Motion, &mut Ship, Has<Player>)>,
    rocks: Query<(&Transform, &Rock), Without<Ship>>,
    mut cues: MessageWriter<Cue>,
    mut notes: MessageWriter<Note>,
) {
    let system = &drift.0.systems[life.0.system];
    let harbour = system.harbour();
    for (mut at, mut motion, mut ship, mine) in &mut ships {
        let mut push = None;
        for (rock, r) in &rocks {
            let gap = at.translation - rock.translation;
            let near = r.radius * 0.92 + ship.radius() * 0.6;
            if gap.length_squared() < near * near {
                push = Some((gap.normalize_or(Vec3::Y), near - gap.length()));
            }
        }
        let (out, gap) = solid::nearest(harbour, at.translation - STATION);
        let station = gap < ship.radius() * 0.6;
        if station {
            push = Some((out, ship.radius() * 0.6 - gap));
        }
        let Some((normal, depth)) = push else { continue };
        at.translation += normal * depth;
        let into = -motion.velocity.dot(normal);
        if into > 0.0 {
            motion.velocity += normal * into * 1.5;
            if into > 18.0 {
                // As fast as a cradle still takes a ship, a touch is only a touch.
                let ram = station && into > flight::CLAMP_SPEED;
                if ram { ship.crash(into * 0.35); } else { ship.hurt(into * 0.35, None); }
                cues.write(Cue::Hit(at.translation));
                if mine {
                    cues.write(Cue::Hurt);
                }
                if ram && mine && !ship.destroyed() {
                    let (now, learning) = (traffic.clock, traffic.calm);
                    match traffic.law.ram(&mut life.0, system.order, now, learning) {
                        Some(Dent::Warning) => note(&mut notes, "Mind the paintwork. The next dent goes on your bill."),
                        Some(Dent::Billed { sum, owed }) => {
                            note(&mut notes, if owed > 0 { format!("The station bills you {sum} credits for the dent. You are {owed} short, and the wardens will remember.") } else { format!("The station bills you {sum} credits for the dent.") });
                            cues.write(Cue::Deny);
                        }
                        None => {}
                    }
                }
            }
        }
    }
}
