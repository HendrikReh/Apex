//! Where the stations are solid. The shapes are written by `tools/stations.py` next to the models.

use crate::{flight, galaxy::Harbour};
use bevy::prelude::*;
use serde::Deserialize;
use std::{collections::HashMap, sync::LazyLock};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    /// From `a` to `b`, round at both ends.
    Rod,
    /// Around `a`, with `b` as its axis.
    Hoop,
    /// A flat drum around `a`, with `b` as its axis.
    Disc,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Solid {
    kind: Kind,
    a: Vec3Json,
    b: Vec3Json,
    r: f32,
    /// Half the thickness, for hoops and discs.
    #[serde(default)]
    t: f32,
}
type Vec3Json = [f32; 3];

static SOLIDS: LazyLock<HashMap<String, Vec<Solid>>> = LazyLock::new(|| {
    let mut shapes: HashMap<String, Vec<Solid>> = serde_json::from_str(include_str!("../assets/models/solids.json")).expect("solids.json is written by the model build");
    // The generator rounds axes to three decimals. Both contact tests need the same unit normal.
    for shape in shapes.values_mut().flatten() {
        if !matches!(shape.kind, Kind::Rod) { shape.b = Vec3::from(shape.b).normalize().to_array(); }
    }
    shapes
});

pub fn of(harbour: Harbour) -> &'static [Solid] {
    &SOLIDS[harbour.file()]
}

impl Solid {
    /// The way out, and how far away the surface is. Negative inside.
    fn gap(&self, p: Vec3) -> (Vec3, f32) {
        let (a, b) = (Vec3::from(self.a), Vec3::from(self.b));
        match self.kind {
            Kind::Rod => {
                let along = b - a;
                let t = if along == Vec3::ZERO { 0.0 } else { ((p - a).dot(along) / along.length_squared()).clamp(0.0, 1.0) };
                let out = p - a - along * t;
                (out.normalize_or(Vec3::Y), out.length() - self.r)
            }
            Kind::Hoop => {
                let flat = (p - a).reject_from_normalized(b);
                let out = p - a - flat.normalize_or(b.any_orthonormal_vector()) * self.r;
                (out.normalize_or(b), out.length() - self.t)
            }
            Kind::Disc => {
                let high = (p - a).dot(b);
                let flat = p - a - b * high;
                let (side, top) = (flat.length() - self.r, high.abs() - self.t);
                let (across, up) = (flat.normalize_or(b.any_orthonormal_vector()), b * high.signum());
                if side > 0.0 && top > 0.0 {
                    let out = across * side + up * top;
                    (out.normalize(), out.length())
                } else if side > top {
                    (across, side)
                } else {
                    (up, top)
                }
            }
        }
    }
}

/// Clip to the end planes first. In the plane of the disc the remaining test is a circle.
fn cylinder(from: Vec3, to: Vec3, axis: Vec3, half: f32, radius: f32) -> Option<f32> {
    let high = from.dot(axis);
    let change = (to - from).dot(axis);
    let (lo, hi) = if change == 0.0 {
        if high.abs() > half { return None; }
        (0.0, 1.0)
    } else {
        let a = (-half - high) / change;
        let b = (half - high) / change;
        (a.min(b).max(0.0), a.max(b).min(1.0))
    };
    if lo > hi { return None; }
    let flat = |t| from.lerp(to, t).reject_from_normalized(axis);
    flight::strike(flat(lo), flat(hi), Vec3::ZERO, radius).map(|t| lo + t * (hi - lo))
}

impl Solid {
    fn strike(&self, from: Vec3, to: Vec3) -> Option<f32> {
        let (a, b) = (Vec3::from(self.a), Vec3::from(self.b));
        match self.kind {
            Kind::Rod => {
                let Some(axis) = (b - a).try_normalize() else { return flight::strike(from, to, a, self.r) };
                let centre = (a + b) * 0.5;
                let body = cylinder(from - centre, to - centre, axis, a.distance(b) * 0.5, self.r);
                [body, flight::strike(from, to, a, self.r), flight::strike(from, to, b, self.r)]
                    .into_iter().flatten().min_by(f32::total_cmp)
            }
            Kind::Disc => cylinder(from - a, to - a, b, self.t, self.r),
            Kind::Hoop => {
                if self.gap(from).1 <= 0.0 { return Some(0.0); }
                self.hoop_hit(from, to, 0.0, 1.0, from.distance(to) * 0.5)
            }
        }
    }

    // A hoop can cross the same segment twice. Its distance at the midpoint bounds the
    // whole interval, so discard empty halves and visit the nearer half first.
    fn hoop_hit(&self, from: Vec3, to: Vec3, lo: f32, hi: f32, half: f32) -> Option<f32> {
        let mid = (lo + hi) * 0.5;
        if self.gap(from.lerp(to, mid)).1 > half { return None; }
        if half <= 0.00005 || mid == lo || mid == hi { return Some(lo); }
        self.hoop_hit(from, to, lo, mid, half * 0.5)
            .or_else(|| self.hoop_hit(from, to, mid, hi, half * 0.5))
    }
}

// The catalogue test bounds every station, including the far end of each rod.
const REACH: f32 = 300.0;

/// Earliest point on a bolt's path in station space.
pub fn strike(harbour: Harbour, from: Vec3, to: Vec3) -> Option<f32> {
    if from.length_squared() > REACH * REACH {
        flight::strike(from, to, Vec3::ZERO, REACH)?;
    }
    of(harbour).iter().filter_map(|s| s.strike(from, to)).min_by(f32::total_cmp)
}

/// The surface of the station nearest to `p`: the way out, and the distance.
pub fn nearest(harbour: Harbour, p: Vec3) -> (Vec3, f32) {
    of(harbour).iter().map(|s| s.gap(p)).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((Vec3::Y, f32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_are_what_a_ruler_would_say() {
        let rod = Solid { kind: Kind::Rod, a: [0.0, 0.0, -10.0], b: [0.0, 0.0, 10.0], r: 2.0, t: 0.0 };
        assert_eq!(rod.gap(Vec3::new(5.0, 0.0, 3.0)), (Vec3::X, 3.0));
        assert_eq!(rod.gap(Vec3::new(0.0, 0.0, 15.0)), (Vec3::Z, 3.0));
        let hoop = Solid { kind: Kind::Hoop, a: [0.0; 3], b: [0.0, 1.0, 0.0], r: 10.0, t: 1.0 };
        assert_eq!(hoop.gap(Vec3::new(13.0, 0.0, 0.0)), (Vec3::X, 2.0));
        assert_eq!(hoop.gap(Vec3::ZERO).1, 9.0);
        let disc = Solid { kind: Kind::Disc, a: [0.0; 3], b: [0.0, 1.0, 0.0], r: 10.0, t: 1.0 };
        assert_eq!(disc.gap(Vec3::new(4.0, 5.0, 0.0)), (Vec3::Y, 4.0));
        assert_eq!(disc.gap(Vec3::new(14.0, 0.0, 0.0)), (Vec3::X, 4.0));
        assert_eq!(disc.gap(Vec3::new(4.0, -0.5, 0.0)), (Vec3::NEG_Y, -0.5));
    }

    #[test]
    fn bolts_meet_faces_rims_and_round_ends_without_filling_the_hoop() {
        let rod = Solid { kind: Kind::Rod, a: [0.0, 0.0, -10.0], b: [0.0, 0.0, 10.0], r: 2.0, t: 0.0 };
        let disc = Solid { kind: Kind::Disc, a: [0.0; 3], b: [0.0, 1.0, 0.0], r: 10.0, t: 1.0 };
        let hoop = Solid { kind: Kind::Hoop, ..disc };
        for (shape, a, b, t) in [
            (rod, Vec3::X * 10.0, Vec3::ZERO, 0.8),
            (rod, Vec3::Z * 20.0, Vec3::ZERO, 0.4),
            (rod, Vec3::ZERO, Vec3::ZERO, 0.0),
            (disc, Vec3::Y * 4.0, Vec3::NEG_Y * 4.0, 0.375),
            (disc, Vec3::X * 20.0, Vec3::ZERO, 0.5),
            (disc, Vec3::Y * 2.0, Vec3::Y, 1.0),
            (hoop, Vec3::NEG_X * 20.0, Vec3::X * 20.0, 0.225),
            (hoop, Vec3::ZERO, Vec3::X * 10.0, 0.9),
            (hoop, Vec3::X * 10.0, Vec3::ZERO, 0.0),
        ] {
            let hit = shape.strike(a, b).unwrap();
            assert!((hit - t).abs() < 0.0001, "{shape:?}: {hit} != {t}");
        }
        assert!(hoop.strike(Vec3::Y * 20.0, Vec3::NEG_Y * 20.0).is_none());
        assert!(disc.strike(Vec3::Y * 2.0, Vec3::new(8.0, 2.0, 0.0)).is_none());
        assert!(rod.strike(Vec3::X * 3.0, Vec3::new(3.0, 0.0, 20.0)).is_none());
    }

    /// Pilots know one lane and one cradle. No station may have anything in the way.
    #[test]
    fn every_station_leaves_the_lane_and_the_cradle_free() {
        for name in SOLIDS.keys() {
            assert!(Harbour::ALL.iter().any(|h| h.file() == name), "unexpected station solids {name}");
        }
        for h in Harbour::ALL {
            assert!(SOLIDS.contains_key(h.file()), "missing station solids for {}", h.file());
            assert!(!of(h).is_empty(), "{h:?}");
            assert_eq!(strike(h, Vec3::NEG_Z * 1140.0, Vec3::NEG_Z * 140.0), None, "{h:?}");
            for i in 0..200 {
                let z = -140.0 - i as f32 * 5.0;
                let (_, gap) = nearest(h, Vec3::new(0.0, 0.0, z));
                assert!(gap > 12.0, "{h:?}: {gap} m of room at {z}");
            }
            // Others keep this far from the middle when they fly past.
            for s in of(h) {
                let a = Vec3::from(s.a).length();
                let far = match s.kind {
                    Kind::Rod => a.max(Vec3::from(s.b).length()) + s.r,
                    Kind::Disc | Kind::Hoop => a + s.r + s.t,
                };
                assert!(far < REACH, "{h:?} reaches out to {far}");
            }
        }
    }
}
