//! Compiled hulls, handling, hardpoints and weapon balance. A design has no pilot or faction.

use bevy::math::Vec3;
use crate::flight::Handling;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShipId {
    #[default]
    #[serde(rename = "saltwing")]
    Saltwing,
    #[serde(rename = "burr")]
    Burr,
    #[serde(rename = "lantern")]
    Lantern,
    #[serde(rename = "drayman")]
    Drayman,
    #[serde(rename = "snare")]
    Snare,
    #[serde(rename = "moth")]
    Moth,
    #[serde(rename = "rampart")]
    Rampart,
    #[serde(rename = "reeds")]
    Reeds,
    #[serde(rename = "coil")]
    Coil,
    #[serde(rename = "shard")]
    Shard,
}

pub enum Exhaust { Blue, Ember, Teal, Amber }

pub struct Design {
    pub model: &'static str,
    pub preview: f32,
    pub plating: f32,
    pub handling: Handling,
    pub hull: f32,
    pub radius: f32,
    pub shield: f32,
    pub shield_skill: f32,
    pub damage: f32,
    pub damage_skill: f32,
    pub reload: f32,
    pub muzzles: &'static [Vec3],
    pub nozzles: Vec<(Vec3, f32)>,
    pub exhaust: Exhaust,
}

pub const SALTWING: Handling = Handling { speed: 160.0, boost: 340.0, accel: 95.0, turn: Vec3::new(1.15, 0.75, 2.3), snap: 5.0 };

const SALTWING_GUNS: [Vec3; 2] = [Vec3::new(1.86, -0.48, -5.2), Vec3::new(-1.86, -0.48, -5.2)];
const SNARE_GUNS: [Vec3; 2] = [Vec3::new(1.66, -0.44, -5.9), Vec3::new(-1.66, -0.44, -5.9)];
const RAMPART_GUNS: [Vec3; 4] = [Vec3::new(3.05, -0.60, -6.9), Vec3::new(-3.05, -0.92, -6.9), Vec3::new(3.05, -0.92, -6.9), Vec3::new(-3.05, -0.60, -6.9)];
const SHARD_GUNS: [Vec3; 1] = [Vec3::new(0.0, 0.0, -4.2)];
const BURR_GUNS: [Vec3; 1] = [Vec3::new(0.0, 0.0, -3.0)];
const LANTERN_GUNS: [Vec3; 2] = [Vec3::new(1.45, -0.5, -6.6), Vec3::new(-1.45, -0.5, -6.6)];

impl ShipId {
    pub const ALL: [Self; 10] = [Self::Saltwing, Self::Burr, Self::Lantern, Self::Drayman, Self::Snare, Self::Moth, Self::Rampart, Self::Reeds, Self::Coil, Self::Shard];

    pub fn design(self) -> &'static Design {
        static DESIGNS: LazyLock<[Design; ShipId::ALL.len()]> = LazyLock::new(|| ShipId::ALL.map(ShipId::build));
        &DESIGNS[self as usize]
    }

    fn build(self) -> Design {
        match self {
            Self::Saltwing => Design {
                model: "saltwing", preview: 11.0, plating: 1.0,
                handling: SALTWING,
                hull: 100.0, radius: 5.5, shield: 80.0, shield_skill: 0.0,
                damage: 9.0, damage_skill: 0.0, reload: 0.11, muzzles: &SALTWING_GUNS,
                exhaust: Exhaust::Blue, nozzles: vec![(Vec3::new(-0.95, 0.12, 5.62), 0.52), (Vec3::new(0.95, 0.12, 5.62), 0.52), (Vec3::new(-1.62, 0.95, 5.5), 0.30), (Vec3::new(1.62, 0.95, 5.64), 0.39)],
            },
            Self::Burr => Design {
                model: "burr", preview: 9.0, plating: 1.0,
                handling: Handling { speed: 150.0, boost: 260.0, accel: 85.0, turn: Vec3::new(1.05, 0.9, 2.6), snap: 4.0 },
                hull: 52.0, radius: 4.4, shield: 26.0, shield_skill: 30.0,
                damage: 5.0, damage_skill: 3.0, reload: 0.26, muzzles: &BURR_GUNS,
                exhaust: Exhaust::Ember, nozzles: {
                    let mut n = vec![(Vec3::new(0.0, 0.0, 2.7), 0.5)];
                    n.extend((0..3).map(|k| {
                        let a = std::f32::consts::TAU * k as f32 / 3.0 + std::f32::consts::FRAC_PI_2;
                        (Vec3::new(a.cos() * 1.75, a.sin() * 1.75, 2.5), 0.33)
                    }));
                    n
                },
            },
            Self::Lantern => Design {
                model: "lantern", preview: 11.0, plating: 1.0,
                handling: Handling { speed: 175.0, boost: 320.0, accel: 100.0, turn: Vec3::new(1.1, 0.9, 2.0), snap: 4.5 },
                hull: 130.0, radius: 5.5, shield: 120.0, shield_skill: 0.0,
                damage: 10.0, damage_skill: 0.0, reload: 0.18, muzzles: &LANTERN_GUNS,
                exhaust: Exhaust::Teal, nozzles: [(0.85, 1.05), (-0.85, 1.05), (0.85, -0.75), (-0.85, -0.75)].map(|(x, y)| (Vec3::new(x, y, 4.8), 0.38)).to_vec(),
            },
            Self::Drayman => Design {
                model: "drayman", preview: 27.0, plating: 2.4,
                handling: Handling { speed: 55.0, boost: 70.0, accel: 12.0, turn: Vec3::new(0.16, 0.16, 0.2), snap: 1.2 },
                hull: 260.0, radius: 13.0, shield: 60.0, shield_skill: 0.0,
                damage: 0.0, damage_skill: 0.0, reload: 1.0, muzzles: &[],
                exhaust: Exhaust::Blue, nozzles: (0..5).map(|k| std::f32::consts::TAU * k as f32 / 5.0 + 0.3).map(|a| (Vec3::new(a.cos() * 1.55, a.sin() * 1.55, 14.4), 0.6)).collect(),
            },
            Self::Snare => Design {
                model: "snare", preview: 12.0, plating: 1.0,
                handling: Handling { speed: 165.0, boost: 300.0, accel: 92.0, turn: Vec3::new(1.05, 0.85, 2.2), snap: 4.5 },
                hull: 105.0, radius: 5.2, shield: 90.0, shield_skill: 60.0,
                damage: 7.0, damage_skill: 3.0, reload: 0.17, muzzles: &SNARE_GUNS,
                exhaust: Exhaust::Amber, nozzles: vec![(Vec3::new(-0.72, 0.02, 5.44), 0.50), (Vec3::new(0.72, 0.02, 5.44), 0.50)],
            },
            Self::Moth => Design {
                model: "moth", preview: 12.0, plating: 1.0,
                handling: Handling { speed: 120.0, boost: 330.0, accel: 85.0, turn: Vec3::new(0.9, 0.8, 1.8), snap: 4.0 },
                hull: 85.0, radius: 5.6, shield: 90.0, shield_skill: 0.0,
                damage: 0.0, damage_skill: 0.0, reload: 1.0, muzzles: &[],
                exhaust: Exhaust::Blue, nozzles: (0..4).map(|k| (Vec3::new(-0.84 + k as f32 * 0.56, 0.02, 3.62), 0.22)).collect(),
            },
            Self::Rampart => Design {
                model: "rampart", preview: 16.0, plating: 1.5,
                handling: Handling { speed: 85.0, boost: 140.0, accel: 30.0, turn: Vec3::new(0.42, 0.36, 0.6), snap: 2.0 },
                hull: 420.0, radius: 8.5, shield: 260.0, shield_skill: 0.0,
                damage: 12.0, damage_skill: 0.0, reload: 0.15, muzzles: &RAMPART_GUNS,
                exhaust: Exhaust::Blue, nozzles: [(0.82, 0.62), (-0.82, 0.62), (0.82, -0.62), (-0.82, -0.62)].map(|(x, y)| (Vec3::new(x, y, 8.1), 0.55)).to_vec(),
            },
            Self::Reeds => Design {
                model: "reeds", preview: 10.0, plating: 1.0,
                handling: Handling { speed: 26.0, boost: 26.0, accel: 10.0, turn: Vec3::new(0.2, 0.2, 0.5), snap: 1.0 },
                hull: 60.0, radius: 5.0, shield: 0.0, shield_skill: 0.0,
                damage: 0.0, damage_skill: 0.0, reload: 1.0, muzzles: &[],
                exhaust: Exhaust::Blue, nozzles: vec![],
            },
            Self::Coil => Design {
                model: "coil", preview: 9.0, plating: 1.0,
                handling: Handling { speed: 70.0, boost: 70.0, accel: 18.0, turn: Vec3::new(0.5, 0.5, 0.4), snap: 1.4 },
                hull: 500.0, radius: 5.0, shield: 0.0, shield_skill: 0.0,
                damage: 0.0, damage_skill: 0.0, reload: 1.0, muzzles: &[],
                exhaust: Exhaust::Blue, nozzles: vec![],
            },
            Self::Shard => Design {
                model: "shard", preview: 9.0, plating: 1.0,
                handling: Handling { speed: 185.0, boost: 300.0, accel: 115.0, turn: Vec3::new(1.35, 1.2, 3.0), snap: 6.0 },
                hull: 62.0, radius: 4.8, shield: 70.0, shield_skill: 0.0,
                damage: 6.0, damage_skill: 2.0, reload: 0.24, muzzles: &SHARD_GUNS,
                exhaust: Exhaust::Blue, nozzles: vec![],
            },
        }
    }
}
