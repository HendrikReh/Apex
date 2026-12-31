//! Run the actual flight schedule with synthetic controls and empty asset handles.

mod combat;
mod replay;
mod soak;

use super::*;
use crate::{
    dev::Run,
    galaxy::HOME,
    market::HUSHDUST,
    tutor::{Tutor, TutorPlugin},
    ui::{Do, Front, Sheet},
};
use bevy::window::{CursorMoved, WindowCloseRequested, WindowFocused};

fn flight() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((bevy::state::app::StatesPlugin, GameplayPlugin, TutorPlugin))
        .insert_resource(State::new(Screen::Flight))
        .insert_resource(Run::Scenario(1984))
        .insert_resource(Drift(Galaxy::new(1984, crate::career::SYSTEMS)))
        .insert_resource(Life(Career::new(1984)))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<Time>()
        .init_resource::<Time<Real>>()
        .init_resource::<Time<Virtual>>()
        .init_resource::<Pad>()
        .init_resource::<Settings>()
        .init_resource::<Models>()
        .init_resource::<Sparks>()
        .init_resource::<Ball>()
        .init_resource::<Assets<Blast>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_message::<WindowFocused>()
        .add_message::<WindowCloseRequested>()
        .add_message::<CursorMoved>()
        .add_message::<Arrive>();
    app.add_systems(Update, crate::scene::clear_system.after(FlightStep));
    let world = app.world_mut();
    world.resource_mut::<Models>().cargo = vec![default(); GOODS.len()];
    world.spawn((MainCamera, Transform::default(), Projection::default()));
    let at = Transform::from_translation(STATION + Vec3::NEG_Z * 1000.0);
    let me = spawn_ship(&mut world.commands(), &Models::default(), &Sparks::default(), Pilot::stock(Side::Player, 1.0), at, Vec3::ZERO);
    world.flush();
    world.entity_mut(me).insert(Player);
    (app, me)
}

fn tick(app: &mut App) {
    frame(app, 1.0 / 60.0);
}

#[test]
fn overlay_owns_open_held_and_close_frames() {
    use KeyCode::*;
    for key in [KeyC, KeyG, KeyB, KeyK, ControlLeft] {
        let (mut app, me) = flight();
        let world = app.world_mut();
        let by = world.spawn((Side::Warden, Transform::default())).id();
        world.resource_mut::<Traffic>().check = Check::Aboard { by, left: 3.0 };
        world.resource_mut::<Drift>().0.systems[HOME].order = 0.6;
        world.insert_resource(Tutor::start());
        let mut life = world.resource_mut::<Life>();
        life.0.credits = 5000;
        life.0.fit(Fitting::Pilot).unwrap();
        life.0.ship.hold[HUSHDUST] = 2;
        let credits = life.0.credits;
        for (request, sheet) in [(Some(Do::Open(Sheet::Pause)), Sheet::Pause), (None, Sheet::Pause), (Some(Do::Close), Sheet::None)] {
            if let Some(action) = request {
                app.world_mut().write_message(action);
            }
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
            tick(&mut app);
            let world = app.world();
            assert_eq!(world.resource::<Front>().sheet, sheet);
            assert_eq!(world.resource::<Traffic>().clock, 0.0);
            assert_eq!(world.resource::<Traffic>().check, Check::Aboard { by, left: 3.0 });
            assert_eq!(world.resource::<Life>().0.credits, credits);
            assert_eq!(world.resource::<Life>().0.ship.loaded(), 2);
            assert_eq!(world.resource::<Tutor>().step, Some(0));
            assert!(!world.resource::<Hands>().hired);
            assert_eq!(world.get::<Ship>(me).unwrap().heat(), 0.0);
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
        }
        tick(&mut app);
        let world = app.world();
        assert!(world.resource::<Traffic>().clock > 0.0);
        assert!(matches!(world.resource::<Traffic>().check, Check::Aboard { .. }));
        assert_eq!(world.resource::<Life>().0.ship.loaded(), 2);
        assert_eq!(world.resource::<Tutor>().step, Some(0));
        assert!(!world.resource::<Hands>().hired);
        assert_eq!(world.get::<Ship>(me).unwrap().heat(), 0.0);
    }
}

#[test]
fn losing_focus_or_the_pad_stops_the_current_frame() {
    for unplug in [true, false] {
        let (mut app, me) = flight();
        app.world_mut().resource_mut::<Pad>().here = true;
        tick(&mut app);
        let world = app.world_mut();
        let clock = world.resource::<Traffic>().clock;
        if unplug {
            world.resource_mut::<Pad>().here = false;
        } else {
            world.write_message(WindowFocused { window: Entity::PLACEHOLDER, focused: false });
        }
        world.resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        tick(&mut app);
        assert_eq!(app.world().resource::<Front>().sheet, Sheet::Pause);
        assert_eq!(app.world().resource::<Traffic>().clock, clock);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Escape);
        tick(&mut app);
        assert_eq!(app.world().resource::<Front>().sheet, Sheet::None);
        tick(&mut app);
        assert_eq!(app.world().get::<Ship>(me).unwrap().heat(), 0.0);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(MouseButton::Left);
        tick(&mut app);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        tick(&mut app);
        assert!(app.world().get::<Ship>(me).unwrap().heat() > 0.0);
    }
}

#[test]
fn cancel_or_refuse_before_departure_costs_nothing() {
    for cancel in [true, false] {
        let (mut app, _) = flight();
        let world = app.world_mut();
        let to = world.resource::<Drift>().0.in_range(HOME, 7.0)[0];
        let by = world.spawn((Side::Warden, Transform::from_translation(STATION))).id();
        world.resource_mut::<Traffic>().check = Check::Hailed { by, left: 3.0 };
        world.resource_mut::<Course>().to = Some(to);
        world.resource_mut::<Course>().leap = Leap::Charging(JUMP_CHARGE);
        if cancel {
            world.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyJ);
        } else {
            world.resource_mut::<Life>().0.ship.fuel = 0.0;
        }
        let fuel = world.resource::<Life>().0.ship.fuel;
        tick(&mut app);
        let life = &app.world().resource::<Life>().0;
        assert_eq!((life.ship.fuel, life.record.jumps, life.writs.due(), life.system), (fuel, 0, 0, HOME));
        assert_eq!(app.world().resource::<Course>().leap, Leap::Idle);
    }
}

#[test]
fn departure_settles_once_and_a_last_shot_cannot_finish_a_destination_job() {
    use crate::work::{Job, Task};
    for aboard in [false, true] {
        let (mut app, me) = flight();
        let world = app.world_mut();
        let here = world.get::<Transform>(me).unwrap().translation;
        let to = world.resource::<Drift>().0.in_range(HOME, 7.0)[0];
        world.resource_mut::<Drift>().0.systems[HOME].order = if aboard { 0.9 } else { 0.0 };
        world.resource_mut::<Drift>().0.systems[to].order = if aboard { 0.0 } else { 0.9 };
        let by = world.spawn((InSystem, Side::Warden, Transform::from_translation(here + Vec3::X * 500.0))).id();
        world.resource_mut::<Traffic>().check = if aboard { Check::Aboard { by, left: 4.0 } } else { Check::Hailed { by, left: 5.0 } };
        let expected = if aboard { 500 } else { 75 };
        let job = Job { id: crate::work::JobId(8), task: Task::Sink { system: crate::galaxy::SystemId(to), left: 1, of: 1 }, pay: 900, by: 20.0 };
        world.resource_mut::<Life>().0.jobs.push(job.clone());
        let fuel = world.resource::<Life>().0.ship.fuel;
        let cost = world.resource::<Drift>().0.distance(HOME, to);
        let credits = world.resource::<Life>().0.credits;
        let at = Transform::from_translation(here + Vec3::NEG_Z * 100.0);
        let ship = spawn_ship(&mut world.commands(), &Models::default(), &Sparks::default(), Pilot::stock(Side::Hauler, 1.0), at, Vec3::ZERO);
        world.flush();
        world.get_mut::<Ship>(ship).unwrap().hurt(319.0, None);
        world.resource_mut::<Target>().0 = Some(ship);
        world.resource_mut::<Course>().to = Some(to);
        world.resource_mut::<Course>().leap = Leap::Charging(JUMP_CHARGE);
        world.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ControlLeft);
        world.spawn((InSystem, Transform::from_translation(here + Vec3::Z * 80.0),
            Shot { side: Side::Raider, left: 1.0, velocity: Vec3::NEG_Z * SHOT_SPEED, damage: 200.0 }));
        tick(&mut app);
        let world = app.world_mut();
        assert_eq!(world.query::<&Shot>().iter(world).count(), 2);
        assert!(matches!(world.resource::<Course>().leap, Leap::Tunnel(..)));
        assert_eq!(world.resource::<Life>().0.writs.due(), expected);
        assert_eq!(world.resource::<Life>().0.system, HOME);
        assert_eq!(world.resource::<Life>().0.ship.fuel, fuel);
        let clock = world.resource::<Traffic>().clock;
        world.resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::ControlLeft);
        world.write_message(Do::Open(Sheet::Pause));
        tick(&mut app);
        app.world_mut().write_message(Do::Close);
        tick(&mut app);
        assert!(matches!(app.world().resource::<Course>().leap, Leap::Tunnel(0.0, _)));
        for _ in 0..170 {
            tick(&mut app);
            let world = app.world();
            let life = &world.resource::<Life>().0;
            assert_eq!(life.writs.due(), expected);
            assert_eq!(life.credits, credits);
            assert_eq!(life.jobs.as_slice(), std::slice::from_ref(&job));
            assert_eq!(world.get::<Ship>(me).unwrap().shield(), 80.0);
            if life.system == HOME {
                assert_eq!(life.ship.fuel, fuel);
                assert_eq!(world.resource::<Traffic>().clock, clock);
                assert_eq!(world.get::<Ship>(ship).unwrap().hull(), 1.0);
            } else {
                assert_eq!(life.system, to);
                assert_eq!(life.record.jumps, 1);
                assert_eq!(life.ship.fuel, fuel - cost);
                assert!(world.get_entity(ship).is_err() && world.get_entity(by).is_err());
                assert!(world.resource::<Target>().0.is_none());
            }
        }
        let world = app.world_mut();
        assert_eq!(world.resource::<Life>().0.system, to);
        assert_eq!(world.resource::<Course>().leap, Leap::Idle);
        assert_eq!(world.query::<&Shot>().iter(world).count(), 0);
        assert_eq!(world.resource::<Messages<Arrive>>().len(), 1);
        assert_eq!(world.resource::<Messages<Deed>>().iter_current_update_messages().filter(|d| **d == Deed::Jumped).count(), 1);
    }
}

fn frame(app: &mut App, seconds: f64) {
    let world = app.world_mut();
    let delta = std::time::Duration::from_secs_f64(seconds);
    world.resource_mut::<Time>().advance_by(delta);
    world.resource_mut::<Time<Real>>().advance_by(delta);
    world.run_schedule(Update);
    world.resource_mut::<ButtonInput<KeyCode>>().clear();
    world.resource_mut::<ButtonInput<MouseButton>>().clear();
}

#[test]
fn balance_reference() {
    for hz in [30, 60, 120] {
        let (mut app, me) = flight();
        let world = app.world_mut();
        world.resource_mut::<Traffic>().calm = true;
        world.resource_mut::<Hands>().throttle = 1.0;
        world.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ControlLeft);
        assert!(!world.get_mut::<Ship>(me).unwrap().hurt(90.0, None));
        let ship = world.get::<Ship>(me).unwrap();
        assert_eq!((ship.shield(), ship.hull(), ship.damage()), (0.0, 90.0, 9.0));
        for _ in 0..hz { frame(&mut app, 1.0 / hz as f64); }
        let speed = app.world().get::<Motion>(me).unwrap().velocity.length();
        assert!((speed - 95.0).abs() < 0.01);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ArrowLeft);
        for _ in 0..hz { frame(&mut app, 1.0 / hz as f64); }
        let yaw = app.world().get::<Transform>(me).unwrap().rotation.to_scaled_axis().y;
        let ship = app.world().get::<Ship>(me).unwrap();
        assert!((yaw - 0.60713).abs() < 0.001);
        assert_eq!(ship.fired(), 19);
        assert!((ship.heat() - 0.168).abs() < 0.001);
        println!("balance {hz}Hz speed {speed:.3} yaw {yaw:.5} shots {} heat {:.5}", ship.fired(), ship.heat());
        for _ in 0..3*hz { frame(&mut app, 1.0 / hz as f64); }
        let shield = app.world().get::<Ship>(me).unwrap().shield();
        println!("balance {hz}Hz shield {shield:.5}");
        assert_eq!(app.world().resource::<clock::Clock>().ticks, 300);
        assert!((shield - 8.0).abs() < 0.001);
    }
    for (speed, outcome) in [(45.0, Berth::Clamped), (45.01, Berth::TooFast)] {
        assert_eq!(flight::berth(Vec3::NEG_Z * 160.0, Vec3::Z, Vec3::Z * speed), outcome);
    }
    for (seed, expected) in [(0, 595), (37, 623), (1984, 597)] {
        let galaxy = Galaxy::new(seed, crate::career::SYSTEMS);
        let mut c = Career::new(seed);
        let paid = c.buy(&galaxy, 1).unwrap();
        let to = galaxy.in_range(HOME, c.ship.range())[0];
        c.jump(c.can_jump(&galaxy, to).unwrap());
        let sold = c.sell(&galaxy, 1).unwrap();
        println!("balance seed {seed} to {to} paid {paid} sold {sold} balance {} rank {}", c.credits, c.rank());
        assert_eq!(c.record.profit, sold - paid);
        assert_eq!((to, c.credits, c.rank()), (1, expected, "Unlisted"));
        c.record.profit = 375_000;
        assert!(c.may_retire());
    }
}

#[test]
fn permissions_and_paused_charge() {
    use clock::Phase;
    for (phase, helm, runs) in [
        (Phase::Title, false, false), (Phase::Docked, false, false), (Phase::Active, true, true),
        (Phase::Charging, true, true), (Phase::Transit, false, true), (Phase::Terminal, false, false),
    ] {
        assert_eq!(phase.helm(), helm);
        assert_eq!(phase.runs(false, false), runs);
        assert!(!phase.runs(true, false) && !phase.runs(false, true));
        assert_eq!(phase.permits(Do::Launch), phase == Phase::Docked);
        assert_eq!(phase.permits(Do::Lessons), phase == Phase::Title);
        assert_eq!(phase.permits(Do::Open(Sheet::Chart)), helm || phase == Phase::Docked);
    }
    let (mut app, _) = flight();
    app.world_mut().resource_mut::<Course>().leap = Leap::Charging(2.0);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyJ);
    frame(&mut app, 1.0 / 120.0);
    for action in [Do::Open(Sheet::Pause), Do::Close] {
        app.world_mut().write_message(action);
        frame(&mut app, 1.0 / 30.0);
        assert_eq!(app.world().resource::<Course>().leap, Leap::Charging(2.0));
    }
    tick(&mut app);
    assert!(matches!(app.world().resource::<Course>().leap, Leap::Charging(t) if t > 2.0));
}

#[test]
fn cold_gun_and_five_tick_limit_after_a_stall() {
    let (mut app, me) = flight();
    frame(&mut app, 0.2);
    assert_eq!(app.world().resource::<clock::Clock>().ticks, 5);
    assert_eq!(app.world().resource::<clock::Clock>().discarded, 7);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyV);
    frame(&mut app, 4.0);
    assert_eq!(app.world().resource::<clock::Clock>().ticks, 5);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ControlLeft);
    frame(&mut app, 0.08);
    assert_eq!(app.world().get::<Ship>(me).unwrap().fired(), 1);
    assert!(!app.world().resource::<Hands>().cockpit);
}

#[test]
fn one_tap_across_zero_and_multiple_ticks() {
    let (mut app, me) = flight();
    for key in [KeyCode::KeyV, KeyCode::ControlLeft] {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
    }
    frame(&mut app, 1.0 / 120.0);
    assert_eq!(app.world().resource::<clock::Clock>().ticks, 0);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release_all();
    frame(&mut app, 1.0 / 30.0);
    assert!(app.world().resource::<Hands>().cockpit);
    assert_eq!(app.world().resource::<clock::Clock>().ticks, 2);
    assert_eq!(app.world().get::<Ship>(me).unwrap().fired(), 1);
}

#[test]
fn a_bribe_never_also_buys_a_crate() {
    let (mut app, me) = flight();
    let w = app.world_mut();
    let at = *w.get::<Transform>(me).unwrap();
    let by = w.spawn((Side::Warden, at)).id();
    w.spawn((Side::Smuggler, at));
    w.resource_mut::<Traffic>().check = Check::Aboard { by, left: 3.0 };
    w.resource_mut::<Drift>().0.systems[HOME].order = 0.6;
    w.resource_mut::<Life>().0.credits = 5000;
    w.resource_mut::<Life>().0.ship.hold[HUSHDUST] = 2;
    w.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyG);
    frame(&mut app, 1.0 / 30.0);
    assert_eq!(app.world().resource::<Traffic>().check, Check::Done);
    assert_eq!(app.world().resource::<Traffic>().stock, 3);
    assert_eq!(app.world().resource::<Messages<input::Outcome>>().len(), 1);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::KeyG);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyG);
    frame(&mut app, 1.0 / 30.0);
    assert_eq!(app.world().resource::<Traffic>().stock, 2);
    assert_eq!(app.world().resource::<Messages<input::Outcome>>().len(), 2);
}

#[test]
fn interpolation_never_changes_the_next_physics_pose() {
    let (mut app, me) = flight();
    app.world_mut().resource_mut::<Hands>().throttle = 1.0;
    let before = app.world().get::<Transform>(me).unwrap().translation;
    frame(&mut app, 0.025);
    let after = app.world().get::<Transform>(me).unwrap().translation;
    assert_ne!(before, after);
    app.world_mut().run_schedule(PostUpdate);
    let rendered = app.world().get::<Transform>(me).unwrap().translation;
    assert!(rendered.distance(before.lerp(after, 0.5)) < 0.0001);
    app.world_mut().run_schedule(First);
    assert_eq!(app.world().get::<Transform>(me).unwrap().translation, after);
}

#[test]
fn docking_alone_transfers_the_live_hull_once() {
    let (mut app, me) = flight();
    app.world_mut().get_mut::<Ship>(me).unwrap().hurt(105.0, None);
    frame(&mut app, 1.0 / 30.0);
    assert_eq!(app.world().resource::<Life>().0.ship.stored_hull(), 1.0);
    let at = Transform::from_translation(STATION - Vec3::Z * 150.0).looking_at(STATION, Vec3::Y);
    app.world_mut().entity_mut(me).insert(at);
    frame(&mut app, 1.0 / 30.0);
    let life = &app.world().resource::<Life>().0;
    assert_eq!((life.ship.stored_hull(), life.record.berths), (0.75, 1));
    let relaunched = Ship::new(Loadout::Owned(&life.ship), 1.0);
    assert_eq!(relaunched.hull_share(), 0.75);
    assert_eq!(relaunched.shield_share(), 1.0);
}

#[test]
fn features_share_one_ordered_tick() {
    #[derive(Resource, Default)]
    struct Trace(Vec<Step>);

    let (mut app, _) = flight();
    assert!(app.is_plugin_added::<helm::FlightPlugin>());
    assert!(app.is_plugin_added::<docking::DockingPlugin>());
    assert!(app.is_plugin_added::<encounters::EncounterPlugin>());
    assert!(app.is_plugin_added::<trading::TradingPlugin>());
    assert!(app.is_plugin_added::<crate::ui::ControlsPlugin>());
    app.init_resource::<Trace>();
    use Step::*;
    let expected = [Helm, Visitors, Move, Salvage, Traffic, Boarding, Deal, Demand, Dock, Jump, Arrival, Camera];
    for step in expected.into_iter().rev() {
        app.add_systems(Tick, (move |mut trace: ResMut<Trace>| trace.0.push(step)).in_set(step));
    }
    tick(&mut app);
    assert_eq!(app.world().resource::<Trace>().0, expected);
}

#[test]
fn compatibility_a_role_can_fly_a_different_design() {
    let (mut app, _) = flight();
    let w = app.world_mut();
    let pilot = Pilot { side: Side::Warden, loadout: Loadout::Stock(crate::ships::ShipId::Burr), skill: 0.5 };
    let other = spawn_ship(&mut w.commands(), &Models::default(), &Sparks::default(), pilot, Transform::default(), Vec3::ZERO);
    w.flush();
    assert_eq!(w.get::<Side>(other), Some(&Side::Warden));
    assert_eq!(w.get::<Handling>(other).unwrap().speed, 150.0);
    let ship = w.get::<Ship>(other).unwrap();
    assert_eq!((ship.radius(), ship.hull(), ship.shield(), ship.damage()), (4.4, 52.0, 41.0, 6.5));
}
