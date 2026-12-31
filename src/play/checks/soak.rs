//! Random hands at the stick, and one jump after another, through the real flight schedule.

use super::{*, replay::{Outcome, Recorder, first_difference, observe, controls}};
use crate::{career::{SYSTEMS, disk, soak::seeds}, galaxy::Rng};

/// A place and a pilot of its own for every seed. The hold has something to hide, so patrols and hunters have a reason.
fn somewhere(seed: u64) -> App {
    let (mut app, me) = flight();
    let mut rng = Rng::new(seed ^ 0xF117);
    let drift = Galaxy::new(seed, SYSTEMS);
    let mut life = Career::new(seed);
    life.system = rng.below(SYSTEMS);
    life.record.visited.push(life.system);
    life.record.visited.dedup();
    life.record.jumps = 1;
    life.ship.hold[HUSHDUST] = 1 + rng.below(3) as u32;
    life.writs.private = [0, 450][rng.below(2)];
    life.credits = 5_000;
    let near = drift.in_range(life.system, life.ship.range());
    let w = app.world_mut();
    w.resource_mut::<Course>().to = Some(near[rng.below(near.len())]);
    w.insert_resource(Drift(drift));
    w.insert_resource(Life(life));
    let state = fresh_traffic(&w.resource::<Life>().0, w.resource::<Drift>(), false);
    w.insert_resource(state);
    // Company from the first second, close to the station, so that bolts, ships and walls all come into it.
    let start = STATION + Vec3::new(rng.range(-300.0, 300.0), rng.range(-200.0, 200.0), -rng.range(500.0, 1100.0));
    *w.get_mut::<Transform>(me).unwrap() = Transform::from_translation(start).looking_at(STATION, Vec3::Y);
    for side in [Side::Raider, Side::Raider, Side::Hauler, Side::Warden] {
        let at = Transform::from_translation(start + Vec3::new(rng.range(-500.0, 500.0), rng.range(-200.0, 200.0), rng.range(-900.0, 300.0))).looking_at(start, Vec3::Y);
        let mind = if side == Side::Hauler { Mind::Cruise(STATION) } else { Mind::Hunt };
        let ship = spawn_ship(&mut w.commands(), &Models::default(), &Sparks::default(), Pilot::stock(side, rng.unit()), at, at.forward() * 60.0);
        w.commands().entity(ship).insert(mind);
    }
    w.flush();
    app
}

fn sound(app: &mut App, what: &str) {
    let world = app.world_mut();
    let life = &world.resource::<Life>().0;
    disk::encode(life).unwrap_or_else(|e| panic!("{what}: cannot be saved, {e}: {life:?}"));
    for (at, motion, ship) in world.query::<(&Transform, &Motion, &Ship)>().iter(world) {
        assert!(at.is_finite() && motion.velocity.is_finite() && motion.velocity.length() < 1500.0, "{what}: {at:?} {:?}", motion.velocity);
        assert!((0.0..=1.0).contains(&ship.hull_share()) && (0.0..=1.001).contains(&ship.shield_share()) && ship.heat() >= 0.0, "{what}: hull {}, shield {}, heat {}", ship.hull(), ship.shield(), ship.heat());
    }
}

fn wander(seed: u64, hz: usize, ticks: usize, inputs: &[Input]) -> (Vec<Outcome>, serde_json::Value) {
    let what = format!("APEX_SOAK_SEED={seed} at {hz} Hz");
    let mut app = somewhere(seed);
    app.insert_resource(Recorder { playback: Some(inputs.to_vec()), ..default() })
        .add_systems(Tick, (controls.before(Rules), observe.after(Rules)));
    for i in 0..ticks * hz / 60 {
        frame(&mut app, 1.0 / hz as f64);
        if i % hz == 0 { sound(&mut app, &what); }
        if !matches!(*app.world().resource::<NextState<Screen>>(), NextState::Unchanged) { break; }
    }
    let life = serde_json::to_value(&app.world().resource::<Life>().0).unwrap();
    (app.world_mut().remove_resource::<Recorder>().unwrap().outcomes, life)
}

#[test]
fn soak_random_flights_repeat_at_every_frame_rate() {
    const TICKS: usize = 60 * 30;
    let (mut hits, mut down) = (0, 0);
    for seed in seeds(4) {
        let mut rng = Rng::new(seed);
        let mut hand = Input::default();
        let inputs: Vec<_> = (0..TICKS).map(|_| { hand = hand.fidget(&mut rng); hand }).collect();
        let (reference, life) = wander(seed, 60, TICKS, &inputs);
        for hz in [30, 120] {
            let (again, other) = wander(seed, hz, TICKS, &inputs);
            // A jump or a wreck ends some flights early. They have to end on the same tick.
            if let Some(i) = first_difference(&reference, &again) {
                panic!("APEX_SOAK_SEED={seed} at {hz} Hz differs from tick {i} on: {:?} and {:?}", reference.get(i), again.get(i));
            }
            assert_eq!(life, other, "APEX_SOAK_SEED={seed} at {hz} Hz ends with another career");
        }
        let end = reference.last().unwrap();
        let low = reference.iter().map(|o| o.shield).fold(f32::MAX, f32::min);
        hits += usize::from(low < 80.0);
        down += end.raiders;
        println!("seed {seed}: {} ticks, {} shots, shield down to {low:.0}, hull {:.0}, {} raiders, system {}, credits {}", reference.len(), end.fired, end.hull, end.raiders, life["system"], life["credits"]);
    }
    println!("{hits} pilots were hit, {down} raiders shot down");
    // Flights in which nothing happens would prove nothing.
    assert!(hits > 0 || std::env::var_os("APEX_SOAK_SEED").is_some());
}

#[test]
fn soak_one_jump_after_another_leaves_nothing_behind() {
    for seed in seeds(2) {
        let mut app = somewhere(seed);
        let me = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
        let mut rng = Rng::new(seed);
        let mut most = [0; 2];
        for jump in 0..60 {
            let what = format!("APEX_SOAK_SEED={seed}, jump {jump}");
            let w = app.world_mut();
            // Between two jumps the ship is as good as new. This is about what a long career drags along.
            let fresh = Ship::new(Pilot::stock(Side::Player, 1.0).loadout, 1.0);
            *w.get_mut::<Ship>(me).unwrap() = fresh;
            let life = &mut w.resource_mut::<Life>().0;
            life.ship.fuel = life.ship.range();
            let (from, fuel) = (life.system, life.ship.fuel);
            let near = w.resource::<Drift>().0.in_range(from, fuel);
            let to = near[rng.below(near.len())];
            // Far from the station and from everybody, or the drive will not charge.
            *w.get_mut::<Transform>(me).unwrap() = Transform::from_translation(STATION + Vec3::Y * 2500.0);
            w.resource_mut::<Course>().to = Some(to);
            w.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyJ);
            tick(&mut app);
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release_all();
            let mut ticks = 0;
            while app.world().resource::<Life>().0.system == from || app.world().resource::<Course>().leap != Leap::Idle {
                tick(&mut app);
                ticks += 1;
                assert!(ticks < 60 * 20, "{what}: still in {:?}", app.world().resource::<Course>().leap);
            }
            sound(&mut app, &what);
            let w = app.world_mut();
            assert_eq!(w.resource::<Life>().0.system, to, "{what}");
            assert_eq!(w.resource::<Life>().0.record.jumps, jump + 2, "{what}");
            assert_eq!(w.query::<&Shot>().iter(w).count(), 0, "{what}: shots came along");
            let n = w.query::<Entity>().iter(w).count();
            most[usize::from(jump >= 30)] = most[usize::from(jump >= 30)].max(n);
        }
        println!("seed {seed}: at most {} entities after the first 30 jumps, {} after the rest", most[0], most[1]);
        assert!(most[1] <= most[0] + 16, "APEX_SOAK_SEED={seed}: {most:?} entities, they pile up");
    }
}
