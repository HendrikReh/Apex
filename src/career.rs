//! The player's life so far: purse, hold, ship and record. This is what gets saved.

use crate::{
    galaxy::{BASE_RANGE, Galaxy, HOME},
    market::{Counter, GOODS, Shift, shift},
};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

pub const SAVE_VERSION: u32 = 1;
pub const SYSTEMS: usize = 240;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fitting {
    Hold,
    Lance,
    Shield,
    Drive,
    Radiator,
    Pilot,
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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Record {
    pub jumps: u32,
    pub berths: u32,
    pub raiders: u32,
    pub profit: i64,
    pub crates_sold: u32,
    pub visited: Vec<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Career {
    pub version: u32,
    pub seed: u64,
    pub credits: i64,
    pub system: usize,
    pub day: f32,
    pub fuel: f32,
    pub hull: f32,
    pub hold: [u32; GOODS.len()],
    /// Total paid for what is in the hold, per good.
    paid: [i64; GOODS.len()],
    fittings: [u8; 6],
    pub shifts: Vec<Shift>,
    pub record: Record,
    pub trained: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Credits,
    Space,
    SoldOut,
    NothingToSell,
    Fuel,
    Range,
    Fitted,
}

impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Self::Credits => "Not enough credits.",
            Self::Space => "The hold is full.",
            Self::SoldOut => "The station has none left.",
            Self::NothingToSell => "You have none to sell.",
            Self::Fuel => "Not enough fuel. Refuel at a station.",
            Self::Range => "Out of range of your drive.",
            Self::Fitted => "Already fitted as far as it goes.",
        }
    }
}

const RANKS: [(i64, &str); 7] = [
    (0, "Unlisted"),
    (15, "Deckhand"),
    (60, "Tallyhand"),
    (180, "Lane runner"),
    (450, "Pathwright"),
    (1_100, "Driftmaster"),
    (2_500, "Apex"),
];

impl Career {
    pub fn new(seed: u64) -> Self {
        Self {
            version: SAVE_VERSION,
            seed,
            credits: 600,
            system: HOME,
            day: 0.0,
            fuel: BASE_RANGE,
            hull: 1.0,
            hold: [0; GOODS.len()],
            paid: [0; GOODS.len()],
            fittings: [0; 6],
            shifts: Vec::new(),
            record: Record { visited: vec![HOME], ..Default::default() },
            trained: false,
        }
    }

    pub fn fitted(&self, f: Fitting) -> u8 {
        self.fittings[f as usize]
    }
    pub fn space(&self) -> u32 {
        16 + 12 * self.fitted(Fitting::Hold) as u32
    }
    pub fn loaded(&self) -> u32 {
        self.hold.iter().sum()
    }
    pub fn range(&self) -> f32 {
        BASE_RANGE + 2.0 * self.fitted(Fitting::Drive) as f32
    }
    /// Average paid per unit, for showing profit at the counter.
    pub fn cost(&self, good: usize) -> Option<i64> {
        (self.hold[good] > 0).then(|| self.paid[good] / self.hold[good] as i64)
    }
    pub fn smuggling(&self) -> bool {
        GOODS.iter().zip(self.hold).any(|(g, n)| g.illicit && n > 0)
    }

    pub fn score(&self) -> i64 {
        let r = &self.record;
        r.profit.max(0) / 150 + r.raiders as i64 * 8 + r.jumps as i64 * 2 + r.visited.len() as i64 * 3 - 3
    }
    pub fn rank(&self) -> &'static str {
        RANKS.iter().rev().find(|(need, _)| self.score() >= *need).map_or(RANKS[0].1, |r| r.1)
    }
    /// The next rank and how far along the way there you are.
    pub fn next_rank(&self) -> Option<(&'static str, f32)> {
        let i = RANKS.iter().position(|(need, _)| *need > self.score())?;
        let (from, to) = (RANKS[i - 1].0, RANKS[i].0);
        Some((RANKS[i].1, (self.score() - from) as f32 / (to - from) as f32))
    }
    /// The top rank may retire, which is the good ending.
    pub fn may_retire(&self) -> bool {
        self.next_rank().is_none()
    }

    pub fn buy(&mut self, galaxy: &Galaxy, good: usize) -> Result<i64, Refusal> {
        let counter = Counter { system: &galaxy.systems[self.system], index: self.system, day: self.day };
        let price = counter.ask(good, &self.shifts);
        if counter.stock(good, &self.shifts) == 0 {
            return Err(Refusal::SoldOut);
        }
        if self.loaded() >= self.space() {
            return Err(Refusal::Space);
        }
        if self.credits < price {
            return Err(Refusal::Credits);
        }
        self.credits -= price;
        self.hold[good] += 1;
        self.paid[good] += price;
        shift(&mut self.shifts, self.system, good, -1.0, self.day);
        Ok(price)
    }

    pub fn sell(&mut self, galaxy: &Galaxy, good: usize) -> Result<i64, Refusal> {
        let cost = self.cost(good).ok_or(Refusal::NothingToSell)?;
        let counter = Counter { system: &galaxy.systems[self.system], index: self.system, day: self.day };
        let price = counter.bid(good, &self.shifts);
        self.credits += price;
        self.hold[good] -= 1;
        self.paid[good] = if self.hold[good] == 0 { 0 } else { self.paid[good] - cost };
        self.record.profit += price - cost;
        self.record.crates_sold += 1;
        shift(&mut self.shifts, self.system, good, 1.0, self.day);
        Ok(price)
    }

    /// Takes a drifting crate aboard. Salvage costs nothing.
    pub fn scoop(&mut self, good: usize) -> Result<(), Refusal> {
        if self.loaded() >= self.space() {
            return Err(Refusal::Space);
        }
        self.hold[good] += 1;
        Ok(())
    }

    /// Wardens take every illicit crate and a fine, but never the last credit.
    pub fn confiscate(&mut self) -> i64 {
        let mut crates = 0;
        for (k, g) in GOODS.iter().enumerate().filter(|(_, g)| g.illicit) {
            debug_assert!(g.illicit);
            crates += std::mem::take(&mut self.hold[k]) as i64;
            self.paid[k] = 0;
        }
        let fine = (crates * 350).min(self.credits);
        self.credits -= fine;
        fine
    }

    pub fn fit(&mut self, f: Fitting) -> Result<(), Refusal> {
        let owned = self.fitted(f);
        if owned >= f.tiers() {
            return Err(Refusal::Fitted);
        }
        let price = f.price(owned);
        if self.credits < price {
            return Err(Refusal::Credits);
        }
        self.credits -= price;
        self.fittings[f as usize] += 1;
        Ok(())
    }

    /// Fuel and hull, rounded up to whole credits. Fuel comes first, because it gets you to work.
    pub fn service_price(&self) -> (i64, i64) {
        (((self.range() - self.fuel).max(0.0) * 9.0).ceil() as i64, ((1.0 - self.hull).max(0.0) * 420.0).ceil() as i64)
    }
    /// Buys as much service as the purse allows, so nobody is ever stranded.
    pub fn service(&mut self) -> i64 {
        let (fuel, hull) = self.service_price();
        let mut spent = 0;
        if fuel > 0 {
            let pay = fuel.min(self.credits);
            self.fuel += (self.range() - self.fuel) * pay as f32 / fuel as f32;
            spent += pay;
        }
        if hull > 0 {
            let pay = hull.min(self.credits - spent);
            self.hull += (1.0 - self.hull) * pay as f32 / hull as f32;
            spent += pay;
        }
        self.credits -= spent;
        // A pilot with an empty purse still gets enough to limp to the next lamp.
        self.fuel = self.fuel.max(BASE_RANGE.min(self.range()));
        spent
    }

    pub fn can_jump(&self, galaxy: &Galaxy, to: usize) -> Result<f32, Refusal> {
        let far = galaxy.distance(self.system, to);
        if to == self.system || far > self.range() {
            Err(Refusal::Range)
        } else if far > self.fuel + 1e-3 {
            Err(Refusal::Fuel)
        } else {
            Ok(far)
        }
    }

    pub fn jump(&mut self, galaxy: &Galaxy, to: usize) -> Result<(), Refusal> {
        let far = self.can_jump(galaxy, to)?;
        self.fuel = (self.fuel - far).max(0.0);
        self.day += 0.6 + far * 0.12;
        self.system = to;
        self.record.jumps += 1;
        if !self.record.visited.contains(&to) {
            self.record.visited.push(to);
        }
        Ok(())
    }

    // --- saving ---

    pub fn folder() -> PathBuf {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        home.join("Library/Application Support/Apex")
    }

    pub fn save(&self, folder: &std::path::Path) -> io::Result<()> {
        fs::create_dir_all(folder)?;
        // Write beside the old file and swap, so a crash never leaves half a save.
        let part = folder.join("career.json.part");
        fs::write(&part, serde_json::to_vec_pretty(self)?)?;
        fs::rename(part, folder.join("career.json"))
    }

    /// `None` when there is nothing to continue. A file that cannot be read is set aside, not deleted.
    pub fn load(folder: &std::path::Path) -> Option<Self> {
        let path = folder.join("career.json");
        let text = fs::read(&path).ok()?;
        match serde_json::from_slice::<Self>(&text) {
            Ok(c) if c.version == SAVE_VERSION && c.system < SYSTEMS => Some(c),
            _ => {
                let _ = fs::rename(&path, folder.join("career.unreadable.json"));
                None
            }
        }
    }

    /// Ends the career. The last save is kept beside it as a memento.
    pub fn bury(folder: &std::path::Path) {
        let _ = fs::rename(folder.join("career.json"), folder.join("career.last.json"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("apex-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn trading_moves_money_and_crates_together() {
        let g = Galaxy::new(1, 40);
        let mut c = Career::new(1);
        let price = c.buy(&g, 1).unwrap();
        assert_eq!((c.credits, c.hold[1], c.cost(1)), (600 - price, 1, Some(price)));
        c.sell(&g, 1).unwrap();
        assert_eq!((c.hold[1], c.cost(1)), (0, None));
        assert!(c.record.profit <= 0);
        assert_eq!(c.sell(&g, 1), Err(Refusal::NothingToSell));
    }

    #[test]
    fn refusals_change_nothing() {
        let g = Galaxy::new(1, 40);
        let mut c = Career::new(1);
        c.credits = 1;
        assert_eq!(c.buy(&g, 7), Err(Refusal::Credits));
        assert_eq!(c.fit(Fitting::Drive), Err(Refusal::Credits));
        assert_eq!((c.credits, c.loaded()), (1, 0));
        c.credits = 1_000_000;
        while c.scoop(0).is_ok() {}
        assert_eq!(c.loaded(), c.space());
        assert_eq!(c.buy(&g, 1), Err(Refusal::Space));
    }

    #[test]
    fn a_broke_pilot_can_still_leave() {
        let g = Galaxy::new(1, 40);
        let mut c = Career::new(1);
        (c.credits, c.fuel, c.hull) = (0, 0.0, 0.3);
        assert_eq!(c.service(), 0);
        let to = g.in_range(c.system, c.fuel)[0];
        c.jump(&g, to).unwrap();
        assert_eq!((c.system, c.record.jumps), (to, 1));
    }

    #[test]
    fn service_never_overspends() {
        for credits in [0, 5, 60, 200, 5_000] {
            let mut c = Career::new(1);
            (c.credits, c.fuel, c.hull) = (credits, 1.0, 0.4);
            let spent = c.service();
            assert!(c.credits >= 0 && c.credits + spent == credits && c.hull <= 1.0 && c.fuel <= c.range() + 1e-3);
        }
    }

    #[test]
    fn a_career_survives_a_round_trip() {
        let dir = scratch("round");
        let mut c = Career::new(99);
        c.buy(&Galaxy::new(99, 40), 1).unwrap();
        c.save(&dir).unwrap();
        let back = Career::load(&dir).unwrap();
        assert_eq!((back.credits, back.hold, back.seed), (c.credits, c.hold, c.seed));
        Career::bury(&dir);
        assert!(Career::load(&dir).is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_damaged_save_is_set_aside_not_lost() {
        let dir = scratch("damaged");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("career.json"), b"{ not json").unwrap();
        assert!(Career::load(&dir).is_none());
        assert_eq!(fs::read(dir.join("career.unreadable.json")).unwrap(), b"{ not json");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ranks_climb_to_the_top() {
        let mut c = Career::new(1);
        assert_eq!(c.rank(), "Unlisted");
        assert!(!c.may_retire());
        c.record.profit = 10_000_000;
        assert_eq!(c.rank(), "Apex");
        assert!(c.may_retire());
    }
}
