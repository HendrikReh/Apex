//! Patrol decisions and the consequences of firing on a ship or a station, or ramming one, during one visit.

use crate::{career::{Career, Search}, folk::Side, market::LAWLESS};

#[derive(Default)]
pub struct Law {
    wanted: bool,
    kin: bool,
    fired: bool,
    strays: u8,
    /// Bolts that went into the station.
    shelled: u8,
    /// When the pilot last rammed the station, on the clock of this visit.
    rammed: Option<f32>,
}

/// How many bolts a ship or a station puts up with.
const STRAYS: u8 = 4;
/// What a station charges for a dent.
const DENT: i64 = 150;
/// One crash can touch several times.
const CRASH: f32 = 2.0;

#[derive(Debug, PartialEq)]
pub enum Offence { LostTrust, Warning, Charged { wanted: bool } }

#[derive(Debug, PartialEq)]
pub enum Dent { Warning, Billed { sum: i64, owed: i64 } }

#[derive(Debug, PartialEq)]
pub enum Escape { Hail, Boarding }

#[derive(Debug, PartialEq)]
pub enum Inspection { Fled, Bribed(i64), Fined(i64), Searched(Search) }

impl Law {
    pub fn arrival(life: &Career, order: f32) -> Self {
        Self { wanted: life.outlaw() && order > 0.45, kin: life.outlaw(), ..Self::default() }
    }

    pub fn wanted(&self) -> bool { self.wanted }
    pub fn kin(&self) -> bool { self.kin }

    /// The fifth stray or the first aimed hit counts, once per visit.
    pub fn hit(&mut self, life: &mut Career, order: f32, victim: Side, aimed: bool) -> Option<Offence> {
        if victim == Side::Raider && self.kin {
            self.kin = false;
            return Some(Offence::LostTrust);
        }
        if !victim.lawful() || self.fired { return None; }
        if !aimed && self.strays < STRAYS {
            self.strays += 1;
            return (self.strays == 1).then_some(Offence::Warning);
        }
        self.fired = true;
        self.wanted = order >= LAWLESS;
        life.crime(250, order);
        Some(Offence::Charged { wanted: self.wanted })
    }

    /// The fifth bolt into the station counts, once per visit. In a fight nobody counts.
    pub fn shell(&mut self, life: &mut Career, order: f32, fighting: bool) -> Option<Offence> {
        if fighting || self.shelled > STRAYS { return None; }
        self.shelled += 1;
        if self.shelled <= STRAYS { return (self.shelled == 1).then_some(Offence::Warning); }
        self.wanted = order >= LAWLESS;
        life.crime(400, order);
        Some(Offence::Charged { wanted: self.wanted })
    }

    /// The first dent is a warning, the next ones cost money. Someone still learning to fly only gets the warning.
    pub fn ram(&mut self, life: &mut Career, order: f32, now: f32, learning: bool) -> Option<Dent> {
        if self.rammed.is_some_and(|last| now - last < CRASH) { return None; }
        let first = self.rammed.replace(now).is_none();
        if first || learning { return first.then_some(Dent::Warning); }
        let sum = if order < LAWLESS { DENT / 4 } else { DENT };
        Some(Dent::Billed { sum, owed: life.bill(sum) })
    }

    pub fn evade<T>(&mut self, check: &mut Check<T>, life: &mut Career, order: f32) -> Option<Escape> {
        let (price, cause) = match check {
            Check::Hailed { .. } => (300, Escape::Hail),
            Check::Aboard { .. } => (500, Escape::Boarding),
            _ => return None,
        };
        *check = Check::Done;
        self.wanted = order >= LAWLESS;
        life.crime(price, order);
        Some(cause)
    }

    pub fn berth(&mut self, life: &mut Career, hull: f32) -> Option<i64> {
        let paid = self.wanted.then(|| life.surrender());
        self.wanted = false;
        life.berth(hull);
        paid
    }
}

pub const HAIL: f32 = 900.0;
const BOARD: f32 = 190.0;
const PATIENCE: f32 = 14.0;
const SEARCH: f32 = 5.0;
const STILL: f32 = 18.0;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Check<T> {
    #[default]
    Unseen,
    Hailed { by: T, left: f32 },
    Aboard { by: T, left: f32 },
    Done,
}

#[derive(Debug, PartialEq)]
pub enum Approach { Wait, Board, Fled }

impl<T: Copy> Check<T> {
    pub fn hail(&mut self, by: T, life: &Career, order: f32, roll: f32, nosy: bool) -> bool {
        let ask = order >= LAWLESS && (roll < suspicion(life, order) || nosy);
        *self = if ask { Self::Hailed { by, left: PATIENCE } } else { Self::Done };
        ask
    }

    pub fn approach(&mut self, speed: f32, far: f32, fight: bool, dt: f32) -> Approach {
        let Self::Hailed { by, left } = self else { return Approach::Wait };
        if speed > STILL && !fight { *left -= dt; }
        if *left <= 0.0 || far > 3200.0 { return Approach::Fled; }
        if speed < STILL && far < BOARD {
            *self = Self::Aboard { by: *by, left: SEARCH };
            return Approach::Board;
        }
        Approach::Wait
    }

    /// Draw from the patrol stream only when an affordable bribe was offered.
    pub fn inspect(&mut self, life: &mut Career, order: f32, speed: f32, dt: f32, offer: bool, roll: impl FnOnce() -> f32) -> Option<Inspection> {
        let Self::Aboard { left, .. } = self else { return None };
        if speed > STILL * 1.6 { return Some(Inspection::Fled); }
        if offer && let Some((sum, chance)) = bribe(life, order) {
            *self = Self::Done;
            if roll() < chance {
                life.credits -= sum;
                return Some(Inspection::Bribed(sum));
            }
            life.crime(300, order);
            return Some(Inspection::Fined(life.searched().fine));
        }
        if *left > dt {
            *left -= dt;
            return None;
        }
        *self = Self::Done;
        Some(Inspection::Searched(life.searched()))
    }
}

pub fn jettison(life: &mut Career, order: f32, watched: bool) -> Vec<usize> {
    let goods = life.dump();
    if watched && !goods.is_empty() { life.crime(150, order); }
    goods
}

#[derive(Debug, PartialEq)]
pub enum Demand { Protected, Empty, Defied, Yielded }

pub fn demand(life: &mut Career, order: f32, ward: bool, robbed: bool, scared: bool) -> Demand {
    if ward { return Demand::Protected; }
    if robbed { return Demand::Empty; }
    if !scared { return Demand::Defied; }
    life.crime(150, order);
    life.record.robbed += 1;
    Demand::Yielded
}

/// How likely a patrol is to want a look inside.
fn suspicion(life: &Career, order: f32) -> f32 {
    0.16 + 0.10 * order + if life.ship.smuggling() { 0.18 + 0.40 * order } else { 0.0 } + if life.writs.due() > 0 { 0.12 } else { 0.0 }
}

/// Whether wardens can be talked out of what they found, for how much, and how likely it is to work.
/// An empty purse talks to nobody.
pub fn bribe(life: &Career, order: f32) -> Option<(i64, f32)> {
    let fine = life.exposure();
    let sum = fine * 2 / 5 + 100;
    (fine > 0 && (LAWLESS..0.75).contains(&order) && life.credits >= sum).then_some((sum, 0.95 - order * 0.9))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bribe_needs_money_and_something_to_hide() {
        let mut c = Career::new(1);
        c.credits = 10_000;
        assert_eq!(bribe(&c, 0.3), None);
        c.ship.hold[crate::market::HUSHDUST] = 2;
        let (sum, chance) = bribe(&c, 0.3).unwrap();
        assert!(sum == 2 * 450 * 2 / 5 + 100 && chance > 0.5);
        assert_eq!(bribe(&c, 0.9), None, "nobody takes money where everybody is watching");
        c.credits = sum - 1;
        assert_eq!(bribe(&c, 0.3), None);
    }

    #[test]
    fn contraband_draws_the_eye_and_order_sharpens_it() {
        let (clean, mut dirty) = (Career::new(1), Career::new(1));
        dirty.ship.hold[crate::market::HUSHDUST] = 3;
        for order in [0.0, 0.5, 0.95] {
            assert!(suspicion(&dirty, order) > suspicion(&clean, order) + 0.15);
            assert!((0.0..0.9).contains(&suspicion(&dirty, order)));
        }
        assert!(suspicion(&dirty, 0.95) > 0.6);
    }

    #[test]
    fn rescues_and_private_bounties_do_not_draw_a_patrol() {
        let mut c = Career::new(1);
        let clean = suspicion(&c, 0.5);
        c.scoop(crate::market::CAPTIVES).unwrap();
        c.writs.private = 5_000;
        assert_eq!(suspicion(&c, 0.5), clean);
        c.writs.legacy = 1;
        assert!(suspicion(&c, 0.5) > clean);
        c.scoop(crate::market::HUSHDUST).unwrap();
        let mut check = Check::Unseen;
        assert!(!check.hail(1, &c, 0.1, 0.0, true));
        assert_eq!(bribe(&c, 0.1), None);
        assert!(check.hail(1, &c, LAWLESS, 0.0, true));
    }

    #[test]
    fn four_strays_are_forgiven_and_the_fifth_is_charged_once() {
        let mut life = Career::new(1);
        let mut law = Law::default();
        for n in 1..=4 {
            assert_eq!(law.hit(&mut life, 0.9, Side::Warden, false), (n == 1).then_some(Offence::Warning));
        }
        assert_eq!(law.hit(&mut life, 0.9, Side::Warden, false), Some(Offence::Charged { wanted: true }));
        assert_eq!(law.hit(&mut life, 0.9, Side::Hauler, true), None);
        assert_eq!(life.writs.due(), 250);
        assert_eq!(law.berth(&mut life, 0.3), Some(250));
        assert_eq!((life.writs.due(), life.ship.stored_hull(), life.record.berths, law.wanted()), (0, 0.3, 1, false));
    }

    #[test]
    fn the_fifth_bolt_into_a_station_is_charged_once() {
        for (order, price) in [(0.9, 400), (LAWLESS, 400), (0.1, 100)] {
            let (mut life, mut law) = (Career::new(1), Law::default());
            for _ in 0..20 { assert_eq!(law.shell(&mut life, order, true), None, "a fight at the door is not a crime"); }
            for n in 1..=4 {
                assert_eq!(law.shell(&mut life, order, false), (n == 1).then_some(Offence::Warning));
            }
            assert_eq!((life.writs.due(), law.wanted()), (0, false));
            let wanted = order >= LAWLESS;
            assert_eq!(law.shell(&mut life, order, false), Some(Offence::Charged { wanted }));
            for _ in 0..300 { assert_eq!(law.shell(&mut life, order, false), None); }
            assert_eq!((life.writs.criminal, life.credits, law.wanted()), (price, 600, wanted));
        }
    }

    #[test]
    fn bolts_into_ships_and_stations_are_counted_apart() {
        let (mut life, mut law) = (Career::new(1), Law::default());
        for _ in 0..4 {
            law.hit(&mut life, 0.9, Side::Hauler, false);
            law.shell(&mut life, 0.9, false);
        }
        assert_eq!(life.writs.due(), 0);
        law.shell(&mut life, 0.9, false);
        assert_eq!(law.hit(&mut life, 0.9, Side::Hauler, false), Some(Offence::Charged { wanted: true }));
        assert_eq!(life.writs.due(), 650);
    }

    #[test]
    fn one_crash_is_one_dent_and_only_the_first_is_free() {
        let (mut life, mut law) = (Career::new(1), Law::default());
        assert_eq!(law.ram(&mut life, 0.9, 10.0, false), Some(Dent::Warning));
        assert_eq!(law.ram(&mut life, 0.9, 11.9, false), None);
        assert_eq!(law.ram(&mut life, 0.9, 12.0, false), Some(Dent::Billed { sum: 150, owed: 0 }));
        assert_eq!(law.ram(&mut life, 0.1, 14.0, false), Some(Dent::Billed { sum: 37, owed: 0 }));
        assert_eq!((life.credits, life.writs.due(), law.wanted()), (413, 0, false));
        life.credits = 60;
        assert_eq!(law.ram(&mut life, 0.9, 16.0, false), Some(Dent::Billed { sum: 150, owed: 90 }));
        assert_eq!((life.credits, life.writs.criminal), (0, 90));
    }

    #[test]
    fn nobody_is_billed_while_learning_to_fly() {
        let (mut life, mut law) = (Career::new(1), Law::default());
        for n in 0..5 { assert_eq!(law.ram(&mut life, 0.9, n as f32 * 5.0, true), (n == 0).then_some(Dent::Warning)); }
        assert_eq!((life.credits, life.writs.due()), (600, 0));
        assert_eq!(law.ram(&mut life, 0.9, 30.0, false), Some(Dent::Billed { sum: 150, owed: 0 }), "the warning was heard");
    }

    #[test]
    fn a_patrol_concludes_once_and_draws_only_for_a_real_offer() {
        let mut life = Career::new(1);
        life.ship.hold[crate::market::HUSHDUST] = 2;
        life.credits = 2_000;
        let mut check = Check::Unseen;
        assert!(check.hail(1, &life, 0.6, 0.0, false));
        assert_eq!(check.approach(50.0, 250.0, true, 30.0), Approach::Wait);
        assert_eq!(check.approach(0.0, 100.0, false, 1.0), Approach::Board);
        assert_eq!(check.inspect(&mut life, 0.6, 0.0, 1.0, false, || panic!()), None);
        assert_eq!(check.inspect(&mut life, 0.6, 0.0, 1.0, true, || 1.0), Some(Inspection::Fined(900)));
        assert_eq!(check.inspect(&mut life, 0.6, 0.0, 1.0, true, || panic!()), None);
        assert_eq!((life.credits, life.writs.due(), life.ship.loaded()), (1100, 300, 0));
        assert_eq!(Law::default().evade(&mut check, &mut life, 0.6), None);
    }

    #[test]
    fn letting_go_of_an_empty_hold_or_a_protected_ship_costs_nothing() {
        let mut life = Career::new(1984);
        assert!(jettison(&mut life, 1.0, true).is_empty());
        assert_eq!(demand(&mut life, 1.0, true, false, true), Demand::Protected);
        assert_eq!(demand(&mut life, 1.0, false, false, false), Demand::Defied);
        assert_eq!(life.writs.due(), 0);
        assert_eq!(demand(&mut life, 1.0, false, false, true), Demand::Yielded);
        assert_eq!(demand(&mut life, 1.0, false, true, true), Demand::Empty);
        assert_eq!((life.writs.due(), life.record.robbed), (150, 1));
    }
}
