//! The player's life so far: purse, hold, ship and record. This is what gets saved.

use crate::{
    folk::VISITORS,
    galaxy::{BASE_RANGE, Galaxy, HOME},
    market::{CAPTIVES, Counter, GLASS, GOODS, ICE, LAWLESS, Shift, UNSTAMPED, shift},
    work::Job,
};
use serde::{Deserialize, Serialize};

pub mod disk;
pub mod store;
use std::{io, path::PathBuf};
#[cfg(test)]
use std::fs;

pub const SAVE_VERSION: u32 = 2;
pub const SYSTEMS: usize = 240;

/// The destination and cost are fixed when charging finishes. Apply them together at the scene swap.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Jump {
    to: usize,
    far: f32,
}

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
    /// Finished jobs, and what they and the convoys brought in.
    #[serde(default)]
    pub jobs: u32,
    #[serde(default)]
    pub earned: i64,
    /// Haulers seen safely home, haulers robbed, captives set free.
    #[serde(default)]
    pub guarded: u32,
    #[serde(default)]
    pub robbed: u32,
    #[serde(default)]
    pub freed: u32,
}

#[derive(Clone, Debug, Serialize)]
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
    /// What somebody would pay a headhunter to bring the player in.
    #[serde(default)]
    pub price: i64,
    /// How much is known about each kind of visitor, 0 to 3. Older saves know nothing, which is right.
    #[serde(default)]
    pub known: [u8; 3],
    #[serde(default)]
    pub jobs: Vec<Job>,
    /// Ids of jobs already taken from a board.
    #[serde(default)]
    pub taken: Vec<u64>,
}

/// From this price on a pilot counts as one of the raiders, and wardens stop asking questions.
pub const OUTLAW: i64 = 2_000;

/// The result of a boarding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Search {
    pub crates: u32,
    pub fine: i64,
    pub rescued: u32,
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
    Unwanted,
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
            Self::Unwanted => "Nobody here takes money for people.",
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
            price: 0,
            known: [0; 3],
            jobs: vec![],
            taken: vec![],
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
        GOODS.iter().zip(self.hold).any(|(g, n)| g.illicit() && n > 0)
    }

    pub fn score(&self) -> i64 {
        let r = &self.record;
        r.profit.max(0) / 150 + r.raiders as i64 * 8 + r.jumps as i64 * 2 + r.visited.len() as i64 * 3 - 3 + self.known.iter().map(|k| *k as i64).sum::<i64>() * 15 + r.earned / 150 + (r.jobs * 6 + r.guarded * 3 + r.robbed * 6 + r.freed * 5) as i64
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
        if !counter.takes(good) {
            return Err(Refusal::Unwanted);
        }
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

    /// What a smuggler wants for one unstamped crate out here.
    pub fn whisper(&self, galaxy: &Galaxy) -> i64 {
        let counter = Counter { system: &galaxy.systems[self.system], index: self.system, day: self.day };
        counter.ask(UNSTAMPED, &self.shifts) * 3 / 4
    }
    pub fn deal(&mut self, galaxy: &Galaxy) -> Result<i64, Refusal> {
        let price = self.whisper(galaxy);
        if self.loaded() >= self.space() {
            return Err(Refusal::Space);
        }
        if self.credits < price {
            return Err(Refusal::Credits);
        }
        self.credits -= price;
        self.hold[UNSTAMPED] += 1;
        self.paid[UNSTAMPED] += price;
        Ok(price)
    }

    /// The Coil's bargain: one crate of ice for one of glass, in the same space.
    pub fn barter(&mut self) -> bool {
        let Some(cost) = self.cost(ICE) else { return false };
        self.hold[ICE] -= 1;
        self.paid[ICE] = if self.hold[ICE] == 0 { 0 } else { self.paid[ICE] - cost };
        self.hold[GLASS] += 1;
        true
    }

    /// Buys back the writ, so that nobody has a reason to come looking.
    pub fn settle(&mut self) -> Result<(), Refusal> {
        if self.credits < self.price {
            return Err(Refusal::Credits);
        }
        self.credits -= std::mem::take(&mut self.price);
        Ok(())
    }

    /// Learns the next thing about a kind of visitor. `None` when there is nothing left to learn.
    pub fn study(&mut self, kind: usize) -> Option<&'static str> {
        let line = VISITORS[kind].learned.get(self.known[kind] as usize)?;
        self.known[kind] += 1;
        Some(line)
    }

    /// Adds to the price on the player's head. Where there are no wardens, hardly anyone gets to tell.
    pub fn crime(&mut self, price: i64, order: f32) {
        self.price += if order < LAWLESS { price / 4 } else { price };
    }
    pub fn outlaw(&self) -> bool {
        self.price >= OUTLAW
    }

    /// The fine a search would end in. People picked out of a wreck are no crime.
    pub fn exposure(&self) -> i64 {
        GOODS.iter().enumerate().filter(|(k, _)| *k != CAPTIVES || self.paid[*k] > 0).map(|(k, g)| g.fine * self.hold[k] as i64).sum()
    }

    /// What wardens find when they come aboard. They take it all, and what the purse cannot pay becomes a price.
    pub fn searched(&mut self) -> Search {
        let mut found = Search::default();
        for (k, g) in GOODS.iter().enumerate().filter(|(_, g)| g.illicit()) {
            let rescued = k == CAPTIVES && self.paid[k] == 0;
            let n = std::mem::take(&mut self.hold[k]);
            self.paid[k] = 0;
            if rescued {
                // Picked up out of a wreck, not bought.
                found.rescued = n;
                self.record.freed += n;
            } else {
                found.crates += n;
                found.fine += g.fine * n as i64;
            }
        }
        let paid = found.fine.min(self.credits);
        self.credits -= paid;
        self.price += found.fine - paid;
        found
    }

    /// Opens the hold and lets everyone walk out. Counts for something with the people who put prices on heads.
    pub fn set_free(&mut self) -> u32 {
        let n = std::mem::take(&mut self.hold[CAPTIVES]);
        self.paid[CAPTIVES] = 0;
        self.record.freed += n;
        self.price = (self.price - 500 * n as i64).max(0);
        self.credits += 120 * n as i64;
        n
    }

    /// Berthing while wanted means giving yourself up: the hold is searched, and the price is paid as far as the purse goes.
    pub fn surrender(&mut self) -> i64 {
        self.searched();
        let paid = self.price.min(self.credits);
        self.credits -= paid;
        self.price -= paid;
        paid
    }

    /// Everything illicit that can go out of the airlock. People cannot.
    pub fn dump(&mut self) -> Vec<usize> {
        let mut out = vec![];
        for k in (0..GOODS.len()).filter(|k| GOODS[*k].illicit() && *k != CAPTIVES) {
            out.extend(std::iter::repeat_n(k, std::mem::take(&mut self.hold[k]) as usize));
            self.paid[k] = 0;
        }
        out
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
            // Rounding can end a hair above whole, and `disk::decode` refuses that.
            self.hull = (self.hull + (1.0 - self.hull) * pay as f32 / hull as f32).min(1.0);
            spent += pay;
        }
        self.credits -= spent;
        // A pilot with an empty purse still gets enough to limp to the next lamp.
        self.fuel = self.fuel.max(BASE_RANGE.min(self.range()));
        spent
    }

    pub fn can_jump(&self, galaxy: &Galaxy, to: usize) -> Result<Jump, Refusal> {
        let far = galaxy.distance(self.system, to);
        if to == self.system || far > self.range() {
            Err(Refusal::Range)
        } else if far > self.fuel + 1e-3 {
            Err(Refusal::Fuel)
        } else {
            Ok(Jump { to, far })
        }
    }

    pub fn jump(&mut self, Jump { to, far }: Jump) {
        self.fuel = (self.fuel - far).max(0.0);
        self.day += 0.6 + far * 0.12;
        self.system = to;
        self.record.jumps += 1;
        if !self.record.visited.contains(&to) {
            self.record.visited.push(to);
        }
    }

    // --- saving ---

    pub fn folder() -> PathBuf {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        home.join("Library/Application Support/Apex")
    }

    #[cfg(test)]
    pub fn save(&self, folder: &std::path::Path) -> io::Result<()> {
        store::Writer::open(folder)?.save(self, false)
    }

    pub fn load(folder: &std::path::Path) -> io::Result<Self> {
        disk::decode(&disk::read(&folder.join("career.json"), disk::LIMIT)?)
    }

}

#[cfg(test)]
pub(crate) fn scratch(test: impl FnOnce(&std::path::Path)) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    // Parallel tests can see the same clock reading. Only use a directory we created ourselves.
    let dir = loop {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("apex-checkpoint-{}-{id}", std::process::id()));
        match std::fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("could not create test folder: {e}"),
        }
    };
    test(&dir);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::HUSHDUST;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("apex-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// The player's own save from before there were writs and visitors has to go on working.
    #[test]
    fn saves_from_before_the_visitors_still_load() {
        let mut old = serde_json::to_value(Career::new(3)).unwrap();
        old["version"] = 1.into();
        let fields = old.as_object_mut().unwrap();
        for new in ["price", "known", "jobs", "taken"] {
            assert!(fields.remove(new).is_some(), "{new}");
        }
        for new in ["jobs", "earned", "guarded", "robbed", "freed"] {
            assert!(fields["record"].as_object_mut().unwrap().remove(new).is_some(), "{new}");
        }
        // There were twelve goods then.
        for list in ["hold", "paid"] {
            fields[list].as_array_mut().unwrap().truncate(12);
        }
        fields["hold"][11] = 2.into();
        let c = disk::decode(&serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!((c.price, c.known, c.jobs.len()), (0, [0; 3], 0));
        assert_eq!((c.hold[11], c.loaded()), (2, 2));
    }

    /// Run by hand with APEX_OLD_SAVE set to a copy of a real save.
    #[test]
    fn a_real_save_still_loads() {
        let Some(path) = std::env::var_os("APEX_OLD_SAVE") else { return };
        let c = disk::decode(&disk::read(std::path::Path::new(&path), disk::LIMIT).unwrap()).unwrap();
        println!("{} credits, system {}, day {}, {} crates, {}", c.credits, c.system, c.day, c.loaded(), c.rank());
        assert!(c.version == SAVE_VERSION && c.system < SYSTEMS);
    }

    #[test]
    fn a_boarding_takes_the_contraband_and_leaves_the_rest() {
        let mut c = Career::new(1);
        (c.hold[1], c.hold[HUSHDUST], c.credits) = (4, 2, 500);
        assert_eq!(c.searched(), Search { crates: 2, fine: 900, rescued: 0 });
        assert_eq!((c.loaded(), c.hold[1], c.credits, c.price), (4, 4, 0, 400));
        assert_eq!(c.searched(), Search::default());
    }

    #[test]
    fn rescued_captives_are_no_crime_but_bought_ones_are() {
        let mut c = Career::new(1);
        c.scoop(CAPTIVES).unwrap();
        assert_eq!(c.exposure(), 0);
        assert_eq!(c.searched(), Search { crates: 0, fine: 0, rescued: 1 });
        (c.hold[CAPTIVES], c.paid[CAPTIVES]) = (1, 1_500);
        assert_eq!(c.exposure(), 2_000);
        assert_eq!(c.searched().fine, 2_000);
    }

    #[test]
    fn captives_can_be_set_free_but_never_thrown_out() {
        let mut c = Career::new(1);
        (c.hold[CAPTIVES], c.hold[UNSTAMPED], c.price) = (2, 3, 1_200);
        assert_eq!(c.dump(), vec![UNSTAMPED; 3]);
        assert_eq!((c.hold[CAPTIVES], c.set_free(), c.price, c.record.freed), (2, 2, 200, 2));
    }

    #[test]
    fn giving_up_settles_as_much_as_the_purse_holds() {
        let mut c = Career::new(1);
        c.price = 1_000;
        assert_eq!((c.surrender(), c.credits, c.price), (600, 0, 400));
    }

    #[test]
    fn visitors_give_up_three_things_and_no_more() {
        let mut c = Career::new(1);
        let lines: Vec<_> = std::iter::from_fn(|| c.study(2)).collect();
        assert_eq!((lines.len(), c.known), (3, [0, 0, 3]));
    }

    #[test]
    fn the_coil_swaps_ice_for_glass() {
        let g = Galaxy::new(1, 40);
        let mut c = Career::new(1);
        assert!(!c.barter());
        c.buy(&g, ICE).unwrap();
        assert!(c.barter());
        assert_eq!((c.hold[ICE], c.hold[GLASS], c.loaded()), (0, 1, 1));
    }

    #[test]
    fn a_writ_can_be_bought_back_but_not_on_credit() {
        let mut c = Career::new(1);
        c.price = 700;
        assert_eq!(c.settle(), Err(Refusal::Credits));
        c.credits = 1_000;
        assert_eq!((c.settle(), c.credits, c.price), (Ok(()), 300, 0));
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
        c.jump(c.can_jump(&g, to).unwrap());
        assert_eq!((c.system, c.record.jumps), (to, 1));
    }

    /// Rounding once left the hull a hair above whole. Such a career could not be written any more.
    #[test]
    fn every_repair_leaves_a_career_that_can_be_saved() {
        for i in 0..=20_000 {
            for credits in [150, 5_000] {
                let mut c = Career::new(1);
                (c.credits, c.fuel, c.hull) = (credits, BASE_RANGE * 0.4, 0.05 + 0.95 * i as f32 / 20_000.0);
                let from = c.hull;
                c.service();
                assert!((from..=1.0).contains(&c.hull) && disk::encode(&c).is_ok(), "{from} became {}", c.hull);
            }
        }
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
    fn compatibility_historical_cargo_and_job_identities() {
        let early = disk::decode(include_bytes!("../tests/fixtures/early-v1.json")).unwrap();
        let full = disk::decode(include_bytes!("../tests/fixtures/apex-0.1.0.json")).unwrap();
        assert_eq!(GOODS.each_ref().map(|g| g.name), ["Cistern ice", "Kelp flour", "Vat protein", "Loomcloth", "Raw ore", "Hull plate", "Reactor salt", "Servo sets", "Field medicine", "Ship's brandy", "Memory glass", "Unstamped crates", "Hushdust", "Stolen lances", "Captives"]);
        assert_eq!((early.seed, early.system, early.credits, early.loaded(), early.paid[11]), (1984, 1, 3467, 5, 955));
        assert_eq!((early.hold[11], early.hold[12], early.jobs.len()), (2, 0, 0));
        assert_eq!((full.seed, full.system, full.credits, full.price), (37, 54, 18275, 675));
        assert_eq!(&full.hold[11..], &[2, 1, 2, 2]);
        assert_eq!(&full.paid[11..], &[955, 375, 1510, 0]);
        assert_eq!(full.jobs.iter().map(|j| (j.id, j.place())).collect::<Vec<_>>(), [(63, 3), (72, 176)]);
        assert_eq!(full.record.visited, [0, 3, 54]);
        assert_eq!(full.known, [1, 0, 2]);
    }

    #[test]
    fn a_career_survives_a_round_trip() {
        let dir = scratch("round");
        let mut c = Career::new(99);
        c.buy(&Galaxy::new(99, 40), 1).unwrap();
        c.save(&dir).unwrap();
        let back = Career::load(&dir).unwrap();
        assert_eq!((back.credits, back.hold, back.seed), (c.credits, c.hold, c.seed));
        store::Writer::open(&dir).unwrap().retire().unwrap();
        assert_eq!(Career::load(&dir).unwrap_err().kind(), io::ErrorKind::NotFound);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_damaged_save_is_never_changed_by_inspection() {
        let dir = scratch("damaged");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("career.json"), b"{ not json").unwrap();
        assert_eq!(Career::load(&dir).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(fs::read(dir.join("career.json")).unwrap(), b"{ not json");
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
