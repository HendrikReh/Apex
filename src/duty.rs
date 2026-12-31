//! The law and the job board, acted out in flight: boardings, convoys, wanted raiders, and robbery.

use crate::{
    career::{Career, settlement::{Claim, Settlement}},
    flight::Mind,
    folk::{Side, enemies},
    galaxy::Rng,
    market::CAPTIVES,
    law::{self, Approach, Check, Demand, Escape, HAIL, Inspection, bribe},
    combat::Ship,
    play::{clock::Simulation, input::{Contact, Input, Outcome}, Course, Cue, Leap, Life, Note, Player, Sparks, Target, Traffic, note, salvage::crates, Pilot, spawn_ship},
    scene::{Drift, Models, STATION},
    settings::Settings,
    voice::Line,
    work::Task,
};
use bevy::prelude::*;

/// Go there and stop. For ships that keep somebody company.
#[derive(Component)]
pub struct Errand {
    pub to: Vec3,
    pub near: f32,
}

/// A hauler of the player's convoy: the job, and its place beside the player.
#[derive(Component)]
pub struct Ward {
    pub job: crate::work::JobId,
    slot: Vec3,
}

/// The raider somebody pays for.
#[derive(Component)]
pub struct Quarry {
    pub job: crate::work::JobId,
    pub name: String,
}

/// Has already given up its cargo.
#[derive(Component)]
pub struct Robbed;

/// Redeem after convoy arrivals, before a jump can change the active jobs.
#[derive(Resource, Default)]
pub struct Claims(Vec<Claim>);

impl Claims {
    pub fn queue(&mut self, claim: Claim) { self.0.push(claim); }
}

/// A departure ends the search under the law of the system being left.
pub fn evade(state: &mut Traffic, life: &mut Career, order: f32, notes: &mut MessageWriter<Note>, cues: &mut MessageWriter<Cue>) {
    let Some(cause) = state.law.evade(&mut state.check, life, order) else { return };
    let alarm = match cause {
        Escape::Hail => {
            note(notes, format!("You ran from a patrol. You owe the wardens {} credits.", life.writs.due()));
            Cue::Deny
        }
        Escape::Boarding => {
            note(notes, "You tore away with wardens in the airlock. They will not forget that.");
            Cue::Alarm
        }
    };
    cues.write(Cue::Say(Line::Price));
    cues.write(alarm);
}

#[allow(clippy::too_many_arguments)]
pub fn patrol(
    time: Res<Time<Simulation>>,
    input: Res<Input>,
    contact: Res<Contact>,
    drift: Res<Drift>,
    course: Res<Course>,
    mut commands: Commands,
    mut state: ResMut<Traffic>,
    mut life: ResMut<Life>,
    player: Query<(&Transform, &crate::flight::Motion), With<Player>>,
    ships: Query<(Entity, &Transform, &Side), Without<Player>>,
    mut notes: MessageWriter<Note>,
    mut cues: MessageWriter<Cue>,
    mut outcomes: MessageWriter<Outcome>,
) {
    let Ok((me, motion)) = player.single() else { return };
    let order = drift.0.systems[life.0.system].order;
    let dt = time.delta_secs();
    let speed = motion.velocity.length();
    let release = |commands: &mut Commands, by: Entity, at: Vec3| {
        if let Ok(mut e) = commands.get_entity(by) {
            e.remove::<Errand>().insert(Mind::Cruise(at + Vec3::new(1800.0, 500.0, -5200.0)));
        }
    };
    // Dumping it before anyone looks is the oldest trick there is.
    if input.taps.dump {
        let watched = match state.check { Check::Hailed { by, .. } | Check::Aboard { by, .. } => ships.get(by).is_ok_and(|s| s.1.translation.distance(me.translation) < 450.0), _ => false };
        let out = law::jettison(&mut life.0, order, watched);
        if out.is_empty() {
            note(&mut notes, if life.0.ship.hold[CAPTIVES] > 0 { "Nobody goes out of this airlock." } else { "Nothing in the hold that has to go." });
        } else {
            let n = out.len();
            state.jetsam.extend(out);
            cues.write(Cue::Scoop);
            if watched {
                note(&mut notes, "They saw the crates go. You owe the wardens.");
                cues.write(Cue::Say(Line::Price));
            } else {
                note(&mut notes, if n == 1 { "One crate out of the airlock.".into() } else { format!("{n} crates out of the airlock.") });
            }
        }
    }
    // Nobody checks papers in the middle of a fight.
    let quarrel = state.quarrel();
    let fight = ships.iter().any(|(_, t, s)| !s.lawful() && enemies(*s, Side::Player, quarrel) && t.translation.distance(me.translation) < 4500.0);
    match state.check {
        Check::Done => {}
        _ if state.law.wanted() => state.check = Check::Done,
        Check::Unseen => {
            if state.calm || fight || state.clock < 5.0 || course.leap != Leap::Idle {
                return;
            }
            let near = ships.iter().filter(|(_, _, s)| matches!(s, Side::Warden | Side::Muster)).map(|(e, t, _)| (e, t.translation.distance(me.translation))).filter(|(_, d)| *d < HAIL).min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((by, _)) = near else { return };
            let state = &mut *state;
            if state.check.hail(by, &life.0, order, state.patrol_rng.unit(), state.nosy) {
                note(&mut notes, "Patrol: stop your engines and hold still. We are coming aboard.");
                cues.write(Cue::Alarm);
                cues.write(Cue::Say(Line::Patrol));
            } else if life.0.ship.smuggling() {
                note(&mut notes, "A patrol looked you over and lost interest.");
            }
        }
        Check::Hailed { by, .. } => {
            let Ok((_, at, _)) = ships.get(by) else {
                state.check = Check::Done;
                return;
            };
            let far = at.translation.distance(me.translation);
            // Come up beside the ship, not into it.
            let side = me.right().dot(at.translation - me.translation).signum();
            commands.entity(by).insert(Errand { to: me.translation + me.right() * side * 70.0 + Vec3::Y * 12.0, near: 45.0 });
            match state.check.approach(speed, far, fight, dt) {
                Approach::Wait => return,
                Approach::Fled => {
                    evade(&mut state, &mut life.0, order, &mut notes, &mut cues);
                    release(&mut commands, by, STATION);
                    return;
                }
                Approach::Board => {}
            }
            note(&mut notes, match bribe(&life.0, order) { Some((sum, _)) => format!("They are aboard. {sum} credits might make them forget what they see. G to try."), None => "They are aboard. Hold still.".to_string() });
            cues.write(Cue::Clamp);
            cues.write(Cue::Say(Line::Aboard));
        }
        Check::Aboard { by, .. } => {
            if ships.get(by).is_err() {
                state.check = Check::Done;
                return;
            }
            commands.entity(by).insert(Errand { to: me.translation + me.right() * 70.0, near: 90.0 });
            let state = &mut *state;
            let Some(result) = state.check.inspect(&mut life.0, order, speed, dt, *contact == Contact::Bribe, || state.patrol_rng.unit()) else { return };
            release(&mut commands, by, STATION);
            let found = match result {
                Inspection::Fled => { evade(state, &mut life.0, order, &mut notes, &mut cues); return; }
                Inspection::Bribed(sum) => { outcomes.write(Outcome::Bribed(sum)); return; }
                Inspection::Fined(fine) => { outcomes.write(Outcome::Fined(fine)); return; }
                Inspection::Searched(search) => search,
            };
            if found.rescued > 0 {
                note(&mut notes, if found.rescued == 1 { "They take the captive you picked up home, and thank you.".into() } else { format!("They take the {} captives you picked up home, and thank you.", found.rescued) });
            }
            if found.crates > 0 {
                note(&mut notes, format!("They found contraband. {} gone, and a fine of {} credits.", if found.crates == 1 { "One crate is".into() } else { format!("{} crates are", found.crates) }, found.fine));
                cues.write(Cue::Deny);
            } else if found.rescued == 0 {
                note(&mut notes, "Nothing to find. Safe lanes, pilot.");
                cues.write(Cue::Say(Line::Clean));
                cues.write(Cue::Coin);
            }
        }
    }
}

/// Brings in whatever the player's jobs need, on leaving a station and after every jump.
#[allow(clippy::too_many_arguments)]
pub fn muster_up(
    mut commands: Commands,
    models: Res<Models>,
    fx: Res<Sparks>,
    drift: Res<Drift>,
    settings: Res<Settings>,
    mut state: ResMut<Traffic>,
    mut life: ResMut<Life>,
    player: Query<&Transform, With<Player>>,
    mut notes: MessageWriter<Note>,
) {
    if !std::mem::take(&mut state.muster) || state.calm {
        return;
    }
    let Ok(me) = player.single() else { return };
    for late in life.0.overdue() {
        note(&mut notes, format!("Too late for a job: {}.", late.title()));
    }
    let here = life.0.system;
    let system = &drift.0.systems[here];
    if state.law.wanted() {
        note(&mut notes, "The wardens here know your face.");
    }
    for j in &life.0.jobs {
        match &j.task {
            Task::Escort { left, .. } => {
                for k in 0..*left {
                    let (side, row) = (if k % 2 == 0 { 1.0 } else { -1.0 }, (k / 2) as f32);
                    let slot = Vec3::new(side * (95.0 + 60.0 * row), 30.0 + 25.0 * row, 40.0 * row);
                    let mut at = *me;
                    at.translation += me.right() * slot.x + me.up() * slot.y + me.forward() * (260.0 + 70.0 * row);
                    let ship = spawn_ship(&mut commands, &models, &fx, Pilot::stock(Side::Hauler, 0.4), at, me.forward() * 50.0);
                    commands.entity(ship).insert((Mind::Cruise(at.translation), Errand { to: at.translation, near: 60.0 }, Ward { job: j.id, slot }));
                }
                state.least = state.least.max(1 + (system.danger() > 1.4) as u32);
                state.raid_in = state.raid_in.min(16.0);
            }
            Task::Clear { system, left, .. } if system.0 == here => {
                state.least = state.least.max((*left).min(3));
                state.raid_in = 7.0;
            }
            Task::Sink { system, .. } if system.0 == here => {
                state.hauler_in = 4.0;
            }
            Task::Hunt { name, system } if system.0 == here => {
                let turn = Quat::from_rotation_y(state.rng.range(-0.7, 0.7));
                let from = me.translation + turn * *me.forward() * 2500.0 + Vec3::Y * 180.0;
                let skill = (0.72 + settings.level.rules().skill).clamp(0.3, 1.0);
                for k in 0..2 + state.rng.below(2) {
                    let at = Transform::from_translation(from + Vec3::new(k as f32 * 80.0, k as f32 * -30.0, k as f32 * 60.0)).looking_at(me.translation, Vec3::Y);
                    let ship = spawn_ship(&mut commands, &models, &fx, Pilot::stock(Side::Raider, if k == 0 { skill } else { skill * 0.5 }), at, at.forward() * 60.0);
                    commands.entity(ship).insert(Mind::Hunt);
                    if k == 0 {
                        commands.entity(ship).insert(Quarry { job: j.id, name: name.clone() });
                    }
                }
                note(&mut notes, format!("{name} is here."));
                state.raid_in = state.raid_in.max(60.0);
            }
            _ => {}
        }
    }
}

/// Nobody gets a name by flying an ordinary ship.
pub fn toughen(mut marks: Query<&mut Ship, Added<Quarry>>) {
    for mut ship in &mut marks {
        ship.toughen();
    }
}

/// Keeps the convoy beside the player, and pays for every ship that gets home.
pub fn convoy(mut commands: Commands, mut life: ResMut<Life>, player: Query<&Transform, With<Player>>, mut wards: Query<(Entity, &Transform, &Ward, &mut Errand)>, mut notes: MessageWriter<Note>, mut cues: MessageWriter<Cue>) {
    let Ok(me) = player.single() else { return };
    for (e, at, ward, mut errand) in &mut wards {
        let Some(job) = life.0.jobs.iter().find(|j| j.id == ward.job) else {
            // The player gave the job up. They find their own way.
            commands.entity(e).remove::<(Ward, Errand)>();
            continue;
        };
        if job.place() == life.0.system {
            errand.to = STATION + Vec3::new(ward.slot.x * 1.6, 170.0 + ward.slot.y, -720.0);
            if at.translation.distance(errand.to) < 170.0 {
                commands.entity(e).despawn();
                if let Some((pay, left)) = life.0.convoy(ward.job, true) {
                    note(&mut notes, match left { 0 => format!("The last of the convoy is home. {pay} credits."), 1 => format!("A hauler is home. {pay} credits, and one more to come."), n => format!("A hauler is home. {pay} credits, and {n} more to come.") });
                    cues.write(Cue::Coin);
                }
            }
        } else {
            // They wait outside while the player is at the station.
            let lead = if me.translation.distance(STATION) < 900.0 { STATION + Vec3::new(0.0, 120.0, -1000.0) } else { me.translation };
            errand.to = lead + ward.slot;
        }
    }
}

/// Settles what a wreck means for the player's jobs.
pub fn settle(mut claims: ResMut<Claims>, mut life: ResMut<Life>, mut notes: MessageWriter<Note>, mut cues: MessageWriter<Cue>) {
    if claims.0.is_empty() { return; }
    for claim in claims.0.drain(..) {
        match life.0.redeem(claim) {
            Some(Settlement::LostEscort(0)) => note(&mut notes, "The last hauler of the convoy is gone. Nobody pays for that."),
            Some(Settlement::LostEscort(n)) => note(&mut notes, if n == 1 { "The convoy lost a hauler. One is left.".into() } else { format!("The convoy lost a hauler. {n} are left.") }),
            Some(Settlement::Completed(jobs)) => for (title, pay) in jobs {
                note(&mut notes, format!("{title}: done. {pay} credits."));
                cues.write(Cue::Coin);
            },
            Some(Settlement::Missed) => note(&mut notes, "Somebody else got to your raider first."),
            None => {}
        }
    }
}

/// Your cargo or your ship.
#[allow(clippy::too_many_arguments)]
pub fn rob(
    contact: Res<Contact>,
    drift: Res<Drift>,
    models: Res<Models>,
    target: Res<Target>,
    mut commands: Commands,
    mut state: ResMut<Traffic>,
    mut life: ResMut<Life>,
    player: Query<&Transform, With<Player>>,
    ships: Query<(Entity, &Transform, &crate::flight::Motion, &Side, &Ship, Has<Ward>, Has<Robbed>), Without<Player>>,
    mut notes: MessageWriter<Note>,
    mut outcomes: MessageWriter<Outcome>,
) {
    let Ok(me) = player.single() else { return };
    // Dealing with a smuggler or a boarding party comes first.
    if matches!(state.check, Check::Aboard { .. }) || ships.iter().any(|s| *s.3 == Side::Smuggler && s.1.translation.distance(me.translation) < 320.0) {
        return;
    }
    let hauler = ships
        .iter()
        .filter(|s| *s.3 == Side::Hauler && s.1.translation.distance(me.translation) < 700.0)
        // The one in the sights, otherwise the nearest.
        .min_by_key(|s| (target.0 != Some(s.0), s.1.translation.distance(me.translation) as u32));
    let Some((e, at, motion, _, ship, ward, robbed)) = hauler else { return };
    let scared = ship.shield_share() < 0.35;
    if scared && !ward && !robbed && !state.hinted && ship.struck_by() == Some(Side::Player) {
        state.hinted = true;
        note(&mut notes, "Its shield is down. G to demand the cargo.");
    }
    if *contact != Contact::Demand {
        return;
    }
    let order = drift.0.systems[life.0.system].order;
    match law::demand(&mut life.0, order, ward, robbed, scared) {
        Demand::Protected => note(&mut notes, "That one is in your care."),
        Demand::Empty => note(&mut notes, "Its hold is empty."),
        Demand::Defied => { outcomes.write(Outcome::Refused("They laugh. Their shield is still up.")); }
        Demand::Yielded => {
            let n = 3 + state.loot_rng.below(3);
            let goods: Vec<_> = (0..n).map(|_| loot(Side::Hauler, &mut state.loot_rng)).collect();
            crates(&mut commands, &models, &mut state.loot_rng, at.translation, motion.velocity * 0.1, &goods);
            commands.entity(e).insert((Robbed, Mind::Cruise(at.translation + (at.translation - me.translation).normalize_or(Vec3::Y) * 9000.0)));
            outcomes.write(Outcome::Robbed { dropped: n, price: life.0.writs.due() });
        }
    }
}

/// What falls out of a ship of this kind.
pub fn loot(side: Side, rng: &mut Rng) -> usize {
    use crate::market::{GLASS, HUSHDUST, LANCES, UNSTAMPED};
    let honest = GLASS + 1;
    match side {
        Side::Shard => GLASS,
        Side::Smuggler => rng.pick(&[UNSTAMPED, UNSTAMPED, HUSHDUST, HUSHDUST, LANCES]),
        Side::Raider if rng.unit() < 0.22 => rng.pick(&[UNSTAMPED, HUSHDUST, LANCES, CAPTIVES]),
        Side::Hauler if rng.unit() < 0.06 => rng.pick(&[UNSTAMPED, HUSHDUST]),
        _ => rng.below(honest),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::GOODS;

    #[test]
    fn haulers_carry_mostly_honest_cargo() {
        let mut rng = Rng::new(5);
        let bad = (0..1000).filter(|_| GOODS[loot(Side::Hauler, &mut rng)].illicit()).count();
        assert!((20..120).contains(&bad), "{bad}");
        assert!((0..1000).any(|_| loot(Side::Raider, &mut rng) == CAPTIVES));
    }
}
