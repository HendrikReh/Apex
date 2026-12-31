//! Who can collect from the pilot. Only earlier saves can create a legacy writ.

use super::{Career, Refusal, OUTLAW};
use crate::market::LAWLESS;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Writs {
    pub criminal: i64,
    pub private: i64,
    pub legacy: i64,
}

/// The hunter carries the amount offered on arrival. Later kills start a fresh claim.
#[derive(Debug)]
pub struct Writ {
    private: i64,
    legacy: i64,
}

impl Writs {
    pub fn due(&self) -> i64 { self.criminal + self.legacy }
    pub fn bounty(&self) -> i64 { self.private + self.legacy }

    pub fn issue(&self) -> Writ {
        Writ { private: self.private, legacy: self.legacy }
    }

    pub fn defeat(&mut self, writ: Writ) {
        self.private -= self.private.min(writ.private);
        self.legacy -= self.legacy.min(writ.legacy);
    }

    /// Retire the oldest debt first. A credit can discharge only one balance.
    pub(super) fn reduce(&mut self, amount: i64) {
        let old = amount.min(self.legacy);
        self.legacy -= old;
        self.criminal = (self.criminal - (amount - old)).max(0);
    }
}

impl Career {
    pub fn crime(&mut self, charge: i64, order: f32) {
        self.writs.criminal += if order < LAWLESS { charge / 4 } else { charge };
    }

    /// Take what the purse holds now. The rest stands against the pilot. Return how much that is.
    pub fn bill(&mut self, sum: i64) -> i64 {
        let paid = sum.min(self.credits);
        self.credits -= paid;
        self.writs.criminal += sum - paid;
        sum - paid
    }

    pub fn outlaw(&self) -> bool { self.writs.due() >= OUTLAW }

    pub fn settle(&mut self) -> Result<(), Refusal> {
        let due = self.writs.due();
        if self.credits < due { return Err(Refusal::Credits); }
        self.credits -= due;
        self.writs.reduce(due);
        Ok(())
    }

    /// Wardens search first, then collect what remains in the purse.
    pub fn surrender(&mut self) -> i64 {
        let before = self.credits;
        self.searched();
        let paid = self.writs.due().min(self.credits);
        self.credits -= paid;
        self.writs.reduce(paid);
        before - self.credits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{folk::{Side, WORTH_IT}, law::{Law, demand, Demand}, market::CAPTIVES};

    #[test]
    fn even_eighty_lawful_kills_do_not_make_an_outlaw() {
        let mut c = Career::new(1);
        for _ in 0..80 { c.wreck(Side::Raider, true, 0.5, 0.9, None, None); }
        assert_eq!(c.writs.private, OUTLAW);
        assert!(c.writs.bounty() >= WORTH_IT);
        let mut law = Law::arrival(&c, 1.0);
        assert!(!c.outlaw() && !law.wanted() && !law.kin());
        let writ = c.writs.issue();
        c.wreck(Side::Raider, true, 0.5, 0.9, None, None);
        law.hit(&mut c, 0.9, Side::Hauler, true);
        assert_eq!(demand(&mut c, 0.9, false, false, true), Demand::Yielded);
        c.writs.defeat(writ);
        assert_eq!((c.writs.criminal, c.writs.private), (400, 25));
        assert!(law.wanted());
        assert!(!Law::arrival(&c, 1.0).wanted());
        c.crime(1600, 0.9);
        assert!(c.outlaw() && Law::arrival(&c, 1.0).wanted());
        assert_eq!(c.writs.bounty(), 25);
    }

    #[test]
    fn old_writs_count_on_both_sides_but_can_only_be_paid_once() {
        let mut c = Career::new(1);
        c.writs = Writs { legacy: 1_800, criminal: 200, private: 450 };
        assert!(c.outlaw());
        assert_eq!(c.writs.bounty(), 2_250);
        let mut hunted = c.clone();
        let writ = hunted.writs.issue();
        hunted.writs.defeat(writ);
        assert_eq!(hunted.writs, Writs { criminal: 200, ..Writs::default() });
        c.scoop(CAPTIVES).unwrap();
        assert_eq!(c.set_free(1.0), Ok(1));
        assert_eq!(c.writs.legacy, 1_300);
        assert_eq!(c.surrender(), 720);
        assert_eq!(c.writs.legacy, 580);
        assert_eq!(c.settle(), Err(Refusal::Credits));
        c.credits = 800;
        c.settle().unwrap();
        assert_eq!(c.credits, 20);
        assert_eq!(c.writs, Writs { private: 450, ..Writs::default() });
    }
}
