//! Sample devices once per picture. Only a flight tick can consume a tap.

use super::*;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize))]
pub struct Held {
    pitch: f32, yaw: f32, roll: f32, throttle: f32, strafe: Vec2, helm: Vec2,
    boost: bool, drift: bool, fire: bool, pub pad: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize))]
pub struct Taps {
    pub stop: bool, pub cockpit: bool, pub target: bool, pub jump: bool, pub pilot: bool,
    pub dump: bool, pub skip: bool, pub interact: bool, fire: bool,
}

#[derive(Resource, Clone, Copy, PartialEq, Debug, Default)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize))]
pub struct Input {
    pub held: Held,
    pub taps: Taps,
    pub mouse: Vec2,
}

#[derive(Resource, Default)]
pub(super) struct Buffer {
    held: Held,
    mouse: Vec2,
    pending: VecDeque<Taps>,
}

impl Buffer {
    fn push(&mut self, input: Input) {
        self.held = input.held;
        self.mouse += input.mouse;
        if input.taps != Taps::default() {
            if self.pending.len() == 8 { self.pending.pop_front(); }
            self.pending.push_back(input.taps);
        }
    }

    pub(super) fn take(&mut self) -> Input {
        Input { held: self.held, taps: self.pending.pop_front().unwrap_or_default(), mouse: std::mem::take(&mut self.mouse) }
    }
}

pub(super) fn sample(
    keys: Res<ButtonInput<KeyCode>>, (buttons, mouse): (Res<ButtonInput<MouseButton>>, Res<AccumulatedMouseMotion>),
    windows: Query<&Window>, pad: Res<Pad>, ring: Res<Ring>, settings: Res<Settings>, mut buffer: ResMut<Buffer>,
) {
    use KeyCode::*;
    let axis = |neg, pos| keys.pressed(pos) as i32 as f32 - keys.pressed(neg) as i32 as f32;
    let engines = pad.engines();
    let held = Held {
        pitch: axis(ArrowDown, ArrowUp), yaw: axis(ArrowRight, ArrowLeft), roll: axis(KeyD, KeyA) - engines.x,
        throttle: axis(KeyS, KeyW) + engines.y, strafe: Vec2::new(axis(KeyQ, KeyE), axis(KeyF, KeyR)),
        helm: pad.helm(settings.stick_speed), pad: pad.flying,
        boost: keys.any_pressed([ShiftLeft, ShiftRight]), drift: keys.pressed(Space),
        fire: !ring.held && (buttons.pressed(MouseButton::Left) || keys.any_pressed([ControlLeft, Enter])),
    };
    let taps = Taps {
        stop: keys.just_pressed(KeyX), cockpit: keys.just_pressed(KeyV),
        target: keys.just_pressed(KeyT) || buttons.just_pressed(MouseButton::Right),
        jump: keys.just_pressed(KeyJ), pilot: keys.just_pressed(KeyB), dump: keys.just_pressed(KeyC),
        skip: keys.just_pressed(KeyK), interact: keys.just_pressed(KeyG),
        fire: !ring.held && (buttons.just_pressed(MouseButton::Left) || keys.any_just_pressed([ControlLeft, Enter])),
    };
    let delta = if windows.iter().any(|w| w.focused) { mouse.delta * settings.mouse() } else { Vec2::ZERO };
    buffer.push(Input { held, taps, mouse: delta });
}

impl Input {
    pub(super) fn steer(&self, hands: &mut Hands, settings: &Settings, dt: f32, assist: f32) -> Stick {
        let held = self.held;
        hands.stick = (hands.stick + self.mouse).clamp_length_max(1.0) * (-1.1 * dt).exp();
        hands.throttle = if self.taps.stop { 0.0 } else { (hands.throttle + held.throttle * dt * 0.8).clamp(0.0, 1.0) };
        if self.taps.cockpit { hands.cockpit = !hands.cockpit; }
        let helm = held.helm * assist;
        let pull = |v: f32| v.signum() * (v.abs() - 0.04).max(0.0) / 0.96;
        Stick {
            turn: Vec3::new((held.pitch + helm.y) * settings.up() - pull(hands.stick.y), held.yaw - helm.x - pull(hands.stick.x), held.roll),
            throttle: hands.throttle, strafe: held.strafe, boost: held.boost, drift: held.drift, fire: held.fire || self.taps.fire,
        }
    }
}

#[cfg(test)]
impl Input {
    /// What a restless pilot does next: mostly the same as before, now and then something else.
    pub(super) fn fidget(mut self, rng: &mut crate::galaxy::Rng) -> Self {
        let held = &mut self.held;
        if rng.below(20) == 0 { held.pitch = rng.range(-1.0, 1.0); }
        if rng.below(20) == 0 { held.yaw = rng.range(-1.0, 1.0); }
        if rng.below(40) == 0 { held.roll = rng.range(-1.0, 1.0); }
        if rng.below(40) == 0 { held.throttle = rng.range(-0.6, 1.0); }
        if rng.below(60) == 0 { held.strafe = Vec2::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)); }
        if rng.below(50) == 0 { held.fire = !held.fire; }
        if rng.below(120) == 0 { held.boost = !held.boost; }
        if rng.below(120) == 0 { held.drift = !held.drift; }
        self.mouse = if rng.below(4) == 0 { Vec2::new(rng.range(-0.05, 0.05), rng.range(-0.05, 0.05)) } else { Vec2::ZERO };
        let mut now_and_then = |n| rng.below(n) == 0;
        self.taps = Taps {
            stop: now_and_then(600), cockpit: now_and_then(600), target: now_and_then(90), jump: now_and_then(900), pilot: now_and_then(900),
            dump: now_and_then(1200), skip: false, interact: now_and_then(120), fire: now_and_then(200),
        };
        self
    }
}

#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Contact {
    #[default]
    None,
    Bribe,
    Deal,
    Demand,
}

/// Pick a single recipient before any of the three systems can change the situation.
pub(super) fn resolve(input: Res<Input>, state: Res<Traffic>, player: Query<&Transform, With<Player>>,
    ships: Query<(&Transform, &Side), Without<Player>>, mut contact: ResMut<Contact>) {
    *contact = if !input.taps.interact { Contact::None }
        else if matches!(state.check, Check::Aboard { .. }) { Contact::Bribe }
        else if player.single().is_ok_and(|me| smuggler(me, &ships)) { Contact::Deal }
        else { Contact::Demand };
}

pub(super) fn smuggler(me: &Transform, ships: &Query<(&Transform, &Side), Without<Player>>) -> bool {
    ships.iter().any(|(t, side)| *side == Side::Smuggler && t.translation.distance(me.translation) < 320.0)
}

/// The rules decide what happened. All listeners get the same result even after several ticks in one picture.
#[derive(Message, Clone, Copy, Debug)]
pub enum Outcome {
    Bribed(i64),
    Fined(i64),
    Bought { price: i64, left: u32 },
    Refused(&'static str),
    Robbed { dropped: usize, price: i64 },
}

pub(super) fn feedback(mut outcomes: MessageReader<Outcome>, mut notes: MessageWriter<Note>, mut cues: MessageWriter<Cue>) {
    for outcome in outcomes.read() {
        let (line, sound) = match *outcome {
            Outcome::Bribed(sum) => (format!("{sum} credits change hands. They saw an empty hold."), Cue::Coin),
            Outcome::Fined(fine) => (format!("An honest one. The contraband is gone, the fine is {fine} credits, and you owe the wardens."), Cue::Deny),
            Outcome::Bought { price, left: 0 } => (format!("One crate for {price}. That was the last. We never met."), Cue::Coin),
            Outcome::Bought { price, left } => (format!("One crate for {price}. {left} left."), Cue::Coin),
            Outcome::Refused(line) => (line.to_owned(), Cue::Deny),
            Outcome::Robbed { dropped, price } => (format!("The hauler drops {dropped} crates and runs. You owe the wardens {price} credits."), Cue::Coin),
        };
        note(&mut notes, line);
        if matches!(outcome, Outcome::Fined(_) | Outcome::Robbed { .. }) { cues.write(Cue::Say(Line::Price)); }
        cues.write(sound);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_buffer_keeps_mouse_and_taps_for_one_tick() {
        let mut b = Buffer::default();
        for i in 0..10 {
            b.push(Input { mouse: Vec2::X, taps: Taps { dump: i < 2, jump: true, ..default() }, ..default() });
        }
        for i in 0..8 {
            let input = b.take();
            assert!(input.taps.jump && !input.taps.dump);
            assert_eq!(input.mouse.x, if i == 0 { 10.0 } else { 0.0 });
        }
        assert_eq!(b.take(), Input::default());
    }
}
