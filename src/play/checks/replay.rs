//! Same-build replay through real flight systems and the station's action handler.

use super::*;
use crate::career::station::Order;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone, Copy)]
struct Streams {
    traffic: u64,
    patrol: u64,
    loot: u64,
}

fn streams(state: &Traffic) -> Streams {
    Streams { traffic: state.rng.state(), patrol: state.patrol_rng.state(), loot: state.loot_rng.state() }
}

#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
pub(super) struct Outcome {
    position: Vec3,
    velocity: Vec3,
    rotation: Quat,
    pub(super) shield: f32,
    pub(super) hull: f32,
    heat: f32,
    pub(super) fired: usize,
    pub(super) raiders: u32,
    berths: u32,
    credits: i64,
    cargo: u32,
    streams: Streams,
}

#[derive(Resource, Default)]
pub(super) struct Recorder {
    pub(super) playback: Option<Vec<Input>>,
    pub(super) inputs: Vec<Input>,
    pub(super) outcomes: Vec<Outcome>,
}

#[derive(Serialize, Deserialize)]
struct Recording {
    seed: u64,
    settings: Settings,
    initial: Streams,
    inputs: Vec<Input>,
    outcomes: Vec<Outcome>,
    buy: (usize, u32),
    checkpoint: serde_json::Value,
}

pub(super) fn controls(mut input: ResMut<Input>, mut tape: ResMut<Recorder>) {
    if let Some(recorded) = &tape.playback {
        *input = recorded.get(tape.inputs.len()).copied().unwrap_or_default();
    }
    tape.inputs.push(*input);
}

pub(super) fn observe(mut tape: ResMut<Recorder>, player: Single<(&Transform, &Motion, &Ship), With<Player>>, life: Res<Life>, traffic: Res<Traffic>) {
    let (at, motion, ship) = *player;
    tape.outcomes.push(Outcome {
        position: at.translation, velocity: motion.velocity, rotation: at.rotation,
        shield: ship.shield(), hull: ship.hull(), heat: ship.heat(), fired: ship.fired(),
        raiders: life.0.record.raiders, berths: life.0.record.berths, credits: life.0.credits,
        cargo: life.0.ship.loaded(), streams: streams(&traffic),
    });
}

fn run(hz: usize, source: Option<&Recording>) -> Recording {
    let seed = source.map_or(1984, |r| r.seed);
    let settings = source.map(|r| r.settings.clone()).unwrap_or_default();
    let (mut app, me) = flight();
    app.insert_resource(settings.clone())
        .insert_resource(Recorder { playback: source.map(|r| r.inputs.clone()), ..default() })
        .add_systems(Tick, (controls.before(Rules), observe.after(Rules)));
    let w = app.world_mut();
    w.insert_resource(Life(Career::new(seed)));
    w.insert_resource(Drift(Galaxy::new(seed, crate::career::SYSTEMS)));
    let state = fresh_traffic(&w.resource::<Life>().0, w.resource::<Drift>(), true);
    let initial = streams(&state);
    w.insert_resource(state);
    let start = Transform::from_translation(STATION + Vec3::NEG_Z * 360.0).looking_at(STATION, Vec3::Y);
    w.entity_mut(me).insert((start, Motion { velocity: Vec3::Z * 32.0, ..default() }));
    w.resource_mut::<Hands>().throttle = 0.2;
    let at = Transform::from_translation(start.translation + Vec3::Z * 120.0);
    let foe = spawn_ship(&mut w.commands(), &Models::default(), &Sparks::default(), Pilot::stock(Side::Raider, 0.0), at, Vec3::ZERO);
    w.flush();
    w.entity_mut(foe).remove::<Mind>();
    if source.is_none() {
        let mut keys = w.resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyT);
        keys.press(KeyCode::ControlLeft);
    }
    for i in 0..8 * hz {
        if i == 2 * hz { app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release_all(); }
        frame(&mut app, 1.0 / hz as f64);
        if matches!(*app.world().resource::<NextState<Screen>>(), NextState::Pending(Screen::Docked)) { break; }
    }
    let w = app.world_mut();
    let tape = w.remove_resource::<Recorder>().unwrap();
    if let Some(reference) = source
        && let Some(i) = first_difference(&reference.outcomes, &tape.outcomes)
    {
        panic!("seed {seed} at {hz}Hz first divergence tick {}: {:?} vs {:?}", i + 1, reference.outcomes.get(i), tape.outcomes.get(i));
    }
    let buy = source.map_or((1, 1), |r| r.buy);
    assert_eq!(w.resource::<Life>().0.record.berths, 1, "seed {seed} at {hz}Hz");
    assert_eq!(w.resource::<Life>().0.record.raiders, 1);
    let credits = w.resource::<Life>().0.credits;
    w.insert_resource(State::new(Screen::Docked));
    w.insert_resource(NextState::<Screen>::Unchanged);
    w.write_message(Do::Order(Order::Buy(GOODS[buy.0].id, buy.1)));
    frame(&mut app, 1.0 / hz as f64);
    let life = &app.world().resource::<Life>().0;
    assert!(life.credits < credits);
    Recording { seed, settings, initial, inputs: tape.inputs, outcomes: tape.outcomes, buy, checkpoint: serde_json::to_value(life).unwrap() }
}

pub(super) fn first_difference(a: &[Outcome], b: &[Outcome]) -> Option<usize> {
    a.iter().zip(b).position(|(x, y)| x != y).or_else(|| (a.len() != b.len()).then_some(a.len().min(b.len())))
}

#[test]
fn replay_fight_berth_and_trade() {
    let bytes = serde_json::to_vec(&run(60, None)).unwrap();
    let reference: Recording = serde_json::from_slice(&bytes).unwrap();
    let seed = reference.seed;
    for hz in [30, 60, 120] {
        let actual = run(hz, Some(&reference));
        assert_eq!(actual.initial, reference.initial, "seed {seed}, initial streams");
        assert_eq!(reference.checkpoint, actual.checkpoint, "seed {seed}, trade after tick {}", actual.inputs.len());
        println!("replay seed {seed} at {hz}Hz: {} ticks, fight, berth and trade match", actual.inputs.len());
    }
    let mut changed = reference.outcomes.clone();
    changed[7].credits += 1;
    assert_eq!(first_difference(&reference.outcomes, &changed), Some(7));
    if std::env::var_os("APEX_EXPORT_REPLAY").is_some() {
        let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        std::fs::write(target.join("flight-replay.json"), bytes).unwrap();
    }
}
