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
fn station_stops_a_stray_bolt_without_a_crime_and_leaves_the_lane_open() {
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

/// What the pilot was told since the last look.
fn notes(app: &mut App) -> Vec<String> {
    app.world_mut().resource_mut::<Messages<Note>>().drain().map(|n| n.0).collect()
}

/// Fire into the middle of the station, one bolt per tick, and collect what the pilot reads.
fn shell(app: &mut App, bolts: usize, side: Side) -> Vec<String> {
    let mut read = vec![];
    for _ in 0..bolts {
        let w = app.world_mut();
        let system = w.resource::<Life>().0.system;
        let harbour = w.resource::<Drift>().0.systems[system].harbour();
        let (from, to) = (Vec3::X * 280.0, Vec3::NEG_X * 280.0);
        let wall = from.lerp(to, solid::strike(harbour, from, to).unwrap());
        let shot = bolt(w, STATION + wall + Vec3::X * 5.0, Vec3::NEG_X * SHOT_SPEED, side);
        tick(app);
        assert!(app.world().get::<Shot>(shot).is_none());
        read.extend(notes(app));
    }
    read
}

#[test]
fn firing_on_a_station_is_a_crime_from_the_fifth_bolt_on() {
    for (order, price, wanted) in [(0.9, 400, true), (0.1, 100, false)] {
        let (mut app, _) = flight();
        let w = app.world_mut();
        w.resource_mut::<Traffic>().calm = true;
        w.resource_mut::<Drift>().0.systems[HOME].order = order;
        let mut sound = w.resource_mut::<Messages<Cue>>().get_cursor_current();
        assert_eq!(shell(&mut app, 4, Side::Player), ["That was the station. Mind where you shoot."]);
        assert!(sound.read(app.world().resource::<Messages<Cue>>()).any(|c| matches!(c, Cue::Hit(_))));
        assert_eq!(app.world().resource::<Life>().0.writs.due(), 0);
        let read = shell(&mut app, 6, Side::Player);
        assert!(read.len() == 1 && read[0].starts_with("You fired on a station."), "{read:?}");
        let w = app.world();
        assert_eq!((w.resource::<Life>().0.writs.criminal, w.resource::<Traffic>().law.wanted()), (price, wanted));
    }
}

#[test]
fn a_fight_at_the_door_and_other_peoples_bolts_are_forgiven() {
    let (mut app, _) = flight();
    let w = app.world_mut();
    w.resource_mut::<Traffic>().calm = true;
    w.resource_mut::<Drift>().0.systems[HOME].order = 0.9;
    assert!(shell(&mut app, 10, Side::Raider).is_empty());
    let foe = target(app.world_mut(), Side::Raider, AWAY);
    app.world_mut().resource_mut::<Target>().0 = Some(foe);
    assert!(shell(&mut app, 10, Side::Player).is_empty());
    // A lawful ship in the crosshair is no excuse.
    let friend = target(app.world_mut(), Side::Hauler, AWAY * 2.0);
    app.world_mut().resource_mut::<Target>().0 = Some(friend);
    assert_eq!(shell(&mut app, 5, Side::Player).len(), 2);
    assert_eq!(app.world().resource::<Life>().0.writs.due(), 400);
}

#[test]
fn bolts_into_rocks_never_count() {
    let (mut app, _) = flight();
    let w = app.world_mut();
    w.spawn((Rock::default(), Transform::from_translation(AWAY + Vec3::Z * 10.0))).get_mut::<Rock>().unwrap().radius = 3.0;
    for _ in 0..10 {
        let shot = bolt(app.world_mut(), AWAY, Vec3::Z * SHOT_SPEED, Side::Player);
        tick(&mut app);
        assert!(app.world().get::<Shot>(shot).is_none());
        assert!(notes(&mut app).is_empty());
    }
    assert_eq!(app.world().resource::<Life>().0.writs.due(), 0);
}

/// Touch the station head-on at this speed, sliding without thrust, and read what the pilot is told.
fn ram(app: &mut App, who: Entity, speed: f32) -> Vec<String> {
    let w = app.world_mut();
    w.resource_mut::<Hands>().auto = Some(Stick { drift: true, ..default() });
    let system = w.resource::<Life>().0.system;
    let harbour = w.resource::<Drift>().0.systems[system].harbour();
    let mut at = Vec3::X * 290.0;
    let reach = w.get::<Ship>(who).unwrap().radius() * 0.6;
    let mut out = Vec3::X;
    for _ in 0..200 {
        let (way, gap) = solid::nearest(harbour, at);
        (out, at) = (way, at - way * (gap - reach));
    }
    w.entity_mut(who).insert((Transform::from_translation(STATION + at), Motion { velocity: -out * speed, ..default() }));
    tick(app);
    if let Some(motion) = app.world().get::<Motion>(who) {
        assert!(motion.velocity.dot(out) > 0.0, "thrown back, not through");
    }
    notes(app)
}

#[test]
fn a_hard_crash_reaches_the_hull_and_a_touch_does_not() {
    for (speed, shield, hull) in [(44.9, 80.0 - 44.9 * 0.35, 100.0), (160.0, 52.0, 72.0), (340.0, 20.5, 40.5)] {
        let (mut app, me) = flight();
        app.world_mut().resource_mut::<Traffic>().calm = true;
        let read = ram(&mut app, me, speed);
        let ship = app.world().get::<Ship>(me).unwrap();
        assert!((ship.shield() - shield).abs() < 0.3 && (ship.hull() - hull).abs() < 0.3, "{speed}: {} {}", ship.shield(), ship.hull());
        assert_eq!(read.len(), (speed > 45.0) as usize, "{read:?}");
    }
}

#[test]
fn only_the_pilot_pays_for_dents_and_only_from_the_second_on() {
    for (order, sum) in [(0.9, 150), (0.1, 37)] {
        let (mut app, me) = flight();
        app.world_mut().resource_mut::<Drift>().0.systems[HOME].order = order;
        let other = target(app.world_mut(), Side::Hauler, AWAY);
        assert!(ram(&mut app, other, 100.0).is_empty());
        assert_eq!(ram(&mut app, me, 100.0), ["Mind the paintwork. The next dent goes on your bill."]);
        assert!(ram(&mut app, me, 100.0).is_empty(), "the same crash");
        app.world_mut().resource_mut::<Traffic>().clock += 2.0;
        assert_eq!(ram(&mut app, me, 60.0), [format!("The station bills you {sum} credits for the dent.")]);
        assert_eq!(app.world().resource::<Life>().0.credits, 600 - sum);
        app.world_mut().resource_mut::<Life>().0.credits = 7;
        app.world_mut().resource_mut::<Traffic>().clock += 2.0;
        assert!(ram(&mut app, me, 60.0)[0].contains(&format!("You are {} short", sum - 7)));
        let life = &app.world().resource::<Life>().0;
        assert_eq!((life.credits, life.writs.criminal), (0, sum - 7));
        assert!(!app.world().resource::<Traffic>().law.wanted());
    }
}

#[test]
fn nobody_bills_a_wreck() {
    let (mut app, me) = flight();
    ram(&mut app, me, 60.0);
    let w = app.world_mut();
    w.resource_mut::<Traffic>().clock += 5.0;
    w.get_mut::<Ship>(me).unwrap().damage_hull(80.0);
    let read = ram(&mut app, me, 160.0);
    assert!(app.world().get::<Ship>(me).is_none_or(Ship::destroyed));
    assert!(!read.iter().any(|n| n.contains("bills you")), "{read:?}");
    assert_eq!(app.world().resource::<Life>().0.credits, 600);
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

#[test]
fn only_the_pilot_in_training_shoots_the_practice_drone() {
    let (mut app, me) = flight();
    let w = app.world_mut();
    let mut tutor = Tutor::start();
    tutor.step = Some(4);
    w.insert_resource(tutor);
    // The station sends its wardens by itself. The Muster only comes now and then.
    let guard = target(w, Side::Muster, STATION + Vec3::new(300.0, 200.0, -1500.0));
    w.entity_mut(guard).insert(Mind::Cruise(STATION + Vec3::new(-700.0, 200.0, -2600.0)));
    tick(&mut app);
    let drone = app.world().resource::<Target>().0.expect("a drone to shoot at");
    for _ in 0..30 * 60 { tick(&mut app); }
    let w = app.world_mut();
    assert_eq!(w.query::<&Side>().iter(w).filter(|s| **s == Side::Warden).count(), 2);
    let ship = w.get::<Ship>(drone).expect("somebody shot the drone");
    assert_eq!((ship.struck_by(), ship.shield_share(), ship.hull_share()), (None, 1.0, 1.0));
    assert_eq!(w.query::<&Pod>().iter(w).count(), 0);
    assert!(w.get::<Ship>(me).is_some());
    // After the lessons it is a raider like any other. That also shows that they could have reached it.
    w.insert_resource(Tutor::default());
    for _ in 0..30 * 60 {
        tick(&mut app);
        if app.world().get::<Ship>(drone).is_none() { return; }
    }
    panic!("the wardens leave raiders alone after the lessons");
}
