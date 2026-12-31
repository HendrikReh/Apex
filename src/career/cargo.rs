//! Trade, salvage and inspection operate on the same hold and cost totals.

use super::{Career, Galaxy, Refusal, Search};
use crate::market::{CAPTIVES, Counter, GLASS, GOODS, ICE, UNSTAMPED, shift};

impl Career {
    pub fn buy(&mut self, galaxy: &Galaxy, good: usize) -> Result<i64, Refusal> {
        let counter = Counter { system: &galaxy.systems[self.system], index: self.system, day: self.day };
        let quote = counter.quote(good, &self.shifts);
        let price = quote.ask.ok_or(Refusal::NoSeller)?;
        if quote.stock == 0 {
            return Err(Refusal::SoldOut);
        }
        if self.ship.loaded() >= self.ship.space() {
            return Err(Refusal::Space);
        }
        if self.credits < price {
            return Err(Refusal::Credits);
        }
        self.credits -= price;
        self.ship.hold[good] += 1;
        self.ship.paid[good] += price;
        shift(&mut self.shifts, self.system, good, -1.0, self.day);
        Ok(price)
    }

    pub fn sell(&mut self, galaxy: &Galaxy, good: usize) -> Result<i64, Refusal> {
        let cost = self.ship.cost(good).ok_or(Refusal::NothingToSell)?;
        let counter = Counter { system: &galaxy.systems[self.system], index: self.system, day: self.day };
        let price = counter.quote(good, &self.shifts).bid.ok_or(Refusal::Unwanted)?;
        self.credits += price;
        if good == CAPTIVES && self.ship.hold[good] == self.ship.rescued { self.ship.rescued -= 1; }
        self.ship.hold[good] -= 1;
        self.ship.paid[good] = if self.ship.hold[good] == 0 { 0 } else { self.ship.paid[good] - cost };
        self.record.profit += price - cost;
        self.record.crates_sold += 1;
        shift(&mut self.shifts, self.system, good, 1.0, self.day);
        Ok(price)
    }

    /// Takes a drifting crate aboard. Salvage costs nothing.
    pub fn scoop(&mut self, good: usize) -> Result<(), Refusal> {
        if self.ship.loaded() >= self.ship.space() {
            return Err(Refusal::Space);
        }
        self.ship.hold[good] += 1;
        if good == CAPTIVES { self.ship.rescued += 1; }
        Ok(())
    }

    /// What a smuggler wants for one unstamped crate out here.
    pub fn whisper(&self, galaxy: &Galaxy) -> i64 {
        let counter = Counter { system: &galaxy.systems[self.system], index: self.system, day: self.day };
        counter.whisper(&self.shifts)
    }
    pub fn deal(&mut self, galaxy: &Galaxy) -> Result<i64, Refusal> {
        let price = self.whisper(galaxy);
        if self.ship.loaded() >= self.ship.space() {
            return Err(Refusal::Space);
        }
        if self.credits < price {
            return Err(Refusal::Credits);
        }
        self.credits -= price;
        self.ship.hold[UNSTAMPED] += 1;
        self.ship.paid[UNSTAMPED] += price;
        Ok(price)
    }

    /// The Coil's bargain: one crate of ice for one of glass, in the same space.
    pub fn barter(&mut self) -> bool {
        let Some(cost) = self.ship.cost(ICE) else { return false };
        self.ship.hold[ICE] -= 1;
        self.ship.paid[ICE] = if self.ship.hold[ICE] == 0 { 0 } else { self.ship.paid[ICE] - cost };
        self.ship.hold[GLASS] += 1;
        true
    }

    /// The fine a search would end in. People picked out of a wreck are no crime.
    pub fn exposure(&self) -> i64 {
        GOODS.iter().enumerate().map(|(k, g)| g.fine * self.ship.liable(k) as i64).sum()
    }

    /// Wardens take rescued people home and confiscate only the prohibited cargo.
    pub fn searched(&mut self) -> Search {
        let mut found = Search { fine: self.exposure(), ..Search::default() };
        for k in 0..GOODS.len() {
            let count = self.ship.liable(k);
            if count > 0 {
                found.crates += count;
                self.ship.hold[k] -= count;
                self.ship.paid[k] = 0;
            }
        }
        found.rescued = self.release();
        let paid = found.fine.min(self.credits);
        self.credits -= paid;
        self.writs.criminal += found.fine - paid;
        found
    }

    fn release(&mut self) -> u32 {
        let n = std::mem::take(&mut self.ship.hold[CAPTIVES]);
        self.ship.paid[CAPTIVES] = 0;
        self.ship.rescued = 0;
        self.record.freed += n;
        n
    }

    pub fn set_free(&mut self, order: f32) -> Result<u32, Refusal> {
        if !GOODS[CAPTIVES].can_release(order) || self.ship.hold[CAPTIVES] == 0 { return Err(Refusal::NoRelease); }
        let n = self.release();
        self.writs.reduce(500 * n as i64);
        self.credits += 120 * n as i64;
        Ok(n)
    }

    /// Everything illicit that can go out of the airlock. People cannot.
    pub fn dump(&mut self) -> Vec<usize> {
        let mut out = vec![];
        for k in (0..GOODS.len()).filter(|k| GOODS[*k].can_dump()) {
            out.extend(std::iter::repeat_n(k, std::mem::take(&mut self.ship.hold[k]) as usize));
            self.ship.paid[k] = 0;
        }
        out
    }
}

#[cfg(test)]
mod compatibility {
    use super::*;
    use crate::{career::{disk, station::{Order, Receipt}, Fitting, SYSTEMS}, galaxy::HOME, law, market::{GoodId, HUSHDUST, LAWLESS}};

    fn station(order: f32) -> (Career, Galaxy) {
        let mut c = Career::new(1984);
        c.credits = 20_000;
        let mut galaxy = Galaxy::new(c.seed, SYSTEMS);
        galaxy.systems[HOME].order = order;
        (c, galaxy)
    }

    #[test]
    fn one_rescue_and_one_purchase_draw_exactly_one_fine_in_either_order() {
        for rescue_first in [true, false] {
            let (mut c, galaxy) = station(0.0);
            if rescue_first { c.scoop(CAPTIVES).unwrap(); }
            let cost = c.buy(&galaxy, CAPTIVES).unwrap();
            if !rescue_first { c.scoop(CAPTIVES).unwrap(); }
            let mut c = disk::decode(&disk::encode(&c).unwrap()).unwrap();
            assert_eq!(c.ship.cost(CAPTIVES), Some(cost));
            assert_eq!(c.exposure(), 2000);
            assert_eq!(law::bribe(&c, 0.5).unwrap().0, 900);
            let before = c.credits;
            assert_eq!(c.searched(), Search { crates: 1, fine: 2000, rescued: 1 });
            assert_eq!((before - c.credits, c.record.freed, c.ship.loaded(), c.ship.rescued()), (2000, 1, 0, 0));
            assert_eq!(c.searched(), Search::default());
            disk::encode(&c).unwrap();
        }
    }

    #[test]
    fn bought_units_sell_first_and_rescues_are_never_smuggling() {
        let (mut c, galaxy) = station(0.0);
        c.scoop(CAPTIVES).unwrap();
        let cost = c.buy(&galaxy, CAPTIVES).unwrap();
        let revenue = c.sell(&galaxy, CAPTIVES).unwrap();
        assert_eq!((c.record.profit, c.ship.paid[CAPTIVES], c.ship.rescued()), (revenue - cost, 0, 1));
        assert!(!c.ship.smuggling());
        assert_eq!(law::bribe(&c, 0.5), None);
        c.sell(&galaxy, CAPTIVES).unwrap();
        assert_eq!((c.ship.rescued(), c.ship.loaded()), (0, 0));
        disk::encode(&c).unwrap();
    }

    #[test]
    fn guarded_buyers_reduce_the_next_bid_without_creating_retail_stock() {
        let (mut c, galaxy) = station(0.9);
        let counter = Counter { system: &galaxy.systems[HOME], index: HOME, day: 0.0 };
        for good in [UNSTAMPED, HUSHDUST, crate::market::LANCES] {
            c.scoop(good).unwrap();
            let bid = counter.quote(good, &c.shifts).bid.unwrap();
            assert!(counter.takes(good) && !counter.offers(good));
            assert_eq!(c.sell(&galaxy, good), Ok(bid));
            assert!(counter.quote(good, &c.shifts).bid.unwrap() < bid);
            let mut back = disk::decode(&disk::encode(&c).unwrap()).unwrap();
            assert_eq!(counter.quote(good, &back.shifts).stock, 0);
            assert_eq!(back.buy(&galaxy, good), Err(Refusal::NoSeller));
            assert_eq!(disk::encode(&back).unwrap(), disk::encode(&c).unwrap());
        }
    }

    #[test]
    fn release_and_dump_obey_the_same_rules_as_the_buttons() {
        let (mut c, mut galaxy) = station(0.0);
        c.scoop(CAPTIVES).unwrap();
        c.buy(&galaxy, CAPTIVES).unwrap();
        c.buy(&galaxy, HUSHDUST).unwrap();
        let before = disk::encode(&c).unwrap();
        assert_eq!(Order::Free.apply(&mut c, &galaxy), Err(Refusal::NoRelease.text()));
        assert_eq!(disk::encode(&c).unwrap(), before);
        galaxy.systems[HOME].order = LAWLESS;
        assert_eq!(c.sell(&galaxy, CAPTIVES), Err(Refusal::Unwanted));
        assert_eq!(c.buy(&galaxy, CAPTIVES), Err(Refusal::NoSeller));
        assert_eq!(disk::encode(&c).unwrap(), before);
        assert_eq!(law::jettison(&mut c, LAWLESS, true), vec![HUSHDUST]);
        assert_eq!((c.ship.paid[HUSHDUST], c.writs.criminal, c.exposure()), (0, 150, 2000));
        assert!(law::jettison(&mut c, LAWLESS, true).is_empty());
        assert_eq!((c.writs.criminal, c.ship.rescued()), (150, 1));
        c.writs.private = 650;
        let credits = c.credits;
        assert_eq!(Order::Free.apply(&mut c, &galaxy), Ok(Receipt::Freed(2)));
        assert_eq!((c.credits - credits, c.writs.due(), c.writs.private, c.record.freed), (240, 0, 650, 2));
        assert_eq!((c.ship.loaded(), c.ship.rescued()), (0, 0));
        assert!(Order::Free.apply(&mut c, &galaxy).is_err());
        disk::encode(&c).unwrap();
    }

    #[test]
    fn bulk_orders_stop_at_the_last_crate_in_stock() {
        let (mut c, galaxy) = station(0.0);
        let counter = Counter { system: &galaxy.systems[HOME], index: HOME, day: 0.0 };
        let stock = counter.quote(HUSHDUST, &[]).stock;
        shift(&mut c.shifts, HOME, HUSHDUST, 2.0 - stock as f32, 0.0);
        let receipt = Order::Buy(GoodId::Hushdust, 5).apply(&mut c, &galaxy);
        assert_eq!(receipt, Ok(Receipt::Trade { requested: 5, traded: 2, stopped: Some(Refusal::SoldOut) }));
        assert_eq!((c.ship.hold[HUSHDUST], c.ship.paid[HUSHDUST]), (2, 20_000 - c.credits));
    }

    #[test]
    fn a_refusal_changes_neither_the_purse_nor_the_hold_nor_the_market() {
        let (mut c, galaxy) = station(0.0);
        let buy = Order::Buy(GoodId::Flour, 1);
        c.credits = 0;
        for order in [buy, Order::Buy(GoodId::Flour, 5), Order::Fit(Fitting::Hold), Order::Sell(GoodId::Flour)] {
            let before = disk::encode(&c).unwrap();
            assert!(order.apply(&mut c, &galaxy).is_err());
            assert_eq!(disk::encode(&c).unwrap(), before);
        }
        let counter = Counter { system: &galaxy.systems[HOME], index: HOME, day: 0.0 };
        c.credits = counter.quote(GoodId::Flour.slot(), &[]).ask.unwrap();
        let mut single = c.clone();
        buy.apply(&mut single, &galaxy).unwrap();
        let receipt = Order::Buy(GoodId::Flour, 5).apply(&mut c, &galaxy);
        assert_eq!(receipt, Ok(Receipt::Trade { requested: 5, traded: 1, stopped: Some(Refusal::Credits) }));
        assert_eq!(disk::encode(&c).unwrap(), disk::encode(&single).unwrap());
    }
}
