//! What things cost, and why hauling them pays.

use crate::galaxy::{Rng, System, SystemId};
use serde::{Deserialize, Serialize};

/// Only the legacy hold, cost and stock arrays use these numbers.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(usize)]
pub enum GoodId {
    Ice = 0,
    Flour = 1,
    Protein = 2,
    Cloth = 3,
    Ore = 4,
    Plate = 5,
    Salt = 6,
    Servos = 7,
    Medicine = 8,
    Brandy = 9,
    Glass = 10,
    Unstamped = 11,
    Hushdust = 12,
    Lances = 13,
    Captives = 14,
}

impl GoodId {
    pub const fn slot(self) -> usize { self as usize }
}

#[derive(Clone, Copy)]
pub struct Good {
    pub id: GoodId,
    pub container: &'static str,
    pub name: &'static str,
    base: f32,
    /// Usual stock at a station that neither makes nor lacks it.
    usual: f32,
    policy: Policy,
    /// What the wardens charge per confiscated unit.
    pub fine: i64,
    /// Open sales stop at this level of order.
    shy: f32,
    /// Per trade, in `Trade::ALL` order: below 0 is made here, above 0 is wanted here.
    pull: [i8; 6],
}

const fn good(id: GoodId, container: &'static str, name: &'static str, base: f32, usual: f32, pull: [i8; 6]) -> Good {
    Good { id, container, name, base, usual, policy: Policy::Open, fine: 0, shy: 2.0, pull }
}

#[derive(Clone, Copy, PartialEq)]
enum Policy { Open, Restricted, People }

impl Good {
    pub fn illicit(&self) -> bool { self.policy != Policy::Open }
    pub fn confiscated(&self, held: u32, rescued: u32) -> u32 {
        match self.policy {
            Policy::Open => 0,
            Policy::Restricted => held,
            Policy::People => held - rescued,
        }
    }
    pub fn can_dump(&self) -> bool { self.policy == Policy::Restricted }
    pub fn can_release(&self, order: f32) -> bool { self.policy == Policy::People && order >= LAWLESS }
}

pub const GOODS: [Good; 15] = [
    //                                      Qua Orc Fou Cis Arc Out
    good(GoodId::Ice, "frost", "Cistern ice", 14.0, 60.0, [1, 1, 1, -2, 0, 1]),
    good(GoodId::Flour, "larder", "Kelp flour", 22.0, 55.0, [2, -2, 1, 0, 1, 1]),
    good(GoodId::Protein, "vat", "Vat protein", 38.0, 45.0, [1, -1, 1, 1, 0, 2]),
    good(GoodId::Cloth, "bales", "Loomcloth", 52.0, 40.0, [1, -1, 0, 1, 1, 1]),
    good(GoodId::Ore, "skip", "Raw ore", 30.0, 70.0, [-2, 0, 2, 0, 0, 0]),
    good(GoodId::Plate, "plates", "Hull plate", 88.0, 36.0, [0, 1, -1, 1, 0, 2]),
    good(GoodId::Salt, "cask", "Reactor salt", 130.0, 26.0, [-2, 0, 2, 1, 1, 1]),
    good(GoodId::Servos, "crate", "Servo sets", 210.0, 22.0, [1, 2, -2, 1, 0, 1]),
    good(GoodId::Medicine, "medic", "Field medicine", 290.0, 16.0, [1, 0, 1, 1, -1, 2]),
    good(GoodId::Brandy, "barrels", "Ship's brandy", 340.0, 14.0, [1, -1, 0, -1, 2, 1]),
    good(GoodId::Glass, "vitrine", "Memory glass", 620.0, 9.0, [0, 1, 1, 0, -2, 0]),
    Good { id: GoodId::Unstamped, policy: Policy::Restricted, container: "blank", name: "Unstamped crates", base: 780.0, usual: 6.0, fine: 350, shy: 0.75, pull: [0, 1, 1, 0, 2, -2] },
    // New goods go to the end: saved careers list their hold in this order.
    Good { id: GoodId::Hushdust, policy: Policy::Restricted, container: "drums", name: "Hushdust", base: 430.0, usual: 9.0, fine: 450, shy: 0.55, pull: [1, -2, 1, -1, 2, 0] },
    Good { id: GoodId::Lances, policy: Policy::Restricted, container: "longcase", name: "Stolen lances", base: 1_050.0, usual: 5.0, fine: 800, shy: 0.55, pull: [1, 1, -2, 0, -1, 2] },
    Good { id: GoodId::Captives, policy: Policy::People, container: "berth", name: "Captives", base: 1_500.0, usual: 4.0, fine: 2_000, shy: LAWLESS, pull: [2, 0, 1, 0, 0, -1] },
];

pub const ICE: usize = GoodId::Ice.slot();
pub const GLASS: usize = GoodId::Glass.slot();
pub const UNSTAMPED: usize = GoodId::Unstamped.slot();
pub const HUSHDUST: usize = GoodId::Hushdust.slot();
pub const LANCES: usize = GoodId::Lances.slot();
/// People. The only cargo that can be set free, and the only one that no decent station will take money for.
pub const CAPTIVES: usize = GoodId::Captives.slot();
/// Below this order there are no wardens, and nobody to report anything to.
pub const LAWLESS: f32 = 0.2;

/// The station keeps this share of every sale.
const CUT: f32 = 0.05;
/// Days for a station to restock halfway after trading with you.
const RECOVERY: f32 = 4.0;

/// How far your trades have moved a station's stock from normal.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Shift {
    pub system: SystemId,
    #[serde(with = "legacy_good")]
    pub good: GoodId,
    pub amount: f32,
    pub day: f32,
}

// Existing shifts use the same numeric slots as the hold. New content uses GoodId directly.
mod legacy_good {
    use super::*;
    pub fn serialize<S: serde::Serializer>(id: &GoodId, s: S) -> Result<S::Ok, S::Error> {
        id.slot().serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<GoodId, D::Error> {
        let slot = usize::deserialize(d)?;
        GOODS.get(slot).map(|g| g.id).ok_or_else(|| serde::de::Error::custom(format!("unknown good slot {slot}")))
    }
}

/// One station's counter on one day.
pub struct Counter<'a> {
    pub system: &'a System,
    pub index: usize,
    pub day: f32,
}

/// A missing price means the counter refuses that direction of trade, regardless of inventory.
pub struct Quote {
    pub stock: u32,
    pub ask: Option<i64>,
    pub bid: Option<i64>,
}

impl Counter<'_> {
    /// Whether anyone here buys it. A back door can be found everywhere, except for people.
    pub fn takes(&self, good: usize) -> bool {
        GOODS[good].policy != Policy::People || self.system.order < LAWLESS
    }

    /// The back door buys cargo even where the counter may never offer it.
    pub fn offers(&self, good: usize) -> bool {
        self.system.order < GOODS[good].shy
    }

    fn normal(&self, good: usize) -> f32 {
        let g = &GOODS[good];
        if !self.offers(good) {
            return 0.0;
        }
        let pull = g.pull[self.system.trade.column()] as f32;
        let mut rng = Rng::new(self.system.seed ^ (good as u64) << 32 ^ (self.day / 3.0) as u64);
        (g.usual * (1.0 - pull * 0.42) * rng.range(0.75, 1.25)).round().max(0.0)
    }

    /// A delivery lowers the next bid even when none of it will be resold.
    fn supply(&self, good: usize, shifts: &[Shift]) -> u32 {
        // A checkpoint has at most one shift per good and system.
        let moved = shifts.iter().find(|s| s.system.0 == self.index && s.good.slot() == good)
            .map_or(0.0, |s| s.amount * 0.5f32.powf((self.day - s.day).max(0.0) / RECOVERY));
        (self.normal(good) + moved).round().max(0.0) as u32
    }

    /// Price of the next unit when `stock` units are on the shelf. Falls as the shelf fills.
    fn price(&self, good: usize, stock: u32) -> f32 {
        let g = &GOODS[good];
        let pull = g.pull[self.system.trade.column()] as f32;
        let mut rng = Rng::new(self.system.seed.rotate_left(17) ^ good as u64 ^ ((self.day / 3.0) as u64) << 40);
        let glut = (stock as f32 / g.usual.max(1.0)).min(4.0);
        // The better a place is watched, the more its back doors pay.
        let risk = if g.illicit() { 0.85 + 0.55 * self.system.order } else { 1.0 };
        g.base * risk * (1.0 + pull * 0.19) * rng.range(0.90, 1.10) * (1.24 - 0.24 * glut).max(0.35)
    }

    /// A smuggler uses the local price even where the station will never stock a crate.
    pub fn whisper(&self, shifts: &[Shift]) -> i64 {
        self.price(UNSTAMPED, self.supply(UNSTAMPED, shifts)).ceil() as i64 * 3 / 4
    }

    /// Look up the shift once. Price a sale as if the crate were already on the shelf.
    pub fn quote(&self, good: usize, shifts: &[Shift]) -> Quote {
        let supply = self.supply(good, shifts);
        let ask = self.offers(good).then(|| self.price(good, supply).ceil() as i64);
        let bid = self.takes(good).then(|| (self.price(good, supply + 1) * (1.0 - CUT)).floor().max(1.0) as i64);
        Quote { stock: if ask.is_some() { supply } else { 0 }, ask, bid }
    }
}

/// Records a trade, folding older shifts of the same good into one entry.
pub fn shift(shifts: &mut Vec<Shift>, system: usize, good: usize, amount: f32, day: f32) {
    let (system, good) = (SystemId(system), GOODS[good].id);
    shifts.retain(|s| day - s.day < RECOVERY * 8.0);
    match shifts.iter_mut().find(|s| s.system == system && s.good == good) {
        Some(s) => {
            s.amount = s.amount * 0.5f32.powf((day - s.day).max(0.0) / RECOVERY) + amount;
            s.day = day;
        }
        None => shifts.push(Shift { system, good, amount, day }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galaxy::Galaxy;

    #[test]
    fn buying_and_selling_back_never_pays() {
        let g = Galaxy::new(1, 80);
        for (index, system) in g.systems.iter().enumerate() {
            let c = Counter { system, index, day: 11.0 };
            for (good, item) in GOODS.iter().enumerate() {
                let (mut shifts, mut purse) = (Vec::new(), 0);
                let n = c.quote(good, &shifts).stock.min(20);
                for _ in 0..n {
                    purse -= c.quote(good, &shifts).ask.unwrap();
                    shift(&mut shifts, index, good, -1.0, c.day);
                }
                for _ in 0..n {
                    purse += c.quote(good, &shifts).bid.unwrap();
                    shift(&mut shifts, index, good, 1.0, c.day);
                }
                assert!(purse <= 0, "{} at {} earns {purse}", item.name, system.name);
            }
        }
    }

    #[test]
    fn there_is_an_honest_living_near_home() {
        for seed in 0..12 {
            let g = Galaxy::new(seed, 240);
            let home = Counter { system: &g.systems[0], index: 0, day: 0.0 };
            let mut best = 0.0f32;
            for to in g.in_range(0, 7.0) {
                let there = Counter { system: &g.systems[to], index: to, day: 1.0 };
                for k in (0..GOODS.len()).filter(|&k| !GOODS[k].illicit() && home.quote(k, &[]).stock > 0) {
                    best = best.max(there.quote(k, &[]).bid.unwrap() as f32 / home.quote(k, &[]).ask.unwrap() as f32);
                }
            }
            assert!(best > 1.10, "seed {seed}: best margin near home is {best}");
        }
    }

    #[test]
    fn contraband_is_bought_in_the_dark_and_pays_in_the_light() {
        let g = Galaxy::new(1984, 240);
        let counters: Vec<_> = g.systems.iter().enumerate().map(|(index, system)| Counter { system, index, day: 0.0 }).collect();
        for k in (0..GOODS.len()).filter(|k| GOODS[*k].illicit()) {
            let (mut dark, mut light) = (vec![], vec![]);
            for c in &counters {
                if c.system.order >= 0.75 {
                    assert_eq!(c.quote(k, &[]).stock, 0, "{} openly at {}", GOODS[k].name, c.system.name);
                    if c.takes(k) {
                        light.push(c.quote(k, &[]).bid.unwrap());
                    }
                } else if c.quote(k, &[]).stock > 0 {
                    dark.push(c.quote(k, &[]).ask.unwrap());
                }
            }
            assert!(!dark.is_empty(), "nobody sells {}", GOODS[k].name);
            if k == CAPTIVES {
                assert!(light.is_empty(), "somebody orderly buys people");
            } else {
                let mean = |v: &[i64]| v.iter().sum::<i64>() / v.len() as i64;
                assert!(mean(&light) > mean(&dark), "{}: {} against {}", GOODS[k].name, mean(&light), mean(&dark));
            }
        }
    }

    #[test]
    fn restrictions_apply_even_to_existing_stock_shifts() {
        let mut g = Galaxy::new(1984, 10);
        let mut shifts = Vec::new();
        for (k, limit) in [(UNSTAMPED, 0.75), (HUSHDUST, 0.55), (LANCES, 0.55), (CAPTIVES, LAWLESS)] {
            shift(&mut shifts, 0, k, 3.0, 0.0);
            for order in [limit - 0.001, limit] {
                g.systems[0].order = order;
                let counter = Counter { system: &g.systems[0], index: 0, day: 0.0 };
                let quote = counter.quote(k, &shifts);
                assert_eq!(quote.ask.is_some(), order < limit);
                assert_eq!(quote.stock > 0, order < limit);
                assert_eq!(quote.bid.is_some(), k != CAPTIVES || order < LAWLESS);
            }
        }
    }

    #[test]
    fn shelves_recover() {
        let g = Galaxy::new(1, 10);
        let mut shifts = Vec::new();
        shift(&mut shifts, 0, 1, -20.0, 0.0);
        let at = |day| Counter { system: &g.systems[0], index: 0, day }.quote(1, &shifts).stock;
        assert!(at(0.0) < at(2.9), "{} then {}", at(0.0), at(2.9));
    }
}

#[cfg(test)]
mod compatibility {
    use super::*;
    use std::collections::HashSet;

    #[derive(Deserialize)]
    struct Row { slot: usize, id: GoodId, container: String }

    fn check(goods: &[Good]) -> Result<(), String> {
        let old: Vec<Row> = serde_json::from_str(include_str!("../tests/fixtures/goods.json")).unwrap();
        let mut ids = HashSet::new();
        let mut containers = HashSet::new();
        for (i, good) in goods.iter().enumerate() {
            if !ids.insert(good.id) { return Err(format!("duplicate good {:?}", good.id)); }
            if good.container.is_empty() { return Err(format!("missing container for {:?}", good.id)); }
            if !containers.insert(good.container) { return Err(format!("duplicate container {}", good.container)); }
            if good.id.slot() != i { return Err(format!("wrong slot {i} for {:?}", good.id)); }
        }
        for row in old {
            let Some(good) = goods.get(row.slot) else { return Err(format!("missing {:?}", row.id)) };
            if good.id != row.id || good.container != row.container {
                return Err(format!("slot {} must remain {:?} in {}", row.slot, row.id, row.container));
            }
        }
        Ok(())
    }

    #[test]
    fn legacy_goods_keep_slots_and_containers_across_label_changes() {
        check(&GOODS).unwrap();
        let mut renamed = GOODS;
        renamed[1].name = "A different name";
        check(&renamed).unwrap();
        let life = crate::career::disk::decode(include_bytes!("../tests/fixtures/apex-0.1.0.json")).unwrap();
        let raw: serde_json::Value = serde_json::from_slice(include_bytes!("../tests/fixtures/apex-0.1.0.json")).unwrap();
        for g in renamed {
            let i = g.id.slot();
            assert_eq!(life.ship.hold[i] as u64, raw["hold"][i].as_u64().unwrap());
        }
    }

    #[test]
    fn broken_catalogues_identify_the_bad_mapping() {
        let mut bad = GOODS;
        bad[1].id = bad[0].id;
        assert_eq!(check(&bad).unwrap_err(), "duplicate good Ice");
        bad = GOODS;
        bad[2].container = "";
        assert_eq!(check(&bad).unwrap_err(), "missing container for Protein");
        assert_eq!(check(&GOODS[..14]).unwrap_err(), "missing Captives");
        bad[2].container = bad[1].container;
        assert_eq!(check(&bad).unwrap_err(), "duplicate container larder");
    }
}
