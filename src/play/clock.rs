//! Flight runs after this frame's menu decisions, before any presentation reads the result.

use super::*;
use bevy::ecs::schedule::ScheduleLabel;
use std::time::Duration;

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Tick;

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rules;

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Present;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase { Title, Docked, Active, Charging, Transit, Terminal }

impl Phase {
    pub fn of(screen: Screen, leap: Leap) -> Self {
        match screen {
            Screen::Title => Self::Title,
            Screen::Docked => Self::Docked,
            Screen::Over => Self::Terminal,
            Screen::Flight => match leap {
                Leap::Idle => Self::Active,
                Leap::Charging(_) => Self::Charging,
                Leap::Tunnel(..) => Self::Transit,
            },
        }
    }

    pub fn helm(self) -> bool { matches!(self, Self::Active | Self::Charging) }
    pub fn runs(self, covered: bool, leaving: bool) -> bool {
        !covered && !leaving && (self.helm() || self == Self::Transit)
    }
}

const STEP: f64 = 1.0 / 60.0;
const LIMIT: usize = 5;

#[derive(Default)]
pub struct Simulation;

#[derive(Resource, Default)]
pub struct Clock {
    remainder: f64,
    pub ticks: u64,
    pub discarded: u64,
}

impl Clock {
    fn budget(&mut self, dt: f64) -> usize {
        self.remainder += dt;
        // A 120 Hz Duration rounds down by a fraction of a nanosecond.
        let due = ((self.remainder + 1e-7) / STEP).floor() as usize;
        self.remainder -= due as f64 * STEP;
        if self.remainder.abs() < 1e-7 { self.remainder = 0.0; }
        if due > LIMIT {
            self.discarded += (due - LIMIT) as u64;
            self.remainder = 0.0;
        }
        due.min(LIMIT)
    }
}

pub(super) fn install(app: &mut App) {
    app.init_schedule(Tick)
        .init_resource::<Time<Simulation>>()
        .init_resource::<Clock>()
        .init_resource::<input::Buffer>()
        .init_resource::<Input>()
        .init_resource::<Contact>()
        .configure_sets(Update, (crate::ui::Controls, FlightStep, Present).chain())
        .add_systems(First, restore)
        .add_systems(Update, (input::sample, run).chain().in_set(FlightStep))
        .add_systems(PostUpdate, interpolate.before(TransformSystems::Propagate))
        .add_systems(Tick, remember.before(Rules));
}

fn run(world: &mut World) {
    let phase = Phase::of(*world.resource::<State<Screen>>().get(), world.resource::<Course>().leap);
    let leaving = !matches!(*world.resource::<NextState<Screen>>(), NextState::Unchanged);
    let covered = world.resource::<crate::ui::Front>().covered();
    let elapsed = world.resource::<Time<Real>>().delta_secs_f64();
    let dt = world.resource::<Time>().delta_secs_f64();
    if !phase.helm() || covered || leaving || elapsed > 0.25 {
        *world.resource_mut::<input::Buffer>() = default();
        *world.resource_mut::<Input>() = default();
    }
    if !phase.runs(covered, leaving) || elapsed > 0.25 {
        let mut clock = world.resource_mut::<Clock>();
        clock.remainder = 0.0;
        if phase.runs(covered, leaving) { clock.discarded += (elapsed / STEP) as u64; }
        return;
    }
    let count = world.resource_mut::<Clock>().budget(dt);
    for _ in 0..count {
        let input = world.resource_mut::<input::Buffer>().take();
        *world.resource_mut::<Input>() = input;
        world.resource_mut::<Time<Simulation>>().advance_by(Duration::from_secs_f64(STEP));
        world.resource_mut::<Clock>().ticks += 1;
        world.run_schedule(Tick);
        if !matches!(*world.resource::<NextState<Screen>>(), NextState::Unchanged) {
            *world.resource_mut::<input::Buffer>() = default();
            world.resource_mut::<Clock>().remainder = 0.0;
            break;
        }
        if matches!(world.resource::<Course>().leap, Leap::Tunnel(..)) {
            *world.resource_mut::<input::Buffer>() = default();
        }
    }
}

#[derive(Component)]
pub(super) struct Pose {
    pub(super) previous: Transform,
    actual: Option<Transform>,
}

type Moving = Or<(With<Motion>, With<Shot>, With<MainCamera>)>;

fn remember(mut commands: Commands, mut moving: Query<(Entity, &Transform, Option<&mut Pose>), Moving>) {
    for (entity, t, pose) in &mut moving {
        if let Some(mut pose) = pose {
            pose.previous = *t;
        } else {
            commands.entity(entity).insert(Pose { previous: *t, actual: None });
        }
    }
}

/// Restore before controls, targeting and collision queries. Children inherit the blended parent at propagation.
fn restore(mut moving: Query<(&mut Transform, &mut Pose)>) {
    for (mut t, mut pose) in &mut moving {
        if let Some(actual) = pose.actual.take() { *t = actual; }
    }
}

fn interpolate(clock: Res<Clock>, screen: Res<State<Screen>>, front: Res<crate::ui::Front>, mut moving: Query<(&mut Transform, &mut Pose)>) {
    if *screen.get() != Screen::Flight || front.covered() { return; }
    let alpha = (clock.remainder / STEP).clamp(0.0, 1.0) as f32;
    for (mut t, mut pose) in &mut moving {
        // Never blend across a jump or a camera cut.
        if pose.previous.translation.distance_squared(t.translation) > 40.0 * 40.0 { continue; }
        pose.actual = Some(*t);
        t.translation = pose.previous.translation.lerp(t.translation, alpha);
        t.rotation = pose.previous.rotation.slerp(t.rotation, alpha);
    }
}
