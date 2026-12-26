//! What things cost, and why hauling them pays.

use crate::galaxy::{Rng, System};
use serde::{Deserialize, Serialize};

pub struct Good {
    pub name: &'static str,
    base: f32,
    /// Usual stock at a station that neither makes nor lacks it.
    usual: f32,
    /// What the wardens charge for a crate of it. Nothing for honest cargo.
    pub fine: i64,
    /// Nobody sells it openly where there is more order than this.
    shy: f32,
    /// Per trade, in `Trade::ALL` order: below 0 is made here, above 0 is wanted here.
    pull: [i8; 6],
}

const fn good(name: &'static str, base: f32, usual: f32, pull: [i8; 6]) -> Good {
    Good { name, base, usual, fine: 0, shy: 2.0, pull }
}

impl Good {
    pub fn illicit(&self) -> bool {
        self.fine > 0
    }
}

pub const GOODS: [Good; 15] = [
    //                                      Qua Orc Fou Cis Arc Out
    good("Cistern ice", 14.0, 60.0, [1, 1, 1, -2, 0, 1]),
    good("Kelp flour", 22.0, 55.0, [2, -2, 1, 0, 1, 1]),
    good("Vat protein", 38.0, 45.0, [1, -1, 1, 1, 0, 2]),
    good("Loomcloth", 52.0, 40.0, [1, -1, 0, 1, 1, 1]),
    good("Raw ore", 30.0, 70.0, [-2, 0, 2, 0, 0, 0]),
    good("Hull plate", 88.0, 36.0, [0, 1, -1, 1, 0, 2]),
    good("Reactor salt", 130.0, 26.0, [-2, 0, 2, 1, 1, 1]),
    good("Servo sets", 210.0, 22.0, [1, 2, -2, 1, 0, 1]),
    good("Field medicine", 290.0, 16.0, [1, 0, 1, 1, -1, 2]),
    good("Ship's brandy", 340.0, 14.0, [1, -1, 0, -1, 2, 1]),
    good("Memory glass", 620.0, 9.0, [0, 1, 1, 0, -2, 0]),
    Good { name: "Unstamped crates", base: 780.0, usual: 6.0, fine: 350, shy: 0.75, pull: [0, 1, 1, 0, 2, -2] },
    // New goods go to the end: saved careers list their hold in this order.
    Good { name: "Hushdust", base: 430.0, usual: 9.0, fine: 450, shy: 0.55, pull: [1, -2, 1, -1, 2, 0] },
    Good { name: "Stolen lances", base: 1_050.0, usual: 5.0, fine: 800, shy: 0.55, pull: [1, 1, -2, 0, -1, 2] },
    Good { name: "Captives", base: 1_500.0, usual: 4.0, fine: 2_000, shy: LAWLESS, pull: [2, 0, 1, 0, 0, -1] },
];

pub const ICE: usize = 0;
pub const GLASS: usize = 10;
pub const UNSTAMPED: usize = 11;
pub const HUSHDUST: usize = 12;
pub const LANCES: usize = 13;
/// People. The only cargo that can be set free, and the only one that no decent station will take money for.
pub const CAPTIVES: usize = 14;
/// Below this order there are no wardens, and nobody to report anything to.
pub const LAWLESS: f32 = 0.2;

/// The station keeps this share of every sale.
const CUT: f32 = 0.05;
/// Days for a station to restock halfway after trading with you.
const RECOVERY: f32 = 4.0;

/// How far your trades have moved a station's stock from normal.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Shift {
    pub system: usize,
    pub good: usize,
    pub amount: f32,
    pub day: f32,
}

/// One station's counter on one day.
pub struct Counter<'a> {
    pub system: &'a System,
    pub index: usize,
    pub day: f32,
}

impl Counter<'_> {
    /// Whether anyone here buys it. A back door can be found everywhere, except for people.
    pub fn takes(&self, good: usize) -> bool {
        good != CAPTIVES || self.system.order < LAWLESS
    }

    fn normal(&self, good: usize) -> f32 {
        let g = &GOODS[good];
        if self.system.order >= g.shy {
            return 0.0;
        }
        let pull = g.pull[self.system.trade as usize] as f32;
        let mut rng = Rng::new(self.system.seed ^ (good as u64) << 32 ^ (self.day / 3.0) as u64);
        (g.usual * (1.0 - pull * 0.42) * rng.range(0.75, 1.25)).round().max(0.0)
    }

    pub fn stock(&self, good: usize, shifts: &[Shift]) -> u32 {
        let moved: f32 = shifts
            .iter()
            .filter(|s| s.system == self.index && s.good == good)
            .map(|s| s.amount * 0.5f32.powf((self.day - s.day).max(0.0) / RECOVERY))
            .sum();
        (self.normal(good) + moved).round().max(0.0) as u32
    }

    /// Price of the next unit when `stock` units are on the shelf. Falls as the shelf fills.
    fn price(&self, good: usize, stock: u32) -> f32 {
        let g = &GOODS[good];
        let pull = g.pull[self.system.trade as usize] as f32;
        let mut rng = Rng::new(self.system.seed.rotate_left(17) ^ good as u64 ^ ((self.day / 3.0) as u64) << 40);
        let glut = (stock as f32 / g.usual.max(1.0)).min(4.0);
        // The better a place is watched, the more its back doors pay.
        let risk = if g.illicit() { 0.85 + 0.55 * self.system.order } else { 1.0 };
        g.base * risk * (1.0 + pull * 0.19) * rng.range(0.90, 1.10) * (1.24 - 0.24 * glut).max(0.35)
    }

    /// What one unit costs you now.
    pub fn ask(&self, good: usize, shifts: &[Shift]) -> i64 {
        self.price(good, self.stock(good, shifts)).ceil() as i64
    }

    /// What one unit earns you now. Priced as if already on the shelf, so buying
    /// and selling back can never make money.
    pub fn bid(&self, good: usize, shifts: &[Shift]) -> i64 {
        (self.price(good, self.stock(good, shifts) + 1) * (1.0 - CUT)).floor().max(1.0) as i64
    }
}

/// Records a trade, folding older shifts of the same good into one entry.
pub fn shift(shifts: &mut Vec<Shift>, system: usize, good: usize, amount: f32, day: f32) {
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
            for good in 0..GOODS.len() {
                let (mut shifts, mut purse) = (Vec::new(), 0);
                let n = c.stock(good, &shifts).min(20);
                for _ in 0..n {
                    purse -= c.ask(good, &shifts);
                    shift(&mut shifts, index, good, -1.0, c.day);
                }
                for _ in 0..n {
                    purse += c.bid(good, &shifts);
                    shift(&mut shifts, index, good, 1.0, c.day);
                }
                assert!(purse <= 0, "{} at {} earns {purse}", GOODS[good].name, system.name);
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
                for k in (0..GOODS.len()).filter(|&k| !GOODS[k].illicit() && home.stock(k, &[]) > 0) {
                    best = best.max(there.bid(k, &[]) as f32 / home.ask(k, &[]) as f32);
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
                    assert_eq!(c.stock(k, &[]), 0, "{} openly at {}", GOODS[k].name, c.system.name);
                    if c.takes(k) {
                        light.push(c.bid(k, &[]));
                    }
                } else if c.stock(k, &[]) > 0 {
                    dark.push(c.ask(k, &[]));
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
    fn shelves_recover() {
        let g = Galaxy::new(1, 10);
        let mut shifts = Vec::new();
        shift(&mut shifts, 0, 1, -20.0, 0.0);
        let at = |day| Counter { system: &g.systems[0], index: 0, day }.stock(1, &shifts);
        assert!(at(0.0) < at(2.9), "{} then {}", at(0.0), at(2.9));
    }
}
