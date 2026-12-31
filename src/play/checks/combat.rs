//! Exercise contact ordering and shared combat rules through the real fixed-step schedule.

use super::*;

fn target(world: &mut World, side: Side, position: Vec3) -> Entity {
    let at = Transform::from_translation(position);
    let id = spawn_ship(&mut world.commands(), &Models::default(), &Sparks::default(), Pilot::stock(side, 0.0), at, Vec3::ZERO);
    world.flush();
    id
}

fn bolt(world: &mut World, from: Vec3, velocity: Vec3, side: Side) -> Entity {
    world.spawn((InSystem, Transform::from_translation(from), Shot { side, left: 1.0, velocity, damage: 9.0 })).id()
}

fn run_ticks(app: &mut App, hz: usize, ticks: usize) {
    for _ in 0..ticks * hz / 60 { frame(app, 1.0 / hz as f64); }
}

const AWAY: Vec3 = Vec3::new(2000.0, 0.0, 0.0);

#[test]
fn the_nearer_of_two_overlapping_hulls_wins_in_either_spawn_order() {
    for hz in [30, 60, 120] {
        for reverse in [false, true] {
            let (mut app, _) = flight();
            let world = app.world_mut();
            let [a, b] = if reverse { [9.0, 13.0] } else { [13.0, 9.0] };
            let first = target(world, Side::Raider, AWAY + Vec3::Z * a);
            let second = target(world, Side::Raider, AWAY + Vec3::Z * b);
            let (near, far) = if reverse { (first, second) } else { (second, first) };
            let shot = bolt(world, AWAY, Vec3::Z * SHOT_SPEED, Side::Player);
            run_ticks(&mut app, hz, 2);
            let w = app.world();
            assert_eq!(w.get::<Ship>(near).unwrap().shield(), 17.0, "{hz} Hz, reverse={reverse}");
            assert_eq!(w.get::<Ship>(far).unwrap().shield(), 26.0);
            assert!(w.get::<Shot>(shot).is_none());
        }
    }
}

#[test]
fn station_stops_a_bolt_without_a_crime_and_leaves_the_lane_open() {
    for hz in [30, 60, 120] {
        let (mut app, _) = flight();
        let world = app.world_mut();
        world.resource_mut::<Drift>().0.systems[HOME].order = 1.0;
        let hidden = target(world, Side::Warden, STATION + Vec3::X * 40.0);
        world.resource_mut::<Target>().0 = Some(hidden);
        let covered = bolt(world, STATION - Vec3::X * 40.0, Vec3::X * SHOT_SPEED, Side::Player);
        let exposed = target(world, Side::Raider, STATION - Vec3::Z * 210.0);
        bolt(world, STATION - Vec3::Z * 290.0, Vec3::Z * SHOT_SPEED, Side::Player);
        run_ticks(&mut app, hz, 6);
        let w = app.world_mut();
        assert_eq!(w.get::<Ship>(hidden).unwrap().shield(), 120.0);
        assert!(w.get::<Shot>(covered).is_none());
        assert_eq!(w.get::<Ship>(exposed).unwrap().shield(), 17.0);
        assert!(!w.resource::<Traffic>().law.wanted());
        assert_eq!(w.resource::<Life>().0.writs.due(), 0);
        assert_eq!(w.query::<&Spark>().iter(w).count(), 4);
    }
}

#[test]
fn moving_hull_and_bolt_must_reach_the_crossing_at_the_same_time() {
    for (z, shield) in [(7.5, 17.0), (0.0, 26.0)] {
        let (mut app, _) = flight();
        let w = app.world_mut();
        let id = target(w, Side::Raider, AWAY - Vec3::X * 10.0 + Vec3::Z * z);
        w.get_mut::<Motion>(id).unwrap().velocity = Vec3::X * 1200.0;
        w.get_mut::<Stick>(id).unwrap().drift = true;
        bolt(w, AWAY, Vec3::Z * SHOT_SPEED, Side::Player);
        tick(&mut app);
        assert_eq!(app.world().get::<Ship>(id).unwrap().shield(), shield);
    }
}

#[test]
fn a_bolt_only_travels_for_its_remaining_lifetime() {
    let (mut app, _) = flight();
    let w = app.world_mut();
    let id = target(w, Side::Raider, AWAY + Vec3::Z * 14.0);
    let shot = bolt(w, AWAY, Vec3::Z * SHOT_SPEED, Side::Player);
    w.get_mut::<Shot>(shot).unwrap().left = 0.005;
    tick(&mut app);
    assert_eq!(app.world().get::<Ship>(id).unwrap().shield(), 26.0);
    assert!(app.world().get::<Shot>(shot).is_none());
}

#[test]
fn rocks_and_ships_compete_on_the_same_segment() {
    for hz in [30, 60, 120] {
        for near_rock in [true, false] {
            let (mut app, _) = flight();
            let w = app.world_mut();
            let z = if near_rock { 13.0 } else { 7.0 };
            let id = target(w, Side::Raider, AWAY + Vec3::Z * z);
            for distance in [14.0, if near_rock { 4.0 } else { 12.0 }] {
                w.spawn((Rock::default(), Transform::from_translation(AWAY + Vec3::Z * distance)))
                    .get_mut::<Rock>().unwrap().radius = 1.0;
            }
            bolt(w, AWAY, Vec3::Z * SHOT_SPEED, Side::Player);
            run_ticks(&mut app, hz, 2);
            let w = app.world_mut();
            let ship = w.get::<Ship>(id).unwrap();
            assert_eq!(ship.shield(), if near_rock { 26.0 } else { 17.0 });
            let sparks: Vec<_> = w.query::<(&Transform, &Spark)>().iter(w).collect();
            assert_eq!(sparks.len(), if near_rock { 4 } else { 0 });
            // Presentation has already moved the sparks since the contact.
            for (at, spark) in sparks {
                let origin = at.translation - spark.velocity * spark.age;
                assert!((origin.z - 3.1).abs() < 0.001, "contact at {origin:?}");
            }
        }
    }
}

#[test]
fn a_friendly_hull_does_not_intercept_a_raiders_bolt() {
    let (mut app, _) = flight();
    let w = app.world_mut();
    let friend = target(w, Side::Raider, AWAY + Vec3::Z * 5.0);
    let enemy = target(w, Side::Warden, AWAY + Vec3::Z * 14.0);
    bolt(w, AWAY, Vec3::Z * SHOT_SPEED, Side::Raider);
    tick(&mut app);
    assert_eq!(app.world().get::<Ship>(friend).unwrap().shield(), 26.0);
    assert_eq!(app.world().get::<Ship>(enemy).unwrap().shield(), 111.0);
}

#[test]
fn equivalent_equipment_keeps_the_same_cadence_heat_motion_and_recovery() {
    for hz in [30, 60, 120] {
        let (mut app, me) = flight();
        let w = app.world_mut();
        let other = target(w, Side::Raider, AWAY);
        w.entity_mut(other).insert(SALTWING);
        w.get_mut::<Ship>(other).unwrap().ready_lance(0.0);
        for id in [me, other] {
            let mut ship = w.get_mut::<Ship>(id).unwrap();
            let shield = ship.shield();
            assert!(!ship.hurt(shield + 10.0, None));
            assert_eq!(ship.hull(), if id == me { 90.0 } else { 42.0 });
        }
        run_ticks(&mut app, hz, 60);
        let w = app.world_mut();
        w.resource_mut::<Hands>().throttle = 1.0;
        w.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ControlLeft);
        w.entity_mut(other).insert(Stick { fire: true, throttle: 1.0, ..default() });
        run_ticks(&mut app, hz, 6);
        for id in [me, other] {
            let s = app.world().get::<Ship>(id).unwrap();
            assert_eq!(s.fired(), 1);
            assert!((s.cooldown() - (0.11 - 5.0 / 60.0)).abs() < 0.00001);
        }
        run_ticks(&mut app, hz, 2);
        for id in [me, other] { assert_eq!(app.world().get::<Ship>(id).unwrap().fired(), 2); }
        run_ticks(&mut app, hz, 112);
        for id in [me, other] {
            let s = app.world().get::<Ship>(id).unwrap();
            assert_eq!(s.fired(), 19);
            assert!((s.heat() - 0.168).abs() < 0.001);
            assert_eq!(s.shield(), 0.0);
            assert!((app.world().get::<Motion>(id).unwrap().velocity.length() - 160.0).abs() < 0.01);
            let mut ship = app.world_mut().get_mut::<Ship>(id).unwrap();
            ship.ready_lance(0.99);
        }
        run_ticks(&mut app, hz, 120);
        for id in [me, other] {
            let s = app.world().get::<Ship>(id).unwrap();
            assert!(s.jammed());
            assert_eq!(s.fired(), 20);
            assert!((s.shield_share() - 0.1).abs() < 0.001);
        }
        run_ticks(&mut app, hz, 72);
        for id in [me, other] {
            let s = app.world().get::<Ship>(id).unwrap();
            assert!(!s.jammed());
            assert_eq!(s.fired(), 21, "no banked shots after cooling at {hz} Hz");
            let mut ship = app.world_mut().get_mut::<Ship>(id).unwrap();
            for _ in 0..600 { ship.recover(1.0 / 60.0); }
            assert_eq!(ship.heat(), 0.0);
            assert_eq!(ship.shield_share(), 1.0);
            assert_eq!(ship.hull(), if id == me { 90.0 } else { 42.0 });
        }
    }
}

#[test]
fn difficulty_scales_only_incoming_player_damage() {
    use crate::settings::Level;
    for level in Level::ALL {
        let (mut app, me) = flight();
        let w = app.world_mut();
        w.resource_mut::<Settings>().level = level;
        let here = w.get::<Transform>(me).unwrap().translation;
        let other = target(w, Side::Raider, AWAY + Vec3::Z * 10.0);
        bolt(w, here - Vec3::Z * 10.0, Vec3::Z * SHOT_SPEED, Side::Raider);
        bolt(w, AWAY, Vec3::Z * SHOT_SPEED, Side::Player);
        tick(&mut app);
        let w = app.world();
        assert_eq!(w.get::<Ship>(me).unwrap().shield(), 80.0 - 9.0 * level.rules().harm);
        assert_eq!(w.get::<Ship>(other).unwrap().shield(), 17.0);
    }
}

#[test]
fn only_the_hunter_carrying_the_writ_can_clear_it() {
    let (mut app, _) = flight();
    let w = app.world_mut();
    w.resource_mut::<Life>().0.writs = crate::career::Writs { criminal: 750, private: 425, legacy: 200 };
    w.resource_mut::<Traffic>().hunter_in = 0.0;
    tick(&mut app);
    let w = app.world_mut();
    let hunter = w.resource::<Traffic>().writ.as_ref().unwrap().0;
    w.resource_mut::<Life>().0.writs.private += 25;
    let other = target(w, Side::Hunter, AWAY);
    w.get_mut::<Ship>(other).unwrap().hurt(10_000.0, Some(Side::Player));
    tick(&mut app);
    let w = app.world_mut();
    assert!(w.resource::<Traffic>().quarrel().writ);
    assert_eq!(w.resource::<Life>().0.writs.bounty(), 650);
    w.get_mut::<Ship>(hunter).unwrap().hurt(10_000.0, Some(Side::Player));
    tick(&mut app);
    let w = app.world();
    assert!(!w.resource::<Traffic>().quarrel().writ);
    assert_eq!(w.resource::<Life>().0.writs, crate::career::Writs { criminal: 750, private: 25, legacy: 0 });
}
