//! Wrecks, drifting cargo, jettison and the scoop.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn reap(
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
    mut claims: ResMut<Claims>,
    mut next: ResMut<NextState<Screen>>,
    mut cues: MessageWriter<Cue>,
    mut notes: MessageWriter<Note>,
    mut deeds: MessageWriter<Deed>,
) {
    let order = drift.0.systems[life.0.system].order;
    for (e, at, motion, side, ship, mark, ward) in &dead {
        if !ship.destroyed() {
            continue;
        }
        explode(&mut commands, &ball, &mut blasts, at.translation, motion.velocity * 0.4, ship.radius());
        burst(&mut commands, &fx, at.translation, motion.velocity * 0.4, &fx.hot, 70, ship.radius() * 14.0, 1.9);
        cues.write(Cue::Boom(at.translation));
        commands.entity(e).despawn();
        if target.0 == Some(e) {
            target.0 = None;
        }
        let mine = ship.struck_by() == Some(Side::Player);
        let (loss, claim) = life.0.wreck(*side, mine, ship.skill(), order, mark.map(|m| m.job), ward.map(|w| w.job));
        if let Some(claim) = claim { claims.queue(claim); }
        match loss {
            Loss::Player => next.set(Screen::Over),
            Loss::Bounty(bounty) => {
                note(&mut notes, if bounty > 0 { format!("Raider down. {bounty} credits from the wardens.") } else { "Raider down. The wardens do not pay outlaws.".into() });
                deeds.write(Deed::Killed);
            }
            Loss::Hunter => {
                if let Some((_, writ)) = traffic.writ.take_if(|(hunter, _)| *hunter == e) && mine {
                    life.0.writs.defeat(writ);
                    note(&mut notes, "The headhunter is gone. That writ dies with them.");
                }
            }
            Loss::Crime(price) => {
                note(&mut notes, format!("People will remember this. You owe the wardens {price} credits."));
                cues.write(Cue::Say(Line::Price));
            }
            Loss::Shard => note(&mut notes, "The light goes out, and the blades drift apart."),
            Loss::Other => {}
        }
        let n = match side {
            Side::Raider => 1 + traffic.loot_rng.below(3),
            Side::Hauler => 4 + traffic.loot_rng.below(4),
            Side::Smuggler => 2 + traffic.loot_rng.below(3),
            Side::Hunter => 2,
            Side::Shard => 1,
            _ => 0,
        };
        let goods: Vec<_> = {
            // The practice drone carries nothing that needs explaining.
            let side = if traffic.calm { Side::Hunter } else { *side };
            (0..n).map(|_| duty::loot(side, &mut traffic.loot_rng)).collect()
        };
        crates(&mut commands, &models, &mut traffic.loot_rng, at.translation, motion.velocity * 0.08, &goods);
        // Whatever the visitors fly, it does not leave girders behind.
        for i in 0..if side.visitor().is_some() { 0 } else { 8 + ship.radius() as usize / 2 } {
            let rng = &mut traffic.loot_rng;
            let out = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)).normalize_or(Vec3::Y);
            commands.spawn((
                InSystem,
                Scrap(rng.range(25.0, 50.0)),
                Motion { velocity: motion.velocity * 0.3 + out * rng.range(2.0, 15.0), spin: out.cross(Vec3::Y) * rng.range(0.3, 1.8) },
                Plated(1.2),
                WorldAssetRoot(models.scrap[i % 4].clone()),
                Transform { translation: at.translation + out * ship.radius() * 0.5, rotation: Quat::from_scaled_axis(out * 5.0), scale: Vec3::splat(rng.range(0.8, 1.9) * (ship.radius() / 6.0).clamp(0.9, 1.8)) },
            ));
        }
    }
}

/// A piece of a ship, for as long as anyone cares to look.
#[derive(Component)]
pub(super) struct Scrap(f32);

pub(super) fn scraps(time: Res<Time<Simulation>>, mut commands: Commands, mut pieces: Query<(Entity, &mut Transform, &Motion, &mut Scrap)>) {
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
pub(super) fn jettison(mut commands: Commands, models: Res<Models>, mut state: ResMut<Traffic>, player: Query<(&Transform, &Motion), With<Player>>) {
    let Ok((me, motion)) = player.single() else { return };
    for good in std::mem::take(&mut state.jetsam) {
        let kick = Vec3::new(state.loot_rng.range(-1.0, 1.0), state.loot_rng.range(-1.0, 1.0), 0.0) * 8.0;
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
pub(super) fn pods(
    time: Res<Time<Simulation>>,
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
        if gap.length() < 90.0 && life.0.ship.loaded() < life.0.ship.space() {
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
