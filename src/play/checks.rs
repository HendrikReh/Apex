//! Run the actual flight schedule with synthetic controls and empty asset handles.

use super::*;
use crate::{
    dev::Run,
    galaxy::HOME,
    market::HUSHDUST,
    tutor::{Tutor, TutorPlugin},
    ui::{self, Do, Front, Sheet},
};
use bevy::window::{CursorMoved, WindowCloseRequested, WindowFocused};

fn flight() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((bevy::state::app::StatesPlugin, PlayPlugin, duty::DutyPlugin, TutorPlugin))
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
    ui::controls(&mut app);
    app.add_systems(Update, crate::scene::clear_system.after(FlightStep));
    let world = app.world_mut();
    world.resource_mut::<Models>().cargo = vec![default(); GOODS.len()];
    world.spawn((MainCamera, Transform::default(), Projection::default()));
    let at = Transform::from_translation(STATION + Vec3::NEG_Z * 1000.0);
    let me = spawn_ship(&mut world.commands(), &Models::default(), &Sparks::default(), Side::Player, at, Vec3::ZERO, None, 1.0);
    world.flush();
    world.entity_mut(me).insert((Player, Reload::default()));
    (app, me)
}

fn tick(app: &mut App) {
    // Use a nonzero delta even on the first frame of a pause.
    let world = app.world_mut();
    world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
    world.run_schedule(Update);
    world.resource_mut::<ButtonInput<KeyCode>>().clear();
    world.resource_mut::<ButtonInput<MouseButton>>().clear();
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
        life.0.hold[HUSHDUST] = 2;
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
            assert_eq!(world.resource::<Life>().0.loaded(), 2);
            assert_eq!(world.resource::<Tutor>().step, Some(0));
            assert!(!world.resource::<Hands>().hired);
            assert_eq!(world.get::<Ship>(me).unwrap().heat, 0.0);
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
        }
        tick(&mut app);
        let world = app.world();
        assert!(world.resource::<Traffic>().clock > 0.0);
        assert!(matches!(world.resource::<Traffic>().check, Check::Aboard { .. }));
        assert_eq!(world.resource::<Life>().0.loaded(), 2);
        assert_eq!(world.resource::<Tutor>().step, Some(0));
        assert!(!world.resource::<Hands>().hired);
        assert_eq!(world.get::<Ship>(me).unwrap().heat, 0.0);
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
        assert_eq!(app.world().get::<Ship>(me).unwrap().heat, 0.0);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(MouseButton::Left);
        tick(&mut app);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        tick(&mut app);
        assert!(app.world().get::<Ship>(me).unwrap().heat > 0.0);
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
            world.resource_mut::<Life>().0.fuel = 0.0;
        }
        let fuel = world.resource::<Life>().0.fuel;
        tick(&mut app);
        let life = &app.world().resource::<Life>().0;
        assert_eq!((life.fuel, life.record.jumps, life.price, life.system), (fuel, 0, 0, HOME));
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
        let job = Job { id: 8, task: Task::Sink { system: to, left: 1, of: 1 }, pay: 900, by: 20.0 };
        world.resource_mut::<Life>().0.jobs.push(job.clone());
        let fuel = world.resource::<Life>().0.fuel;
        let cost = world.resource::<Drift>().0.distance(HOME, to);
        let credits = world.resource::<Life>().0.credits;
        let at = Transform::from_translation(here + Vec3::NEG_Z * 100.0);
        let ship = spawn_ship(&mut world.commands(), &Models::default(), &Sparks::default(), Side::Hauler, at, Vec3::ZERO, None, 1.0);
        world.flush();
        world.get_mut::<Ship>(ship).unwrap().shield = 0.0;
        world.get_mut::<Ship>(ship).unwrap().hull = 1.0;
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
        assert_eq!(world.resource::<Life>().0.price, expected);
        assert_eq!(world.resource::<Life>().0.system, HOME);
        assert_eq!(world.resource::<Life>().0.fuel, fuel);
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
            assert_eq!(life.price, expected);
            assert_eq!(life.credits, credits);
            assert_eq!(life.jobs.as_slice(), std::slice::from_ref(&job));
            assert_eq!(world.get::<Ship>(me).unwrap().shield, 80.0);
            if life.system == HOME {
                assert_eq!(life.fuel, fuel);
                assert_eq!(world.resource::<Traffic>().clock, clock);
                assert_eq!(world.get::<Ship>(ship).unwrap().hull, 1.0);
            } else {
                assert_eq!(life.system, to);
                assert_eq!(life.record.jumps, 1);
                assert_eq!(life.fuel, fuel - cost);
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
