//! How ships move, aim, berth and think. Plain functions over plain data, so all of it can be tested
//! without opening a window.

use bevy::prelude::*;

/// What a hull can do. Speeds in metres per second, turn rates in radians per second.
#[derive(Component, Clone, Copy, Debug)]
pub struct Handling {
    pub speed: f32,
    pub boost: f32,
    pub accel: f32,
    /// Pitch, yaw, roll.
    pub turn: Vec3,
    /// How quickly the hull answers the stick. Higher is snappier.
    pub snap: f32,
}

pub const SALTWING: Handling = Handling { speed: 160.0, boost: 340.0, accel: 95.0, turn: Vec3::new(1.15, 0.75, 2.3), snap: 5.0 };
pub const BURR: Handling = Handling { speed: 150.0, boost: 260.0, accel: 85.0, turn: Vec3::new(1.05, 0.9, 2.6), snap: 4.0 };
pub const LANTERN: Handling = Handling { speed: 175.0, boost: 320.0, accel: 100.0, turn: Vec3::new(1.1, 0.9, 2.0), snap: 4.5 };
pub const SNARE: Handling = Handling { speed: 165.0, boost: 300.0, accel: 92.0, turn: Vec3::new(1.05, 0.85, 2.2), snap: 4.5 };
pub const MOTH: Handling = Handling { speed: 120.0, boost: 330.0, accel: 85.0, turn: Vec3::new(0.9, 0.8, 1.8), snap: 4.0 };
pub const RAMPART: Handling = Handling { speed: 85.0, boost: 140.0, accel: 30.0, turn: Vec3::new(0.42, 0.36, 0.6), snap: 2.0 };
pub const REEDS: Handling = Handling { speed: 26.0, boost: 26.0, accel: 10.0, turn: Vec3::new(0.2, 0.2, 0.5), snap: 1.0 };
pub const COIL: Handling = Handling { speed: 70.0, boost: 70.0, accel: 18.0, turn: Vec3::new(0.5, 0.5, 0.4), snap: 1.4 };
pub const SHARD: Handling = Handling { speed: 185.0, boost: 300.0, accel: 115.0, turn: Vec3::new(1.35, 1.2, 3.0), snap: 6.0 };
pub const DRAYMAN: Handling = Handling { speed: 55.0, boost: 70.0, accel: 12.0, turn: Vec3::new(0.16, 0.16, 0.2), snap: 1.2 };

/// What the pilot asks for, human or not.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Stick {
    /// Pitch, yaw, roll, each -1 to 1.
    pub turn: Vec3,
    /// 0 to 1.
    pub throttle: f32,
    /// Right and up, each -1 to 1.
    pub strafe: Vec2,
    pub boost: bool,
    /// Flight assist off: keep coasting while the nose turns freely.
    pub drift: bool,
    pub fire: bool,
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Motion {
    pub velocity: Vec3,
    pub spin: Vec3,
}

pub fn step(at: &mut Transform, motion: &mut Motion, stick: &Stick, hull: &Handling, dt: f32) {
    let want = stick.turn.clamp(Vec3::splat(-1.0), Vec3::ONE) * hull.turn;
    // Exponential approach, so the feel does not depend on the frame rate.
    motion.spin = want + (motion.spin - want) * (-hull.snap * dt).exp();
    let turned = Quat::from_scaled_axis(motion.spin * dt);
    at.rotation = (at.rotation * turned).normalize();

    let top = if stick.boost { hull.boost } else { hull.speed };
    let side = at.rotation * stick.strafe.clamp_length_max(1.0).extend(0.0) * hull.speed * 0.45;
    let push = hull.accel * if stick.boost { 2.2 } else { 1.0 };
    if stick.drift {
        // Only a boost burns while drifting. Everything else is momentum.
        if stick.boost {
            motion.velocity = (motion.velocity + at.forward() * push * dt).clamp_length_max(hull.boost);
        }
    } else {
        let throttle = if stick.boost { 1.0 } else { stick.throttle.clamp(0.0, 1.0) };
        let goal = at.forward() * top * throttle + side;
        motion.velocity = motion.velocity.move_towards(goal, push * dt);
    }
    at.translation += motion.velocity * dt;
}

/// Moves a ship by the time since the last picture. After a long wait it takes several steps, or the turns would get corners.
pub fn advance(at: &mut Transform, motion: &mut Motion, stick: &Stick, hull: &Handling, dt: f32) {
    let steps = (dt / 0.05).ceil().max(1.0);
    for _ in 0..steps as u32 {
        step(at, motion, stick, hull, dt / steps);
    }
}

/// Where to aim so a shot at `shot` metres per second meets the target. `None` if it can outrun the shot.
pub fn lead(from: Vec3, target: Vec3, velocity: Vec3, shot: f32) -> Option<Vec3> {
    let gap = target - from;
    let (a, b, c) = (velocity.length_squared() - shot * shot, 2.0 * gap.dot(velocity), gap.length_squared());
    let t = if a.abs() < 1e-3 {
        -c / b
    } else {
        let d = b * b - 4.0 * a * c;
        if d < 0.0 {
            return None;
        }
        let (p, q) = ((-b - d.sqrt()) / (2.0 * a), (-b + d.sqrt()) / (2.0 * a));
        if p.min(q) > 0.0 { p.min(q) } else { p.max(q) }
    };
    (t.is_finite() && t > 0.0).then(|| target + velocity * t)
}

/// How far along the segment, 0 to 1, a moving shot first touches a sphere.
pub fn strike(from: Vec3, to: Vec3, centre: Vec3, radius: f32) -> Option<f32> {
    let (d, m) = (to - from, from - centre);
    if m.length_squared() <= radius * radius {
        return Some(0.0);
    }
    let (a, b, c) = (d.length_squared(), m.dot(d), m.length_squared() - radius * radius);
    let disc = b * b - a * c;
    if a < 1e-9 || disc < 0.0 {
        return None;
    }
    let t = (-b - disc.sqrt()) / a;
    (0.0..=1.0).contains(&t).then_some(t)
}

// --- berthing -------------------------------------------------------------

/// The cradle, in the station's own space. The arms reach out along -Z, so ships come in along +Z.
#[cfg(test)]
const CRADLE: Vec3 = Vec3::new(0.0, 0.0, -150.0);
pub const LANE: Vec3 = Vec3::new(0.0, 0.0, -900.0);
const CLAMP_SPEED: f32 = 45.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Berth {
    Away,
    /// In the lane, and doing it right.
    Lane,
    TooFast,
    Crooked,
    Clamped,
}

/// `at`, `forward` and `velocity` are relative to the station, in its own space.
pub fn berth(at: Vec3, forward: Vec3, velocity: Vec3) -> Berth {
    let off = at.xy().length();
    if at.z > -118.0 || at.z < LANE.z || off > 60.0 {
        return Berth::Away;
    }
    let straight = forward.z > 0.88;
    let slow = velocity.length() <= CLAMP_SPEED;
    let inside = at.z > -186.0 && off < 27.0;
    match (inside, slow, straight) {
        (true, true, true) => Berth::Clamped,
        (_, false, _) if at.z > -420.0 => Berth::TooFast,
        (_, _, false) if at.z > -420.0 => Berth::Crooked,
        _ => Berth::Lane,
    }
}

// --- pilots ---------------------------------------------------------------

/// Stick deflection that brings the nose onto `goal`. Returns the angle left to turn as well.
pub fn steer(at: &Transform, spin: Vec3, goal: Vec3) -> (Vec3, f32) {
    let want = at.rotation.inverse() * (goal - at.translation).normalize_or(*at.forward());
    let angle = want.angle_between(Vec3::NEG_Z);
    let axis = Vec3::NEG_Z.cross(want).normalize_or(Vec3::X);
    // Proportional with damping: ease off as the nose comes round.
    let turn = axis * angle * 3.2 - spin * 0.55;
    let bank = (-want.x * 1.4).clamp(-1.0, 1.0);
    (Vec3::new(turn.x, turn.y, bank - spin.z * 0.3).clamp(Vec3::splat(-1.0), Vec3::ONE), angle)
}

#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Mind {
    /// Going somewhere, minding its own business.
    Cruise(Vec3),
    Hunt,
    /// Passed too close. Runs on past before coming round again.
    Extend { left: f32, to: Vec3 },
    Flee,
}

pub struct Foe {
    pub at: Vec3,
    pub velocity: Vec3,
}

/// One tick of a fighter pilot: the next state of mind and what to do with the stick.
/// `nerve` below 0.2 breaks off for good, `skill` runs from 0 to 1.
pub fn think(mind: Mind, at: &Transform, motion: &Motion, foe: Option<Foe>, nerve: f32, skill: f32, shot: f32, dt: f32) -> (Mind, Stick) {
    let Some(foe) = foe else {
        let goal = if let Mind::Cruise(goal) = mind { goal } else { at.translation + at.forward() * 2000.0 };
        let (turn, _) = steer(at, motion.spin, goal);
        return (Mind::Cruise(goal), Stick { turn: turn * 0.6, throttle: 0.6, ..default() });
    };
    let gap = foe.at - at.translation;
    let far = gap.length();
    let mind = match mind {
        Mind::Flee => Mind::Flee,
        _ if nerve < 0.2 => Mind::Flee,
        Mind::Extend { left, to } if left > dt => Mind::Extend { left: left - dt, to },
        _ if far < 110.0 => {
            // Slide off to whichever side it is already on, never straight through the foe.
            let side = (*at.right() * at.right().dot(-gap).signum() + *at.up() * 0.6).normalize();
            Mind::Extend { left: 1.6 + 1.2 * (1.0 - skill), to: at.translation + (*at.forward() + side * 0.9) * 900.0 }
        }
        _ => Mind::Hunt,
    };
    let stick = match mind {
        Mind::Flee => {
            let (turn, _) = steer(at, motion.spin, at.translation - gap);
            Stick { turn, throttle: 1.0, boost: true, ..default() }
        }
        Mind::Extend { to, .. } => {
            let (turn, _) = steer(at, motion.spin, to);
            Stick { turn, throttle: 1.0, ..default() }
        }
        _ => {
            let aim = lead(at.translation, foe.at, foe.velocity - motion.velocity, shot).unwrap_or(foe.at);
            let (turn, angle) = steer(at, motion.spin, foe.at.lerp(aim, 0.4 + 0.6 * skill));
            Stick {
                turn: turn * (0.55 + 0.45 * skill),
                throttle: (far / 500.0).clamp(0.45, 1.0),
                boost: far > 1400.0 && angle < 0.3,
                fire: angle < 0.05 + 0.03 * (1.0 - skill) && far < 850.0,
                ..default()
            }
        }
    };
    (mind, stick)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fly(stick: Stick, seconds: f32, dt: f32) -> (Transform, Motion) {
        let (mut at, mut motion) = (Transform::default(), Motion::default());
        for _ in 0..(seconds / dt).round() as u32 {
            step(&mut at, &mut motion, &stick, &SALTWING, dt);
        }
        (at, motion)
    }

    #[test]
    fn few_pictures_a_second_do_not_slow_a_ship_down() {
        let stick = Stick { throttle: 1.0, turn: Vec3::new(0.0, 0.3, 0.0), ..default() };
        let run = |dt: f32| {
            let (mut at, mut motion) = (Transform::default(), Motion::default());
            for _ in 0..(4.0 / dt).round() as u32 {
                advance(&mut at, &mut motion, &stick, &SALTWING, dt);
            }
            at.translation
        };
        let smooth = run(1.0 / 60.0);
        for dt in [0.05, 0.1, 0.25] {
            assert!(run(dt).distance(smooth) < smooth.length() * 0.05, "{dt}: {} against {smooth}", run(dt));
        }
    }

    #[test]
    fn the_stick_turns_the_way_it_says() {
        let nose = |turn: Vec3| *fly(Stick { turn, ..default() }, 0.5, 0.01).0.forward();
        assert!(nose(Vec3::X).y > 0.1, "x lifts the nose");
        assert!(nose(Vec3::Y).x < -0.1, "y turns left");
    }

    #[test]
    fn full_throttle_reaches_top_speed_and_stops_there() {
        let (at, m) = fly(Stick { throttle: 1.0, ..default() }, 6.0, 1.0 / 60.0);
        assert!((m.velocity.length() - SALTWING.speed).abs() < 0.5);
        assert!(at.translation.z < -500.0, "forward is -Z");
    }

    #[test]
    fn handling_does_not_depend_on_frame_rate() {
        let stick = Stick { throttle: 0.8, turn: Vec3::new(0.5, 0.2, 0.0), ..default() };
        let (a, b) = (fly(stick, 3.0, 1.0 / 30.0).0, fly(stick, 3.0, 1.0 / 120.0).0);
        assert!(a.translation.distance(b.translation) < 6.0, "{} apart", a.translation.distance(b.translation));
        assert!(a.rotation.angle_between(b.rotation) < 0.05);
    }

    #[test]
    fn drifting_keeps_momentum_while_the_nose_turns() {
        let (mut at, mut m) = fly(Stick { throttle: 1.0, ..default() }, 4.0, 1.0 / 60.0);
        let before = m.velocity;
        for _ in 0..90 {
            step(&mut at, &mut m, &Stick { drift: true, turn: Vec3::Y, ..default() }, &SALTWING, 1.0 / 60.0);
        }
        assert_eq!(m.velocity, before);
        assert!(at.forward().dot(Vec3::NEG_Z) < 0.8);
    }

    #[test]
    fn a_led_shot_meets_its_target() {
        let (target, velocity, shot) = (Vec3::new(300.0, 40.0, -700.0), Vec3::new(-90.0, 20.0, 60.0), 900.0);
        let aim = lead(Vec3::ZERO, target, velocity, shot).unwrap();
        let t = aim.length() / shot;
        assert!((target + velocity * t).distance(aim) < 0.5);
        assert_eq!(lead(Vec3::ZERO, Vec3::NEG_Z * 500.0, Vec3::NEG_Z * 1000.0, 900.0), None);
    }

    #[test]
    fn fast_shots_do_not_pass_through_ships() {
        let hit = strike(Vec3::ZERO, Vec3::NEG_Z * 100.0, Vec3::NEG_Z * 50.0, 4.0).unwrap();
        assert!((hit - 0.46).abs() < 1e-3);
        assert!(strike(Vec3::ZERO, Vec3::NEG_Z * 100.0, Vec3::new(9.0, 0.0, -50.0), 4.0).is_none());
        assert!(strike(Vec3::ZERO, Vec3::NEG_Z * 10.0, Vec3::NEG_Z * 50.0, 4.0).is_none());
    }

    #[test]
    fn the_cradle_only_takes_careful_pilots() {
        let slow = Vec3::Z * 20.0;
        assert_eq!(berth(CRADLE, Vec3::Z, slow), Berth::Clamped);
        assert_eq!(berth(CRADLE, Vec3::Z, Vec3::Z * 120.0), Berth::TooFast);
        assert_eq!(berth(CRADLE, Vec3::X, slow), Berth::Crooked);
        assert_eq!(berth(Vec3::new(0.0, 0.0, -700.0), Vec3::Z, Vec3::Z * 120.0), Berth::Lane);
        assert_eq!(berth(Vec3::new(300.0, 0.0, -300.0), Vec3::Z, slow), Berth::Away);
        assert_eq!(berth(Vec3::new(0.0, 0.0, 400.0), Vec3::Z, slow), Berth::Away);
    }

    #[test]
    fn a_pilot_turns_to_face_what_is_behind_it() {
        let (mut at, mut m) = (Transform::default(), Motion::default());
        let goal = Vec3::new(50.0, 30.0, 4000.0);
        for _ in 0..600 {
            let (turn, _) = steer(&at, m.spin, goal);
            step(&mut at, &mut m, &Stick { turn, ..default() }, &BURR, 1.0 / 60.0);
        }
        assert!(steer(&at, m.spin, goal).1 < 0.03, "still {} off", steer(&at, m.spin, goal).1);
    }

    /// A whole dogfight against someone flying straight: the raider has to get shots in and not ram.
    #[test]
    fn a_raider_lines_up_shots_without_ramming() {
        let (mut at, mut m) = (Transform::from_xyz(400.0, 100.0, 900.0), Motion::default());
        let (mut mind, mut foe, dt) = (Mind::Hunt, Vec3::ZERO, 1.0 / 60.0);
        let velocity = Vec3::new(0.0, 0.0, -80.0);
        let (mut firing, mut closest) = (0, f32::MAX);
        for _ in 0..60 * 60 {
            foe += velocity * dt;
            let (next, stick) = think(mind, &at, &m, Some(Foe { at: foe, velocity }), 1.0, 0.6, 900.0, dt);
            mind = next;
            step(&mut at, &mut m, &stick, &BURR, dt);
            firing += stick.fire as u32;
            closest = closest.min(at.translation.distance(foe));
        }
        assert!(firing > 120, "only {firing} frames on target in a minute");
        assert!(closest > 12.0, "came within {closest} m");
    }

    #[test]
    fn a_beaten_raider_runs() {
        let (mind, stick) = think(Mind::Hunt, &Transform::default(), &Motion::default(), Some(Foe { at: Vec3::NEG_Z * 400.0, velocity: Vec3::ZERO }), 0.1, 0.5, 900.0, 0.016);
        assert_eq!(mind, Mind::Flee);
        assert!(stick.boost && !stick.fire);
    }
}
