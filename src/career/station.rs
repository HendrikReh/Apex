//! A station order changes the career once. Its receipt has no storage or presentation effects.

use super::{Career, Fitting, Galaxy, Refusal};
use crate::{market::GoodId, work::JobId};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    Buy(GoodId, u32),
    Sell(GoodId),
    SellAll(GoodId),
    Fit(Fitting),
    Service,
    Settle,
    Free,
    Take(JobId),
    GiveUp(JobId),
}

#[derive(Debug, PartialEq)]
pub enum Receipt {
    Trade { requested: u32, traded: u32, stopped: Option<Refusal> },
    Freed(u32),
    Done,
}

impl Order {
    pub fn apply(self, pilot: &mut Career, galaxy: &Galaxy) -> Result<Receipt, &'static str> {
        match self {
            Self::Buy(id, _) | Self::Sell(id) | Self::SellAll(id) => {
                let good = id.slot();
                let requested = match self {
                    Self::Buy(_, n) => n,
                    Self::SellAll(_) => pilot.ship.hold[good],
                    _ => 1,
                };
                if requested == 0 { return Err(if matches!(self, Self::Buy(..)) { "Choose a quantity." } else { Refusal::NothingToSell.text() }); }
                for traded in 0..requested {
                    // Reprice every crate. The first refusal leaves this crate and its cost untouched.
                    let result = if matches!(self, Self::Buy(..)) { pilot.buy(galaxy, good) } else { pilot.sell(galaxy, good) };
                    if let Err(why) = result {
                        if traded == 0 { return Err(why.text()); }
                        return Ok(Receipt::Trade { requested, traded, stopped: Some(why) });
                    }
                }
                return Ok(Receipt::Trade { requested, traded: requested, stopped: None });
            }
            Self::Fit(fitting) => pilot.fit(fitting).map_err(|why| why.text())?,
            Self::Settle => pilot.settle().map_err(|why| why.text())?,
            Self::Free => return pilot.set_free(galaxy.systems[pilot.system].order).map(Receipt::Freed).map_err(|why| why.text()),
            Self::Service => { pilot.service(); }
            Self::Take(id) => if let Some(why) = pilot.accept(galaxy, id) { return Err(why); },
            Self::GiveUp(id) => pilot.drop_job(id),
        }
        Ok(Receipt::Done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::SYSTEMS;

    #[test]
    fn a_partial_order_reports_only_the_crates_that_moved() {
        let mut c = Career::new(1984);
        let galaxy = Galaxy::new(c.seed, SYSTEMS);
        c.ship.hold[0] = c.ship.space() - 2;
        let before = c.credits;
        let receipt = Order::Buy(GoodId::Flour, 5).apply(&mut c, &galaxy);
        assert_eq!(receipt, Ok(Receipt::Trade { requested: 5, traded: 2, stopped: Some(Refusal::Space) }));
        assert_eq!(c.ship.hold[1], 2);
        assert!(c.credits < before);
        let sold = Order::SellAll(GoodId::Flour).apply(&mut c, &galaxy);
        assert_eq!(sold, Ok(Receipt::Trade { requested: 2, traded: 2, stopped: None }));
        assert_eq!(c.ship.hold[1], 0);
        let empty = Order::SellAll(GoodId::Flour).apply(&mut c, &galaxy);
        assert_eq!(empty, Err(Refusal::NothingToSell.text()));
    }
}
