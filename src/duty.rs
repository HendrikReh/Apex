//! The law and the job board, acted out in flight: boardings, convoys, wanted raiders, and robbery.

use crate::{
    career::Career,
    flight::Mind,
    folk::{Side, enemies},
    galaxy::Rng,
    market::{CAPTIVES, LAWLESS},
    play::{Course, Cue, Deed, Leap, Life, Note, Player, Ship, Sparks, Target, Traffic, crates, note, spawn_ship},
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
    pub job: u64,
    slot: Vec3,
}

/// The raider somebody pays for.
#[derive(Component)]
pub struct Quarry {
    pub job: u64,
    pub name: String,
}

/// Has already given up its cargo.
#[derive(Component)]
pub struct Robbed;

/// A ship went down.
#[derive(Message, Clone, Copy, Debug)]
pub struct Down {
    pub side: Side,
    /// The last hit came from the player.
    pub mine: bool,
    pub mark: Option<u64>,
    pub ward: Option<u64>,
}

/// How far the wardens are with the player's ship. One look per visit.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Check {
    #[default]
    Unseen,
    /// Told to stop. Running out of time counts as running.
    Hailed { by: Entity, left: f32 },
    Aboard { by: Entity, left: f32 },
    Done,
}

/// They talk to pilots this far away, and come aboard from this close.
const HAIL: f32 = 900.0;
const BOARD: f32 = 190.0;
const PATIENCE: f32 = 14.0;
const SEARCH: f32 = 5.0;
const STILL: f32 = 18.0;

pub struct DutyPlugin;

impl Plugin for DutyPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Down>();
    }
}

/// How likely a patrol is to want a look inside.
fn suspicion(life: &Career, order: f32) -> f32 {
    0.16 + 0.10 * order + if life.smuggling() { 0.18 + 0.40 * order } else { 0.0 } + if life.price > 0 { 0.12 } else { 0.0 }
}

/// Whether wardens can be talked out of what they found, for how much, and how likely it is to work.
/// An empty purse talks to nobody.
fn bribe(life: &Career, order: f32) -> Option<(i64, f32)> {
    let fine = life.exposure();
    let sum = fine * 2 / 5 + 100;
    (fine > 0 && order < 0.75 && life.credits >= sum).then_some((sum, 0.95 - order * 0.9))
}

/// A departure ends the search under the law of the system being left.
pub fn evade(state: &mut Traffic, life: &mut Career, order: f32, notes: &mut MessageWriter<Note>, cues: &mut MessageWriter<Cue>) {
    let (price, alarm) = match state.check {
        Check::Hailed { .. } => (300, Cue::Deny),
        Check::Aboard { .. } => (500, Cue::Alarm),
        _ => return,
    };
    state.wanted = order >= LAWLESS;
    life.crime(price, order);
    if matches!(state.check, Check::Hailed { .. }) {
        note(notes, format!("You ran from a patrol. The price on you is {} credits.", life.price));
    } else {
        note(notes, "You tore away with wardens in the airlock. They will not forget that.");
    }
    state.check = Check::Done;
    cues.write(Cue::Say(Line::Price));
    cues.write(alarm);
}

#[allow(clippy::too_many_arguments)]
pub fn patrol(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    drift: Res<Drift>,
    course: Res<Course>,
    mut commands: Commands,
    mut state: ResMut<Traffic>,
    mut life: ResMut<Life>,
    player: Query<(&Transform, &crate::flight::Motion), With<Player>>,
    ships: Query<(Entity, &Transform, &Side), Without<Player>>,
    mut notes: MessageWriter<Note>,
    mut cues: MessageWriter<Cue>,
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
    if keys.just_pressed(KeyCode::KeyC) {
        let out = life.0.dump();
        if out.is_empty() {
            note(&mut notes, if life.0.hold[CAPTIVES] > 0 { "Nobody goes out of this airlock." } else { "Nothing in the hold that has to go." });
        } else {
            let n = out.len();
            state.jetsam.extend(out);
            cues.write(Cue::Scoop);
            let watched = match state.check { Check::Hailed { by, .. } | Check::Aboard { by, .. } => ships.get(by).is_ok_and(|s| s.1.translation.distance(me.translation) < 450.0), _ => false };
            if watched {
                life.0.crime(150, order);
                note(&mut notes, "The hold is clean, but they saw it go. That puts a price on you.");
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
        _ if state.wanted => state.check = Check::Done,
        Check::Unseen => {
            if state.calm || fight || state.clock < 5.0 || course.leap != Leap::Idle {
                return;
            }
            let near = ships.iter().filter(|(_, _, s)| matches!(s, Side::Warden | Side::Muster)).map(|(e, t, _)| (e, t.translation.distance(me.translation))).filter(|(_, d)| *d < HAIL).min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((by, _)) = near else { return };
            state.check = Check::Done;
            if state.rng.unit() < suspicion(&life.0, order) || state.nosy {
                state.check = Check::Hailed { by, left: PATIENCE };
                note(&mut notes, "Patrol: stop your engines and hold still. We are coming aboard.");
                cues.write(Cue::Alarm);
                cues.write(Cue::Say(Line::Patrol));
            } else if life.0.smuggling() {
                note(&mut notes, "A patrol looked you over and lost interest.");
            }
        }
        Check::Hailed { by, left } => {
            let Ok((_, at, _)) = ships.get(by) else {
                state.check = Check::Done;
                return;
            };
            let far = at.translation.distance(me.translation);
            // Come up beside the ship, not into it.
            let side = me.right().dot(at.translation - me.translation).signum();
            commands.entity(by).insert(Errand { to: me.translation + me.right() * side * 70.0 + Vec3::Y * 12.0, near: 45.0 });
            let left = if speed > STILL && !fight { left - dt } else { left };
            if left <= 0.0 || far > 3200.0 {
                evade(&mut state, &mut life.0, order, &mut notes, &mut cues);
                release(&mut commands, by, STATION);
            } else if speed < STILL && far < BOARD {
                state.check = Check::Aboard { by, left: SEARCH };
                note(&mut notes, match bribe(&life.0, order) { Some((sum, _)) => format!("They are aboard. {sum} credits might make them forget what they see. G to try."), None => "They are aboard. Hold still.".to_string() });
                cues.write(Cue::Clamp);
                cues.write(Cue::Say(Line::Aboard));
            } else {
                state.check = Check::Hailed { by, left };
            }
        }
        Check::Aboard { by, left } => {
            if ships.get(by).is_err() {
                state.check = Check::Done;
                return;
            }
            commands.entity(by).insert(Errand { to: me.translation + me.right() * 70.0, near: 90.0 });
            if speed > STILL * 1.6 {
                evade(&mut state, &mut life.0, order, &mut notes, &mut cues);
                release(&mut commands, by, STATION);
                return;
            }
            if keys.just_pressed(KeyCode::KeyG) && let Some((sum, chance)) = bribe(&life.0, order) {
                state.check = Check::Done;
                release(&mut commands, by, STATION);
                if state.rng.unit() < chance {
                    life.0.credits -= sum;
                    note(&mut notes, format!("{sum} credits change hands. They saw an empty hold."));
                    cues.write(Cue::Coin);
                } else {
                    life.0.crime(300, order);
                    let found = life.0.searched();
                    note(&mut notes, format!("An honest one. The contraband is gone, the fine is {} credits, and there is a price on you.", found.fine));
                    cues.write(Cue::Say(Line::Price));
                    cues.write(Cue::Deny);
                }
                return;
            }
            if left > dt {
                state.check = Check::Aboard { by, left: left - dt };
                return;
            }
            state.check = Check::Done;
            release(&mut commands, by, STATION);
            let found = life.0.searched();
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
    mut deeds: MessageReader<Deed>,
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
    if !deeds.read().any(|d| matches!(d, Deed::Launched | Deed::Jumped)) || state.calm {
        return;
    }
    let Ok(me) = player.single() else { return };
    for late in life.0.overdue() {
        note(&mut notes, format!("Too late for a job: {}.", late.title()));
    }
    let here = life.0.system;
    let system = &drift.0.systems[here];
    if state.wanted {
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
                    let ship = spawn_ship(&mut commands, &models, &fx, Side::Hauler, at, me.forward() * 50.0, None, 0.4);
                    commands.entity(ship).insert((Mind::Cruise(at.translation), Errand { to: at.translation, near: 60.0 }, Ward { job: j.id, slot }));
                }
                state.least = state.least.max(1 + (system.danger() > 1.4) as u32);
                state.raid_in = state.raid_in.min(16.0);
            }
            Task::Clear { system, left, .. } if *system == here => {
                state.least = state.least.max((*left).min(3));
                state.raid_in = 7.0;
            }
            Task::Sink { system, .. } if *system == here => {
                state.hauler_in = 4.0;
            }
            Task::Hunt { name, system } if *system == here => {
                let turn = Quat::from_rotation_y(state.rng.range(-0.7, 0.7));
                let from = me.translation + turn * *me.forward() * 2500.0 + Vec3::Y * 180.0;
                let skill = (0.72 + settings.level.rules().skill).clamp(0.3, 1.0);
                for k in 0..2 + state.rng.below(2) {
                    let at = Transform::from_translation(from + Vec3::new(k as f32 * 80.0, k as f32 * -30.0, k as f32 * 60.0)).looking_at(me.translation, Vec3::Y);
                    let ship = spawn_ship(&mut commands, &models, &fx, Side::Raider, at, at.forward() * 60.0, None, if k == 0 { skill } else { skill * 0.5 });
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
        ship.hull_max *= 1.9;
        ship.shield_max *= 1.6;
        (ship.hull, ship.shield) = (ship.hull_max, ship.shield_max);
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
pub fn settle(mut downs: MessageReader<Down>, mut life: ResMut<Life>, mut notes: MessageWriter<Note>, mut cues: MessageWriter<Cue>) {
    for d in downs.read() {
        if let Some(id) = d.ward {
            match life.0.convoy(id, false) {
                Some((_, 0)) => note(&mut notes, "The last hauler of the convoy is gone. Nobody pays for that."),
                Some((_, n)) => note(&mut notes, if n == 1 { "The convoy lost a hauler. One is left.".into() } else { format!("The convoy lost a hauler. {n} are left.") }),
                None => {}
            }
        }
        let done = match d.side {
            Side::Raider if d.mine => life.0.raider_down(d.mark),
            Side::Hauler if d.mine && d.ward.is_none() => life.0.hauler_down(),
            _ => vec![],
        };
        for (title, pay) in done {
            note(&mut notes, format!("{title}: done. {pay} credits."));
            cues.write(Cue::Coin);
        }
        if let Some(id) = d.mark.filter(|_| !d.mine) {
            life.0.drop_job(id);
            note(&mut notes, "Somebody else got to your raider first.");
        }
    }
}

/// Your cargo or your ship.
#[allow(clippy::too_many_arguments)]
pub fn rob(
    keys: Res<ButtonInput<KeyCode>>,
    drift: Res<Drift>,
    models: Res<Models>,
    target: Res<Target>,
    mut commands: Commands,
    mut state: ResMut<Traffic>,
    mut life: ResMut<Life>,
    player: Query<&Transform, With<Player>>,
    ships: Query<(Entity, &Transform, &crate::flight::Motion, &Side, &Ship, Has<Ward>, Has<Robbed>), Without<Player>>,
    mut notes: MessageWriter<Note>,
    mut cues: MessageWriter<Cue>,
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
    let scared = ship.shield < ship.shield_max * 0.35;
    if scared && !ward && !robbed && !state.hinted && ship.struck_by == Some(Side::Player) {
        state.hinted = true;
        note(&mut notes, "Its shield is down. G to demand the cargo.");
    }
    if !keys.just_pressed(KeyCode::KeyG) {
        return;
    }
    if ward {
        note(&mut notes, "That one is in your care.");
    } else if robbed {
        note(&mut notes, "Its hold is empty.");
    } else if !scared {
        note(&mut notes, "They laugh. Their shield is still up.");
        cues.write(Cue::Deny);
    } else {
        let n = 3 + state.rng.below(3);
        let goods: Vec<_> = (0..n).map(|_| loot(Side::Hauler, &mut state.rng)).collect();
        crates(&mut commands, &models, &mut state.rng, at.translation, motion.velocity * 0.1, &goods);
        commands.entity(e).insert((Robbed, Mind::Cruise(at.translation + (at.translation - me.translation).normalize_or(Vec3::Y) * 9000.0)));
        let order = drift.0.systems[life.0.system].order;
        life.0.crime(150, order);
        life.0.record.robbed += 1;
        note(&mut notes, format!("The hauler drops {n} crates and runs. The price on you is {} credits.", life.0.price));
        cues.write(Cue::Say(Line::Price));
        cues.write(Cue::Coin);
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
    fn a_bribe_needs_money_and_something_to_hide() {
        let mut c = Career::new(1);
        c.credits = 10_000;
        assert_eq!(bribe(&c, 0.3), None);
        c.hold[crate::market::HUSHDUST] = 2;
        let (sum, chance) = bribe(&c, 0.3).unwrap();
        assert!(sum == 2 * 450 * 2 / 5 + 100 && chance > 0.5);
        assert_eq!(bribe(&c, 0.9), None, "nobody takes money where everybody is watching");
        c.credits = sum - 1;
        assert_eq!(bribe(&c, 0.3), None);
    }

    #[test]
    fn contraband_draws_the_eye_and_order_sharpens_it() {
        let (clean, mut dirty) = (Career::new(1), Career::new(1));
        dirty.hold[crate::market::HUSHDUST] = 3;
        for order in [0.0, 0.5, 0.95] {
            assert!(suspicion(&dirty, order) > suspicion(&clean, order) + 0.15);
            assert!((0.0..0.9).contains(&suspicion(&dirty, order)));
        }
        assert!(suspicion(&dirty, 0.95) > 0.6);
    }

    #[test]
    fn haulers_carry_mostly_honest_cargo() {
        let mut rng = Rng::new(5);
        let bad = (0..1000).filter(|_| GOODS[loot(Side::Hauler, &mut rng)].illicit()).count();
        assert!((20..120).contains(&bad), "{bad}");
        assert!((0..1000).any(|_| loot(Side::Raider, &mut rng) == CAPTIVES));
    }
}
