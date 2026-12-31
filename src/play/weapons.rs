//! Spawn bolts and advance ship recovery on the flight clock.

use super::*;

pub(super) fn tend_ships(time: Res<Time<Simulation>>, mut ships: Query<&mut Ship>) {
    for mut ship in &mut ships {
        ship.recover(time.delta_secs());
    }
}

pub(super) fn guns(
    time: Res<Time<Simulation>>,
    fx: Res<Sparks>,
    target: Res<Target>,
    mut commands: Commands,
    mut ships: Query<(&Transform, &Motion, &Stick, &Side, &mut Ship)>,
    marks: Query<(&Transform, &Motion), With<Ship>>,
    mut cues: MessageWriter<Cue>,
) {
    for (at, motion, stick, side, mut ship) in &mut ships {
        let Some(port) = ship.fire(stick.fire, time.delta_secs()) else { continue };
        let muzzle = at.transform_point(port);
        let mut aim = *at.forward();
        if *side == Side::Player {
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
            Shot { velocity: aim * SHOT_SPEED + motion.velocity, left: 1.5, side: *side, damage: ship.damage() },
            Mesh3d(fx.bolt.clone()),
            MeshMaterial3d(paint.clone()),
            bevy::light::NotShadowCaster,
            Transform::from_translation(muzzle).looking_to(aim, at.up()),
        ));
        cues.write(Cue::Fire(muzzle));
    }
}
