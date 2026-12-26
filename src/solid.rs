//! Where the stations are solid. The shapes are written by `tools/stations.py` next to the models.

use crate::galaxy::Harbour;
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

static SOLIDS: LazyLock<HashMap<String, Vec<Solid>>> = LazyLock::new(|| serde_json::from_str(include_str!("../assets/models/solids.json")).expect("solids.json is written by the model build"));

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

    /// Pilots know one lane and one cradle. No station may have anything in the way.
    #[test]
    fn every_station_leaves_the_lane_and_the_cradle_free() {
        for h in Harbour::ALL {
            assert!(!of(h).is_empty(), "{h:?}");
            for i in 0..200 {
                let z = -140.0 - i as f32 * 5.0;
                let (_, gap) = nearest(h, Vec3::new(0.0, 0.0, z));
                assert!(gap > 12.0, "{h:?}: {gap} m of room at {z}");
            }
            // Others keep this far from the middle when they fly past.
            for s in of(h) {
                let far = Vec3::from(s.a).length() + s.r;
                assert!(far < 260.0, "{h:?} reaches out to {far}");
            }
        }
    }
}
