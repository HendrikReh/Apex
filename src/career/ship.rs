//! One owned ship. The live combat component takes its initial condition from this record.

use crate::{galaxy::BASE_RANGE, market::{CAPTIVES, GOODS}, ships::ShipId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fitting {
    Hold = 0,
    Lance = 1,
    Shield = 2,
    Drive = 3,
    Radiator = 4,
    Pilot = 5,
}

impl Fitting {
    pub const ALL: [Self; 6] = [Self::Hold, Self::Lance, Self::Shield, Self::Drive, Self::Radiator, Self::Pilot];
    pub fn label(self) -> &'static str {
        ["Longer hold", "Tuned lances", "Second shield loop", "Deep drive", "Wide radiators", "Berthing pilot"][self as usize]
    }
    pub fn blurb(self) -> &'static str {
        [
            "Room for 12 more crates.",
            "Each hit does a third more damage.",
            "Half as much shield again.",
            "Jumps reach 2 light years further.",
            "Lances cool faster.",
            "Flies the last stretch into the cradle for you.",
        ][self as usize]
    }
    pub fn tiers(self) -> u8 {
        [3, 3, 3, 2, 2, 1][self as usize]
    }
    pub fn price(self, owned: u8) -> i64 {
        [1_800, 3_200, 2_800, 5_500, 2_200, 1_500][self as usize] * (owned as i64 + 1) * (owned as i64 + 1)
    }
}

pub(super) fn capacity(tier: u8) -> u32 { 16 + 12 * tier as u32 }
pub(super) fn tank(tier: u8) -> f32 { BASE_RANGE + 2.0 * tier as f32 }

#[derive(Clone, Debug, Serialize)]
pub struct OwnedShip {
    #[serde(rename = "ship", default)]
    pub(super) design: ShipId,
    pub fuel: f32,
    pub(super) hull: f32,
    pub hold: [u32; GOODS.len()],
    /// Included in the hold, but never in the cost or fine for purchased captives.
    #[serde(default)]
    pub(super) rescued: u32,
    /// Total paid for what is in the hold, per good.
    pub(super) paid: [i64; GOODS.len()],
    pub(super) fittings: [u8; 6],
}

impl Default for OwnedShip {
    fn default() -> Self {
        Self {
            design: ShipId::Saltwing, fuel: tank(0), hull: 1.0,
            hold: [0; GOODS.len()], rescued: 0, paid: [0; GOODS.len()], fittings: [0; 6],
        }
    }
}

impl OwnedShip {
    pub fn design_id(&self) -> ShipId { self.design }
    pub fn stored_hull(&self) -> f32 { self.hull }

    pub fn fitted(&self, f: Fitting) -> u8 {
        self.fittings[f as usize]
    }
    pub fn space(&self) -> u32 {
        capacity(self.fitted(Fitting::Hold))
    }
    pub fn loaded(&self) -> u32 {
        self.hold.iter().sum()
    }
    pub fn range(&self) -> f32 {
        tank(self.fitted(Fitting::Drive))
    }
    pub fn rescued(&self) -> u32 { self.rescued }

    pub(super) fn liable(&self, good: usize) -> u32 {
        GOODS[good].confiscated(self.hold[good], self.rescued)
    }

    /// Purchased captives sell first. Their cost stays with them until the last sale.
    pub fn cost(&self, good: usize) -> Option<i64> {
        let n = self.hold[good];
        if n == 0 { return None; }
        let count = if good == CAPTIVES { n - self.rescued } else { n };
        Some(self.paid[good].checked_div(count as i64).unwrap_or(0))
    }
    pub fn smuggling(&self) -> bool {
        (0..GOODS.len()).any(|k| self.liable(k) > 0)
    }
}
