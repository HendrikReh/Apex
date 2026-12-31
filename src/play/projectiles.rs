//! Find the first contact on a bolt's path before changing a ship or the pilot's record.

use super::*;
use clock::Pose;
use crate::law::Offence;

/// Exact ties favour cover. The entity breaks ties between coincident hulls independently of query order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Hit {
    Station,
    Rock,
    Hull(Entity),
}

#[derive(Default)]
struct Impact(Option<(f32, Hit)>);

impl Impact {
    fn consider(&mut self, time: Option<f32>, hit: Hit) {
        if let Some(t) = time
            && self.0.is_none_or(|old| (t, hit) < old)
        {
            self.0 = Some((t, hit));
        }
    }
}

type Hulls<'w, 's> = Query<'w, 's, (Entity, &'static Transform, &'static Motion, &'static Side, &'static mut Ship, Option<&'static Pose>)>;
type Obstacles<'w, 's> = Query<'w, 's, (&'static Transform, &'static Rock), (Without<Shot>, Without<Ship>)>;

#[allow(clippy::too_many_arguments)]
pub(super) fn shots(
    time: Res<Time<Simulation>>,
    fx: Res<Sparks>,
    mut commands: Commands,
    mut traffic: ResMut<Traffic>,
    mut shots: Query<(Entity, &mut Transform, &mut Shot), Without<Ship>>,
    mut ships: Hulls,
    target: Res<Target>,
    (ball, mut blasts): (Res<Ball>, ResMut<Assets<Blast>>),
    rocks: Obstacles,
    settings: Res<Settings>,
    drift: Res<Drift>,
    mut life: ResMut<Life>,
    mut cues: MessageWriter<Cue>,
    mut notes: MessageWriter<Note>,
) {
    let dt = time.delta_secs();
    let system = &drift.0.systems[life.0.system];
    for (e, mut at, mut shot) in &mut shots {
        let travel = shot.left.min(dt);
        if travel <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let from = at.translation;
        let to = from + shot.velocity * travel;
        let mut first = Impact::default();
        first.consider(solid::strike(system.harbour(), from - STATION, to - STATION), Hit::Station);
        for (rock, r) in &rocks {
            first.consider(flight::strike(from, to, rock.translation, r.radius * 0.9), Hit::Rock);
        }
        let quarrel = traffic.quarrel();
        for (who, ship_at, _, side, ship, pose) in &ships {
            if ship.destroyed() || *side == shot.side || (shot.side != Side::Player && !enemies(shot.side, *side, quarrel)) {
                continue;
            }
            // In the moving ship's frame the target stays at the origin, even for a shorter final tick.
            let start = pose.map_or(ship_at.translation, |p| p.previous.translation);
            let end = start.lerp(ship_at.translation, travel / dt);
            first.consider(flight::strike(from - start, to - end, Vec3::ZERO, ship.radius()), Hit::Hull(who));
        }
        shot.left -= travel;
        let Some((t, hit)) = first.0 else {
            at.translation = to;
            if shot.left <= 0.0 { commands.entity(e).despawn(); }
            continue;
        };
        commands.entity(e).despawn();
        let place = from.lerp(to, t);
        let Hit::Hull(who) = hit else {
            burst(&mut commands, &fx, place, Vec3::ZERO, &fx.hot, 4, 20.0, 0.4);
            if hit == Hit::Station {
                cues.write(Cue::Hit(place));
            }
            if hit == Hit::Station && shot.side == Side::Player {
                // Who aims at an enemy may miss. The station has seen worse.
                let fighting = target.0.and_then(|t| ships.get(t).ok()).is_some_and(|(_, _, _, side, ship, _)| !ship.destroyed() && enemies(*side, Side::Player, quarrel));
                match traffic.law.shell(&mut life.0, system.order, fighting) {
                    Some(Offence::Warning) => note(&mut notes, "That was the station. Mind where you shoot."),
                    Some(Offence::Charged { wanted }) => {
                        note(&mut notes, if wanted { "You fired on a station. The wardens want a word, and there is a price on you." } else { "You fired on a station. Out here, nobody writes it down for long." });
                        if wanted { cues.write(Cue::Say(Line::Price)); }
                    }
                    Some(Offence::LostTrust) | None => {}
                }
            }
            continue;
        };
        let (_, ship_at, motion, side, mut ship, pose) = ships.get_mut(who).expect("hit selected from this query");
        let harm = if *side == Side::Player { settings.level.rules().harm } else { 1.0 };
        let soaked = ship.hurt(shot.damage * harm, Some(shot.side));
        cues.write(if soaked { Cue::ShieldHit(place) } else { Cue::Hit(place) });
        if *side == Side::Player {
            cues.write(Cue::Hurt);
        }
        if shot.side == Side::Player {
            match traffic.law.hit(&mut life.0, system.order, *side, target.0 == Some(who)) {
                Some(Offence::LostTrust) => note(&mut notes, "The raiders took you for one of theirs. Not any more."),
                Some(Offence::Warning) => note(&mut notes, "That was a lawful ship. Mind where you shoot."),
                Some(Offence::Charged { wanted }) => {
                    note(&mut notes, if wanted { "You fired on a lawful ship. The wardens want a word, and there is a price on you." } else { "You fired on a lawful ship. Out here, hardly anyone will hear of it." });
                    if wanted { cues.write(Cue::Say(Line::Price)); }
                }
                None => {}
            }
        }
        if soaked {
            let centre = pose.map_or(ship_at.translation, |p| p.previous.translation.lerp(ship_at.translation, t * travel / dt));
            ripple(&mut commands, &ball, &mut blasts, who, ship.radius(), place - centre);
        } else {
            burst(&mut commands, &fx, place, motion.velocity, &fx.hot, 9, 26.0, 0.5);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ties_are_stable_and_cover_beats_a_coplanar_hull() {
        let mut world = World::new();
        let a = Hit::Hull(world.spawn_empty().id());
        let b = Hit::Hull(world.spawn_empty().id());
        for order in [[a, b], [b, a]] {
            let mut first = Impact::default();
            for hit in order { first.consider(Some(0.5), hit); }
            assert_eq!(first.0, Some((0.5, a.min(b))));
            for cover in [Hit::Rock, Hit::Station] {
                first.consider(Some(0.5), cover);
                first.consider(Some(0.5), a);
                assert_eq!(first.0, Some((0.5, cover)));
            }
        }
    }
}
