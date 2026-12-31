//! The first flight. Each lesson ends when the player has done the thing, not when they have read about it.

use bevy::prelude::*;

use crate::{
    flight::Mind,
    play::{clock::{Rules, Simulation, Tick}, input::Input, Course, Deed, Hands, Life, Player, Screen, Sparks, Target, Traffic, Pilot, spawn_ship},
    folk::Side,
    scene::Models,
};

pub struct Lesson {
    pub title: &'static str,
    pub text: &'static str,
    pub keys: &'static str,
    /// The same with a controller in hand.
    pub pad: &'static str,
}

const fn lesson(title: &'static str, text: &'static str, keys: &'static str, pad: &'static str) -> Lesson {
    Lesson { title, text, keys, pad }
}

pub const LESSONS: [Lesson; 10] = [
    lesson("Turn the ship", "Swing the nose around and get a feel for how the ship answers.", "Mouse or arrow keys. The mouse works like a stick and centres itself. A and D roll.", "Left stick. The right one rolls when pushed sideways."),
    lesson("Open the throttle", "Run the engines up to full. The ship keeps the speed you set.", "W faster, S slower, X stop", "Right stick up faster, down slower. Circle stops."),
    lesson("Boost", "Hold the boost for a moment. It gets you out of most kinds of trouble.", "Shift", "L2"),
    lesson("Drift", "Cut the flight assist at speed and turn. You keep sliding the way you were going.", "Hold Space while turning", "Hold L1 while turning"),
    lesson("Shoot the drone", "A practice drone is ahead. Target it, then put the crosshair on the small ring that leads it.", "T target, left mouse button or Return to fire", "R1 target, R2 fire"),
    lesson("Pick up the crate", "Wrecks leave cargo behind. Fly close to one and the scoop will draw it in. The shape tells you what is inside.", "Crates show as small diamonds", "Crates show as small diamonds"),
    lesson("Plot a course", "Open the chart, pick a system inside the circle and set the course.", "M, then the mouse, or arrow keys and Return", "Press the touchpad, then D-pad and Cross"),
    lesson("Jump", "Get clear of the station, then charge the drive. It takes a few seconds.", "J", "Cross"),
    lesson("Berth", "Fly down the lane of green lamps, nose towards the station, slower than 45. Drift into the cradle and it will clamp on.", "Aim for the open arms", "Aim for the open arms. The D-pad slides the ship."),
    lesson("Trade", "Sell what you scooped, or buy something this place makes. Prices differ from system to system, and that is your living.", "Market", "Market"),
];

#[derive(Resource, Default)]
pub struct Tutor {
    pub step: Option<usize>,
    /// Progress within the lesson, 0 to 1.
    pub done: f32,
    drone: bool,
    /// Set for a moment after the last lesson.
    pub passed: bool,
}

impl Tutor {
    pub fn start() -> Self {
        Self { step: Some(0), ..default() }
    }
    pub fn lesson(&self) -> Option<(usize, &'static Lesson)> {
        self.step.and_then(|i| Some((i, LESSONS.get(i)?)))
    }
}

pub struct TutorPlugin;

impl Plugin for TutorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Tutor>()
            .add_systems(Tick, (watch, drone).chain().after(Rules).run_if(crate::play::outside_tunnel))
            .add_systems(Update, watch.after(crate::ui::Controls).before(crate::play::clock::Present)
                .run_if(in_state(Screen::Docked)).run_if(crate::ui::uncovered));
    }
}

#[allow(clippy::too_many_arguments)]
fn watch(
    time: Res<Time<Simulation>>,
    hands: Res<Hands>,
    course: Res<Course>,
    input: Res<Input>,
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<Screen>>,
    mut tutor: ResMut<Tutor>,
    mut traffic: ResMut<Traffic>,
    mut life: ResMut<Life>,
    mut deeds: MessageReader<Deed>,
    player: Query<(&crate::flight::Stick, &crate::flight::Motion), With<Player>>,
) {
    let seen: Vec<Deed> = deeds.read().copied().collect();
    let Some(step) = tutor.step else {
        if traffic.calm {
            traffic.calm = false;
        }
        return;
    };
    if !traffic.calm {
        traffic.calm = true;
    }
    let skip = if *screen.get() == Screen::Docked { keys.just_pressed(KeyCode::KeyK) } else { input.taps.skip };
    if skip {
        *tutor = Tutor::default();
        life.0.trained = true;
        return;
    }
    let dt = time.delta_secs();
    let (stick, motion) = player.single().map(|(s, m)| (*s, *m)).unwrap_or_default();
    let gain = match step {
        0 => stick.turn.truncate().length().min(1.0) * dt / 2.2,
        1 => {
            tutor.done = hands.throttle;
            if hands.throttle >= 0.98 { 1.0 } else { 0.0 }
        }
        2 => stick.boost as u32 as f32 * dt / 1.5,
        3 => (stick.drift && motion.velocity.length() > 30.0 && motion.spin.length() > 0.15) as u32 as f32 * dt / 1.5,
        4 => seen.contains(&Deed::Killed) as u32 as f32,
        5 => seen.contains(&Deed::Scooped) as u32 as f32,
        6 => course.to.is_some() as u32 as f32,
        7 => seen.contains(&Deed::Jumped) as u32 as f32,
        8 => seen.contains(&Deed::Berthed) as u32 as f32,
        _ => seen.contains(&Deed::Traded) as u32 as f32,
    };
    tutor.done += gain;
    // Someone who heads home early has shown they can berth. Do not send them out again.
    let skipped = step < 8 && seen.contains(&Deed::Berthed);
    if tutor.done >= 1.0 || skipped {
        let next = if skipped { 9 } else { step + 1 };
        *tutor = Tutor { step: (next < LESSONS.len()).then_some(next), passed: next >= LESSONS.len(), ..default() };
        if tutor.step.is_none() {
            life.0.trained = true;
        }
    }
}

/// Puts out a practice drone, and another if it gets lost.
fn drone(
    mut tutor: ResMut<Tutor>,
    mut commands: Commands,
    models: Res<Models>,
    fx: Res<Sparks>,
    mut target: ResMut<Target>,
    player: Query<&Transform, With<Player>>,
    raiders: Query<(&Side, &Transform)>,
) {
    if tutor.step != Some(4) {
        return;
    }
    let Ok(me) = player.single() else { return };
    let near = raiders.iter().any(|(s, t)| *s == Side::Raider && t.translation.distance(me.translation) < 4000.0);
    if tutor.drone && near {
        return;
    }
    tutor.drone = true;
    let ahead = me.translation + me.forward() * 650.0 + me.up() * 40.0;
    let at = Transform::from_translation(ahead).looking_to(*me.right(), Vec3::Y);
    // No `Mind`: it drifts along and never shoots back.
    let ship = spawn_ship(&mut commands, &models, &fx, Pilot::stock(Side::Raider, 0.0), at, at.forward() * 22.0);
    commands.entity(ship).remove::<Mind>();
    target.0 = Some(ship);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lesson_says_what_to_press() {
        assert!(LESSONS.iter().all(|l| !l.keys.is_empty() && !l.pad.is_empty() && l.text.ends_with('.') && l.title.len() < 24));
    }
}
