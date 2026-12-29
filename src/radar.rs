//! What the radar shows, where on its disc, and what it keeps to itself. Only rules, `ui.rs` draws it.

use crate::{
    adrift::Craft,
    folk::{Quarrel, Side, enemies},
};
use bevy::prelude::*;

/// How far it reaches. A jump ends a good 4,200 m from the station, which has to show at once.
const WIDE: f32 = 5000.0;
/// How far it reaches in a fight.
const CLOSE: f32 = 1500.0;
/// A fight is over once every foe has been farther away than this for a while.
const PARTED: f32 = 2200.0;
const A_WHILE: f32 = 3.0;
/// The Moth hides from it until it is near. At 600 m, where a pilot can just make it out by eye, one in a hundred would ever show on the way to a
/// station. From here it is one in twenty to one in four, and there is time to turn after it.
const MOTH: f32 = 1500.0;
/// Crates are small. The marks in front of the ship end here as well.
pub const CRATES: f32 = 2500.0;

/// The disc is seen from behind and above: this is its height against its width, and the length of a stalk against the true height.
pub const TILT: f32 = 0.50;
pub const RISE: f32 = 0.42;

/// How far from the middle something is drawn, by its share of the range. Fights happen within a few hundred metres, so what is near gets more room.
pub fn stretch(share: f32) -> f32 {
    share.powf(0.7)
}

/// One kind of mark. The first ones matter most.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Blip {
    Foe,
    Station,
    /// Answers no hail. The radar does not know more than the pilot.
    Stranger,
    Friend,
    Crate,
    /// Satellites and wrecks.
    Relic,
}

impl Blip {
    pub const ALL: [Self; 6] = [Self::Foe, Self::Station, Self::Stranger, Self::Friend, Self::Crate, Self::Relic];

    /// Who is a foe is decided in one place, so the radar never disagrees with the crosshair.
    pub fn ship(side: Side, quarrel: Quarrel, far: f32) -> Option<Self> {
        match side {
            Side::Player => None,
            Side::Smuggler if far > MOTH => None,
            _ if enemies(side, Side::Player, quarrel) => Some(Self::Foe),
            _ if side.visitor().is_some() => Some(Self::Stranger),
            _ => Some(Self::Friend),
        }
    }
    /// The two halves of a wreck are one wreck.
    pub fn craft(craft: Craft) -> Option<Self> {
        (craft != Craft::Stern).then_some(Self::Relic)
    }
    /// Stays on the rim when it is out of reach, instead of going away.
    fn kept(self) -> bool {
        matches!(self, Self::Foe | Self::Station)
    }
    /// Width in units of the interface.
    pub fn size(self) -> f32 {
        match self {
            Self::Foe => 13.0,
            Self::Station => 15.0,
            Self::Stranger => 12.0,
            Self::Friend => 9.0,
            Self::Crate => 10.0,
            Self::Relic => 5.0,
        }
    }
    /// How far a point is outside the shape. The shape fills -1 to 1, with down positive. No two are alike, for pilots who do not see all colours.
    pub fn edge(self, p: Vec2) -> f32 {
        let q = p.abs();
        match self {
            Self::Foe => (p.y - 0.80).max(q.x * 0.889 - (p.y + 0.95) * 0.457),
            Self::Station => ((q.x + q.y - 0.95) * std::f32::consts::FRAC_1_SQRT_2 + 0.14).abs() - 0.14,
            Self::Stranger => (p.length() - 0.74).abs() - 0.18,
            Self::Friend | Self::Relic => p.length() - 0.95,
            // An open box. A full one looks like a friend at this size.
            Self::Crate => (q.max_element() - 0.72).abs() - 0.17,
        }
    }
}

/// Where something is on the disc, in radii from its middle, right and down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    /// Straight above or below the thing itself, on the disc.
    pub foot: Vec2,
    pub head: Vec2,
    /// Out of reach, and only on the rim to say which way it is.
    pub beyond: bool,
}

pub fn spot(blip: Blip, me: &Transform, at: Vec3, range: f32) -> Option<Spot> {
    let v = me.rotation.inverse() * (at - me.translation) / range;
    let beyond = v.length() > 1.0;
    if beyond && !blip.kept() {
        return None;
    }
    let v = v.normalize_or_zero() * stretch(v.length().min(1.0));
    let foot = Vec2::new(v.x, v.z * TILT);
    Some(Spot { foot, head: foot - Vec2::Y * v.y * RISE, beyond })
}

/// How far the radar reaches right now.
pub struct Scope {
    pub range: f32,
    /// Seconds since the last foe left.
    quiet: f32,
}

impl Default for Scope {
    fn default() -> Self {
        Self { range: WIDE, quiet: A_WHILE }
    }
}

impl Scope {
    /// Closes in by itself when a foe comes near. Between `CLOSE` and `PARTED` everything stays as it is, so it does not flap.
    pub fn watch(&mut self, nearest_foe: Option<f32>, dt: f32) {
        let far = nearest_foe.unwrap_or(f32::MAX);
        if far < CLOSE {
            self.quiet = 0.0;
        } else if far > PARTED {
            self.quiet += dt;
        }
        self.range += (self.goal() - self.range) * (1.0 - (-6.0 * dt).exp());
    }
    /// Where the range is going, or already is.
    pub fn goal(&self) -> f32 {
        if self.quiet < A_WHILE { CLOSE } else { WIDE }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{adrift::ARRIVAL, scene::STATION};

    fn quarrels() -> impl Iterator<Item = Quarrel> {
        (0..16).map(|i| Quarrel { wanted: i & 1 > 0, writ: i & 2 > 0, warm: i & 4 > 0, kin: i & 8 > 0 })
    }

    #[test]
    fn ahead_is_up_and_stalks_show_height() {
        // Turned and tilted, because the disc belongs to the ship and not to the system.
        let me = Transform::from_xyz(300.0, -80.0, 900.0).with_rotation(Quat::from_euler(EulerRot::YXZ, 2.1, 0.4, -0.7));
        let put = |right: f32, up: f32, ahead: f32| spot(Blip::Foe, &me, me.translation + me.right() * right + me.up() * up + me.forward() * ahead, 1000.0).unwrap();
        let ahead = put(0.0, 0.0, 500.0);
        assert!(ahead.head.abs_diff_eq(Vec2::new(0.0, -stretch(0.5) * TILT), 1e-4) && ahead.head.abs_diff_eq(ahead.foot, 1e-4), "{ahead:?}");
        assert!(put(0.0, 0.0, -500.0).foot.y > 0.2, "behind is below the middle");
        assert!(put(400.0, 0.0, 0.0).foot.abs_diff_eq(Vec2::new(stretch(0.4), 0.0), 1e-4));
        let (above, below) = (put(0.0, 300.0, 200.0), put(0.0, -300.0, 200.0));
        assert!(above.head.y < above.foot.y - 0.1 && below.head.y > below.foot.y + 0.1);
        assert!(above.foot.abs_diff_eq(below.foot, 1e-4));
    }

    #[test]
    fn what_is_near_gets_room_and_the_order_stays() {
        let out = |far: f32| -spot(Blip::Foe, &Transform::IDENTITY, Vec3::NEG_Z * far, CLOSE).unwrap().foot.y / TILT;
        let steps: Vec<f32> = (0..=15).map(|i| out(i as f32 * 100.0)).collect();
        assert!(steps.windows(2).all(|w| w[0] < w[1]), "{steps:?}");
        assert!(out(300.0) > 0.3 && (out(CLOSE) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn nothing_leaves_the_disc() {
        let reach = TILT.hypot(RISE) + 1e-4;
        for i in 0..500 {
            let t = i as f32;
            let at = Vec3::new((t * 1.7).sin(), (t * 2.3).cos(), (t * 0.9).sin()) * t * 40.0;
            if let Some(s) = spot(Blip::Foe, &Transform::IDENTITY, at, WIDE) {
                assert!(s.head.x.abs() <= 1.0 + 1e-4 && s.head.y.abs() <= reach && (s.foot.x.powi(2) + (s.foot.y / TILT).powi(2)) <= 1.0 + 1e-3, "{at}: {s:?}");
            }
        }
    }

    #[test]
    fn the_station_shows_right_after_a_jump() {
        let me = Transform::from_translation(STATION + ARRIVAL);
        assert!(!spot(Blip::Station, &me, STATION, Scope::default().range).unwrap().beyond);
    }

    #[test]
    fn only_foes_and_the_station_stay_on_the_rim() {
        for blip in Blip::ALL {
            let far = spot(blip, &Transform::IDENTITY, Vec3::new(0.0, 0.0, -9000.0), WIDE);
            assert_eq!(far.is_some(), matches!(blip, Blip::Foe | Blip::Station), "{blip:?}");
            assert!(far.is_none_or(|s| s.beyond));
        }
    }

    #[test]
    fn it_calls_foe_whom_the_crosshair_calls_foe() {
        for q in quarrels() {
            for side in Side::ALL.into_iter().filter(|s| *s != Side::Player) {
                assert_eq!(Blip::ship(side, q, 100.0) == Some(Blip::Foe), enemies(side, Side::Player, q), "{side:?} {q:?}");
            }
        }
    }

    #[test]
    fn it_gives_nothing_away() {
        for q in quarrels() {
            assert_eq!(Blip::ship(Side::Player, q, 0.0), None);
            assert_eq!(Blip::ship(Side::Smuggler, q, MOTH + 1.0), None);
            assert_eq!(Blip::ship(Side::Smuggler, q, MOTH - 1.0), Some(Blip::Friend));
        }
        // One stranger looks like the next.
        for side in [Side::Reeds, Side::Coil, Side::Shard] {
            for far in [50.0, 1700.0, 4900.0] {
                assert_eq!(Blip::ship(side, Quarrel::default(), far), Some(Blip::Stranger));
            }
        }
    }

    #[test]
    fn a_wreck_is_one_mark() {
        assert_eq!(Craft::ALL.into_iter().filter(|c| c.wreck() && Blip::craft(*c).is_some()).count(), 1);
        assert!(Craft::ALL.into_iter().filter(|c| !c.wreck()).all(|c| Blip::craft(c) == Some(Blip::Relic)));
    }

    #[test]
    fn it_closes_in_for_a_fight_and_does_not_flap() {
        let mut scope = Scope::default();
        let mut turns = 0;
        // Half a minute of passes: in, out, in again.
        for i in 0..1800 {
            let was = scope.goal();
            scope.watch(Some(1550.0 + 500.0 * (i as f32 / 60.0 * 1.3).sin()), 1.0 / 60.0);
            turns += (scope.goal() != was) as u32;
        }
        assert_eq!(turns, 1);
        assert!((scope.range - CLOSE).abs() < 5.0);
        // The last one is gone. It waits a moment before it opens up again.
        for _ in 0..120 {
            scope.watch(None, 1.0 / 60.0);
        }
        assert_eq!(scope.goal(), CLOSE);
        for _ in 0..240 {
            scope.watch(None, 1.0 / 60.0);
        }
        assert!((scope.range - WIDE).abs() < 5.0, "{}", scope.range);
    }

    #[test]
    fn marks_can_be_told_apart_without_colour() {
        // Which points of a fine grid each one covers, at its true size.
        let drawn = Blip::ALL.map(|b| {
            let points = (0..1600).map(|i| (Vec2::new((i % 40) as f32, (i / 40) as f32) - 19.5) * 0.4);
            points.map(|p| b.edge(p / (b.size() / 2.0)) < 0.0).collect::<Vec<_>>()
        });
        for (i, a) in drawn.iter().enumerate() {
            assert!(a.iter().any(|x| *x));
            for (j, b) in drawn.iter().enumerate().skip(i + 1) {
                let (both, either) = a.iter().zip(b).fold((0, 0), |(n, m), (x, y)| (n + (*x && *y) as i32, m + (*x || *y) as i32));
                assert!((both as f32) < either as f32 * 0.7, "{:?} and {:?} look alike", Blip::ALL[i], Blip::ALL[j]);
            }
        }
    }
}
