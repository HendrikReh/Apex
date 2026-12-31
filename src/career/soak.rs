//! Whole careers made of random decisions. Whatever a pilot can do has to leave a career that adds up, saves and loads.

use super::{*, disk, station::{Order, Receipt}, store::Writer};
use crate::{folk::{DiscoveryId, Side}, galaxy::Rng, law, market::CAPTIVES, work::JobId};

/// Seeds that once found a mistake. They always come first.
const KEPT: [u64; 0] = [];

/// `APEX_SOAK` asks for so many times as many, `APEX_SOAK_SEED` repeats the one from a failure.
pub(crate) fn seeds(few: u64) -> Vec<u64> {
    let number = |name| std::env::var(name).ok().map(|v| v.parse::<u64>().unwrap_or_else(|_| panic!("{name} needs a number")));
    if let Some(seed) = number("APEX_SOAK_SEED") { return vec![seed]; }
    KEPT.into_iter().chain(0..few * number("APEX_SOAK").unwrap_or(1)).collect()
}

/// Everything that belongs to the pilot, down to the last digit.
fn whole(c: &Career) -> Vec<u8> {
    disk::encode(c).unwrap_or_else(|e| panic!("cannot be saved, {e}: {c:?}"))
}

fn paid(c: &Career) -> i64 { c.ship.paid.iter().sum() }

fn order(c: &mut Career, galaxy: &Galaxy, rng: &mut Rng) {
    let good = GOODS[rng.below(GOODS.len())].id;
    let what = match rng.below(12) {
        0..4 => Order::Buy(good, 1 + rng.below(6) as u32),
        4 | 5 => Order::Sell(good),
        6 => Order::SellAll(good),
        7 => Order::Fit(rng.pick(&Fitting::ALL)),
        8 => Order::Service,
        9 => rng.pick(&[Order::Settle, Order::Free]),
        10 => {
            let board = c.offers(galaxy);
            // One in four asks for a job that is not on the board.
            Order::Take(if board.is_empty() || rng.below(4) == 0 { JobId(rng.next()) } else { board[rng.below(board.len())].id })
        }
        _ => Order::GiveUp(if c.jobs.is_empty() { JobId(rng.next()) } else { c.jobs[rng.below(c.jobs.len())].id }),
    };
    let (old, bytes) = (c.clone(), whole(c));
    let (credits, value, crates) = (c.credits, paid(c), c.ship.loaded());
    match what.apply(c, galaxy) {
        Err(why) => assert_eq!(whole(c), bytes, "{what:?} was refused with “{why}” and still changed something"),
        Ok(Receipt::Trade { requested, traded, stopped }) => {
            assert!(traded > 0 && traded <= requested && (traded < requested) == stopped.is_some(), "{what:?}: {traded} of {requested}, {stopped:?}");
            let slot = good.slot();
            let moved = c.ship.hold[slot] as i64 - old.ship.hold[slot] as i64;
            let sold = c.record.crates_sold - old.record.crates_sold;
            assert_eq!(if matches!(what, Order::Buy(..)) { (moved, sold) } else { (-moved, traded) }, (traded as i64, sold), "{what:?}");
            assert_eq!(c.ship.loaded() as i64 - crates as i64, moved, "{what:?} touched other goods");
            // What a crate cost moves from the purse to the hold and back. Only the profit is new money.
            assert_eq!(c.credits - credits, c.record.profit - old.record.profit - (paid(c) - value), "{what:?}: money appeared or vanished");
        }
        Ok(Receipt::Freed(n)) => assert_eq!((n, c.ship.hold[CAPTIVES], c.credits), (old.ship.hold[CAPTIVES], 0, credits + 120 * n as i64)),
        Ok(Receipt::Done) => match what {
            Order::Service => {
                assert_eq!(c.ship.hold, old.ship.hold);
                assert!(c.credits <= credits && c.ship.fuel >= old.ship.fuel && c.ship.hull >= old.ship.hull);
                assert!(!galaxy.in_range(c.system, c.ship.fuel).is_empty(), "stranded at {}", c.system);
            }
            Order::Settle => assert_eq!((c.writs.due(), c.credits), (0, credits - old.writs.due())),
            Order::Fit(f) => assert_eq!((c.ship.fitted(f), c.credits), (old.ship.fitted(f) + 1, credits - f.price(old.ship.fitted(f)))),
            _ => assert_eq!((c.credits, &c.ship.hold), (credits, &old.ship.hold)),
        },
    }
}

fn flight(c: &mut Career, galaxy: &Galaxy, rng: &mut Rng) {
    let law = galaxy.systems[c.system].order;
    let job = |c: &Career, rng: &mut Rng| (!c.jobs.is_empty() && rng.below(2) == 0).then(|| c.jobs[rng.below(c.jobs.len())].id);
    let full = c.ship.loaded() == c.ship.space();
    match rng.below(12) {
        0..4 => {
            let near = galaxy.in_range(c.system, c.ship.range() + 2.0);
            let to = near[rng.below(near.len())];
            let before = whole(c);
            match c.can_jump(galaxy, to) {
                Ok(jump) => {
                    let (fuel, day) = (c.ship.fuel, c.day);
                    c.jump(jump);
                    assert!(c.system == to && c.day > day && c.ship.fuel < fuel);
                    c.overdue();
                }
                Err(_) => assert_eq!(whole(c), before),
            }
        }
        4 => { assert_eq!(c.scoop(rng.below(GOODS.len())).is_err(), full); }
        5 => { let _ = c.deal(galaxy); }
        6 => { c.barter(); }
        7 => {
            let fine = c.exposure();
            let (purse, debt) = (c.credits, c.writs.due());
            if rng.below(2) == 0 { c.searched(); } else { c.surrender(); }
            assert!(!c.ship.smuggling() && c.ship.hold[CAPTIVES] == 0);
            // Paid at once or owed from now on: together it is the fine, not more and not less.
            assert_eq!((purse - c.credits) + (c.writs.due() - debt), fine);
        }
        8 => { law::jettison(c, law, rng.below(2) == 0); assert_eq!(c.exposure(), GOODS[CAPTIVES].fine * c.ship.liable(CAPTIVES) as i64); }
        9 => {
            let side = rng.pick(&[Side::Raider, Side::Hunter, Side::Hauler, Side::Warden, Side::Muster]);
            let (mark, ward) = (job(c, rng), job(c, rng).filter(|_| side == Side::Hauler));
            let jobs = c.jobs.len();
            if let Some(claim) = c.wreck(side, rng.below(4) > 0, rng.unit(), law, mark, ward).1 { c.redeem(claim); }
            assert!(c.jobs.len() <= jobs);
        }
        10 => {
            if let Some(id) = job(c, rng) { c.convoy(id, rng.below(3) > 0); }
            if rng.below(3) == 0 { let writ = c.writs.issue(); c.writs.defeat(writ); assert_eq!(c.writs.bounty(), 0); }
            if rng.below(8) == 0 { c.study(DiscoveryId::ALL[rng.below(3)]); }
        }
        _ => { c.bill(150); }
    }
    if rng.below(3) == 0 { c.berth(rng.unit() * 1.2); }
}

/// The same decisions, with a trip to the disk and back after some of them.
fn live(seed: u64, steps: usize, reload: usize) -> Career {
    let galaxy = Galaxy::new(seed, SYSTEMS);
    let mut rng = Rng::new(seed ^ 0x50A4);
    let mut c = Career::new(seed);
    // Some begin rich, or most fittings would never be seen.
    if seed % 2 == 1 { c.credits = 60_000; }
    for step in 0..steps {
        let told = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if rng.below(3) < 2 { order(&mut c, &galaxy, &mut rng) } else { flight(&mut c, &galaxy, &mut rng) }
            assert!(c.credits >= 0 && c.ship.loaded() <= c.ship.space() && c.jobs.len() <= crate::work::MOST);
            let bytes = whole(&c);
            if reload > 0 && step % reload == 0 { c = disk::decode(&bytes).unwrap(); }
            assert_eq!(whole(&c), bytes, "changed by saving");
        }));
        if let Err(why) = told {
            eprintln!("APEX_SOAK_SEED={seed} repeats this career. It went wrong at step {step}.");
            std::panic::resume_unwind(why);
        }
    }
    c
}

#[test]
fn soak_random_careers_add_up_and_survive_the_disk() {
    let (mut jumps, mut sold, mut jobs, mut fitted) = (0, 0, 0, 0);
    for seed in seeds(48) {
        let c = live(seed, 400, 0);
        assert_eq!(whole(&c), whole(&live(seed, 400, 7)), "APEX_SOAK_SEED={seed}: a pilot who reloads lives another life");
        jumps += c.record.jumps;
        sold += c.record.crates_sold;
        jobs += c.record.jobs;
        fitted += c.ship.fittings.iter().map(|n| *n as u32).sum::<u32>();
    }
    println!("{jumps} jumps, {sold} crates sold, {jobs} jobs done, {fitted} fittings");
    // Careers in which nothing happens would prove nothing.
    if std::env::var_os("APEX_SOAK_SEED").is_none() { assert!(jumps > 300 && sold > 900 && jobs > 5 && fitted > 90); }
}

#[test]
fn soak_a_career_goes_through_many_sessions() {
    for seed in seeds(2) {
        scratch(|dir| {
            let galaxy = Galaxy::new(seed, SYSTEMS);
            let mut rng = Rng::new(seed);
            let mut c = Career::new(seed);
            for session in 0..25 {
                let mut writer = Writer::open(dir).unwrap();
                if session > 0 {
                    let back = Career::load(dir).unwrap();
                    assert_eq!(whole(&back), whole(&c), "seed {seed}, session {session}");
                    c = back;
                }
                for _ in 0..3 {
                    order(&mut c, &galaxy, &mut rng);
                    flight(&mut c, &galaxy, &mut rng);
                    writer.save(&c, rng.below(2) == 0).unwrap();
                }
                let names = || std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap());
                assert!(names().filter(|n| n.starts_with("previous-")).count() <= 3, "seed {seed}: backups pile up");
                assert!(names().count() <= 6, "seed {seed}: {:?}", names().collect::<Vec<_>>());
            }
        });
    }
}

/// Every Drift has to be playable, not only the few that somebody has looked at.
#[test]
fn soak_every_drift_is_connected_and_leaves_the_way_in_free() {
    for seed in seeds(24) {
        let galaxy = Galaxy::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15), SYSTEMS);
        let mut reached = vec![false; SYSTEMS];
        let mut next = vec![HOME];
        while let Some(i) = next.pop() {
            if !std::mem::replace(&mut reached[i], true) { next.extend(galaxy.in_range(i, BASE_RANGE)); }
        }
        assert!(reached.iter().all(|r| *r), "APEX_SOAK_SEED={seed}: {:?} is cut off", reached.iter().position(|r| !r));
        for system in &galaxy.systems { crate::adrift::clear_of_the_way(system); }
    }
}
