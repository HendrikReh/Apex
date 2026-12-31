//! The on-disk boundary. No decoded indices are used by the game before validation.

use super::*;
use crate::{market::CAPTIVES, work::{MOST, Task}};
use std::{collections::HashSet, io::{ErrorKind, Read}, path::Path};

pub const LIMIT: u64 = 2 * 1024 * 1024;
const MONEY: i64 = 1_000_000_000_000;
const DAYS: f32 = 10_000_000.0;
/// Earlier repairs sometimes rounded just above a whole hull.
const WHOLE: f32 = 1.00001;

pub fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, reason)
}

pub fn read(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() > limit {
        return Err(invalid("unexpected file type or length"));
    }
    let mut bytes = vec![];
    std::fs::File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(invalid("file too large"));
    }
    Ok(bytes)
}

#[derive(Deserialize)]
struct Header {
    version: u64,
}

pub fn version(bytes: &[u8]) -> io::Result<u64> {
    if bytes.len() as u64 > LIMIT { return Err(invalid("career too large")); }
    let version = serde_json::from_slice::<Header>(bytes).map_err(|_| invalid("unreadable career header"))?.version;
    if version > SAVE_VERSION as u64 {
        return Err(io::Error::new(ErrorKind::Unsupported, "this career needs a newer Apex"));
    }
    if version == 0 { return Err(invalid("unknown career version")); }
    Ok(version)
}

// Missing fields identify the old format. An explicit null is damaged data.
fn present<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

// All versions use indexed cargo. Only the first allowed the shorter original catalogue.
#[derive(Deserialize)]
struct Snapshot {
    seed: u64,
    #[serde(default)]
    generation: crate::galaxy::Generation,
    credits: i64,
    system: usize,
    day: f32,
    #[serde(default)]
    ship: crate::ships::ShipId,
    fuel: f32,
    hull: f32,
    hold: Vec<u32>,
    paid: Vec<i64>,
    fittings: [u8; 6],
    shifts: Vec<Shift>,
    record: Record,
    trained: bool,
    #[serde(default, deserialize_with = "present")]
    price: Option<i64>,
    #[serde(default, deserialize_with = "present")]
    writs: Option<Writs>,
    #[serde(default, deserialize_with = "present")]
    rescued: Option<u32>,
    #[serde(default)]
    known: [u8; 3],
    #[serde(default)]
    jobs: Vec<Job>,
    #[serde(default)]
    taken: Vec<crate::work::JobId>,
}

fn unique<T: Eq + std::hash::Hash>(iter: impl Iterator<Item = T>) -> bool {
    let mut seen = HashSet::new();
    iter.into_iter().all(|v| seen.insert(v))
}

fn job_ok(job: &Job) -> bool {
    if job.place() >= SYSTEMS || !(1..=1_000_000).contains(&job.pay) || !(0.0..=DAYS).contains(&job.by) {
        return false;
    }
    let count = |left, of, max| left > 0 && left <= of && of <= max;
    match &job.task {
        Task::Hunt { name, .. } => !name.trim().is_empty() && name.len() <= 128 && !name.chars().any(char::is_control),
        Task::Escort { left, of, .. } => count(*left, *of, 4),
        Task::Clear { left, of, .. } => count(*left, *of, 5),
        Task::Sink { left, of, .. } => count(*left, *of, 2),
    }
}

pub fn decode(bytes: &[u8]) -> io::Result<Career> {
    let version = version(bytes)?;
    let s: Snapshot = serde_json::from_slice(bytes).map_err(|_| invalid("invalid career fields"))?;
    if s.ship != crate::ships::ShipId::Saltwing || s.system >= SYSTEMS || s.fittings.iter().zip(Fitting::ALL).any(|(&n, f)| n > f.tiers())
        || !(0.0..=DAYS).contains(&s.day) || !(0.0..=WHOLE).contains(&s.hull)
        || !(0.0..=ship::tank(s.fittings[Fitting::Drive as usize]) + 0.001).contains(&s.fuel)
        || !(0..=MONEY).contains(&s.credits) || s.known.iter().any(|&v| v > 3)
    {
        return Err(invalid("invalid ship or balances"));
    }
    let n = s.hold.len();
    let capacity = ship::capacity(s.fittings[Fitting::Hold as usize]) as u64;
    if (n != GOODS.len() && !(version == 1 && n == 12)) || s.paid.len() != n
        || s.hold.iter().map(|&v| v as u64).sum::<u64>() > capacity
        || s.hold.iter().zip(&s.paid).any(|(&qty, &paid)| !(0..=qty as i64 * 1_000_000).contains(&paid))
    {
        return Err(invalid("invalid cargo"));
    }
    let r = &s.record;
    if r.visited.is_empty() || r.visited.len() > SYSTEMS || !r.visited.contains(&HOME) || !r.visited.contains(&s.system)
        || r.visited.iter().any(|&i| i >= SYSTEMS) || !unique(r.visited.iter()) || r.visited.len() > r.jumps as usize + 1
        || [r.jumps, r.berths, r.raiders, r.crates_sold, r.jobs, r.guarded, r.robbed, r.freed].into_iter().any(|n| n > 100_000_000)
        || !(-MONEY..=MONEY).contains(&r.profit) || !(0..=MONEY).contains(&r.earned)
    {
        return Err(invalid("invalid progression"));
    }
    if s.jobs.len() > MOST || s.taken.len() > 40 || !unique(s.taken.iter()) || !unique(s.jobs.iter().map(|j| j.id))
        || s.jobs.iter().any(|j| !job_ok(j)) || s.jobs.iter().filter(|j| matches!(j.task, Task::Escort { .. })).count() > 1
    {
        return Err(invalid("invalid jobs"));
    }
    if s.shifts.len() > SYSTEMS * GOODS.len() || !unique(s.shifts.iter().map(|v| (v.system, v.good)))
        || s.shifts.iter().any(|v| v.system.0 >= SYSTEMS
            || !(0.0..=s.day).contains(&v.day) || !(-1_000_000.0..=1_000_000.0).contains(&v.amount))
    {
        return Err(invalid("invalid station stock"));
    }
    let mut hold = [0; GOODS.len()];
    let mut paid = [0; GOODS.len()];
    hold[..n].copy_from_slice(&s.hold);
    paid[..n].copy_from_slice(&s.paid);
    // A positive legacy total used to make the entire group liable, even if some were rescued.
    let (writs, rescued) = match (version, s.price, s.writs, s.rescued) {
        (1 | 2, price, None, None) => (
            Writs { legacy: price.unwrap_or_default(), ..Writs::default() },
            if paid[CAPTIVES] == 0 { hold[CAPTIVES] } else { 0 },
        ),
        (3, None, Some(writs), Some(rescued)) => (writs, rescued),
        _ => return Err(invalid("inconsistent writs or cargo history")),
    };
    if [writs.criminal, writs.private, writs.legacy].into_iter().any(|v| !(0..=MONEY).contains(&v)) {
        return Err(invalid("invalid writs"));
    }
    let bought = hold[CAPTIVES].checked_sub(rescued).ok_or_else(|| invalid("invalid rescue count"))?;
    if (bought == 0) != (paid[CAPTIVES] == 0) || paid[CAPTIVES] > bought as i64 * 1_000_000 {
        return Err(invalid("invalid captive costs"));
    }
    Ok(Career {
        version: SAVE_VERSION, seed: s.seed, generation: s.generation, credits: s.credits, system: s.system, day: s.day,
        ship: OwnedShip { design: s.ship, fuel: s.fuel, hull: s.hull.min(1.0), hold, paid, rescued, fittings: s.fittings },
        shifts: s.shifts, record: s.record, trained: s.trained, writs,
        known: s.known, jobs: s.jobs, taken: s.taken,
    })
}

pub fn encode(career: &Career) -> io::Result<Vec<u8>> {
    if career.version != SAVE_VERSION { return Err(invalid("unexpected live career version")); }
    let bytes = serde_json::to_vec_pretty(career)?;
    decode(&bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod compatibility {
    use super::*;
    use serde_json::{Value, json};

    const LOADED: &[u8] = include_bytes!("../../tests/fixtures/apex-0.1.0.json");

    #[test]
    fn only_regular_files_within_the_limit_are_read() {
        crate::career::scratch(|d| {
            let path = d.join("some.json");
            let size = |n| std::fs::File::create(&path).unwrap().set_len(n).unwrap();
            size(64);
            assert_eq!(read(&path, 64).unwrap().len(), 64);
            // The second is mostly a hole. Its length alone has to be enough to refuse it.
            for n in [65, 1 << 40] {
                size(n);
                assert_eq!(read(&path, 64).unwrap_err().kind(), ErrorKind::InvalidData);
            }
            size(8);
            let link = d.join("link.json");
            std::os::unix::fs::symlink(&path, &link).unwrap();
            let pipe = d.join("pipe.json");
            assert!(std::process::Command::new("/usr/bin/mkfifo").arg(&pipe).status().unwrap().success());
            for odd in [link.as_path(), pipe.as_path(), d] {
                assert_eq!(read(odd, LIMIT).unwrap_err().kind(), ErrorKind::InvalidData, "{odd:?}");
            }
            assert_eq!(read(&d.join("missing.json"), LIMIT).unwrap_err().kind(), ErrorKind::NotFound);
        });
    }

    #[test]
    fn migration_is_lossless_and_idempotent() {
        for bytes in [LOADED, include_bytes!("../../tests/fixtures/early-v1.json").as_slice(), include_bytes!("../../tests/fixtures/apex-v2.json").as_slice()] {
            let one = encode(&decode(bytes).unwrap()).unwrap();
            let two = encode(&decode(&one).unwrap()).unwrap();
            assert_eq!(one, two);
            let mut raw = serde_json::from_slice::<Value>(bytes).unwrap();
            raw["version"] = json!(SAVE_VERSION);
            raw["generation"] = json!("drift_v1");
            raw["ship"] = json!("saltwing");
            let legacy = raw.as_object_mut().unwrap().remove("price").unwrap_or(json!(0));
            raw["writs"] = json!({"criminal":0, "private":0, "legacy":legacy});
            raw["rescued"] = json!(raw["hold"][CAPTIVES].as_u64().unwrap_or(0));
            if raw["hold"].as_array().unwrap().len() == 12 {
                assert!(decode(&serde_json::to_vec(&raw).unwrap()).is_err());
            } else {
                assert_eq!(raw, serde_json::from_slice::<Value>(&two).unwrap());
            }
        }
    }

    #[test]
    fn migration_keeps_ambiguous_costs_and_never_guesses_at_crimes() {
        let mut raw: Value = serde_json::from_slice(LOADED).unwrap();
        raw["record"]["raiders"] = json!(1000);
        for cost in [0, 1500] {
            raw["paid"][CAPTIVES] = json!(cost);
            let mut c = decode(&serde_json::to_vec(&raw).unwrap()).unwrap();
            assert_eq!(c.writs, Writs { legacy: 675, ..Writs::default() });
            assert_eq!((c.ship.hold[CAPTIVES], c.ship.paid[CAPTIVES]), (2, cost));
            assert_eq!(c.ship.rescued(), if cost == 0 { 2 } else { 0 });
            c.scoop(CAPTIVES).unwrap();
            let mut back = decode(&encode(&c).unwrap()).unwrap();
            assert_eq!(back.searched().rescued, if cost == 0 { 3 } else { 1 });
        }
    }

    #[test]
    fn mixed_cargo_and_writs_require_consistent_version_three_fields() {
        let bytes = include_bytes!("../../tests/fixtures/apex-v3.json");
        let c = decode(bytes).unwrap();
        assert_eq!(c.writs, Writs { criminal: 350, private: 425, legacy: 675 });
        assert_eq!((c.ship.rescued(), c.ship.hold[CAPTIVES], c.ship.paid[CAPTIVES]), (1, 2, 1500));
        let fixture: Value = serde_json::from_slice(bytes).unwrap();
        assert_eq!(fixture, serde_json::to_value(&c).unwrap());
        for (ptr, val) in [
            ("/writs/criminal", json!(-1)), ("/writs/legacy", json!(-1)), ("/writs/private", json!(i64::MAX)),
            ("/rescued", json!(3)), ("/rescued", json!(2)), ("/paid/14", json!(0)), ("/paid/14", json!(1_000_001)),
            ("/version", json!(2)),
        ] {
            let mut bad = fixture.clone();
            *bad.pointer_mut(ptr).unwrap() = val;
            assert!(decode(&serde_json::to_vec(&bad).unwrap()).is_err(), "{ptr}");
        }
        for field in ["writs", "rescued"] {
            let mut bad = fixture.clone();
            bad.as_object_mut().unwrap().remove(field);
            assert!(decode(&serde_json::to_vec(&bad).unwrap()).is_err());
        }
    }

    #[test]
    fn unknown_generation_cannot_reinterpret_a_saved_system() {
        let mut raw = serde_json::from_slice::<Value>(LOADED).unwrap();
        raw["generation"] = json!("unknown");
        assert!(decode(&serde_json::to_vec(&raw).unwrap()).is_err());
    }

    #[test]
    fn only_a_playable_design_can_load_as_the_active_ship() {
        for id in ["burr", "unknown"] {
            let mut raw = serde_json::from_slice::<Value>(LOADED).unwrap();
            raw["ship"] = json!(id);
            assert!(decode(&serde_json::to_vec(&raw).unwrap()).is_err());
        }
    }

    #[test]
    fn legacy_saltwing_preserves_equipment_and_flight_characteristics() {
        use crate::combat::{Loadout, Ship};
        for (bytes, tiers, fuel, hull, range, capacity, count, damage, cooling) in [
            (include_bytes!("../../tests/fixtures/early-v1.json").as_slice(), [0, 0, 1, 0, 0, 1], 2.8, 84.0, 7.0, 16, 5, 9.0, 0.22),
            (LOADED, [0, 0, 1, 0, 0, 1], 3.0, 100.0, 7.0, 16, 10, 9.0, 0.22),
            (include_bytes!("../../tests/fixtures/apex-v2.json").as_slice(), [2, 2, 1, 1, 1, 1], 3.0, 100.0, 9.0, 40, 10, 14.94, 0.319),
        ] {
            let c = decode(bytes).unwrap();
            let ship = &c.ship;
            assert_eq!(ship.design_id(), crate::ships::ShipId::Saltwing);
            assert_eq!(Fitting::ALL.map(|f| ship.fitted(f)), tiers);
            assert_eq!((ship.fuel, ship.range(), ship.space(), ship.loaded()), (fuel, range, capacity, count));
            let handling = ship.design_id().design().handling;
            assert_eq!((handling.speed, handling.boost, handling.accel, handling.snap), (160.0, 340.0, 95.0, 5.0));
            assert_eq!(handling.turn.to_array(), [1.15, 0.75, 2.3]);
            let live = Ship::new(Loadout::Owned(ship), 1.0);
            assert_eq!((live.hull(), live.shield(), live.radius()), (hull, 120.0, 5.5));
            assert!((live.damage() - damage).abs() < 0.00001);
            assert!((live.cooling() - cooling).abs() < 0.00001);
        }
    }

    /// Earlier builds wrote what a repair had rounded up.
    #[test]
    fn a_hull_rounded_up_by_an_earlier_build_still_loads() {
        let mut raw: Value = serde_json::from_slice(include_bytes!("../../tests/fixtures/early-v1.json")).unwrap();
        raw["hull"] = json!(1.0f32 + f32::EPSILON);
        let c = decode(&serde_json::to_vec(&raw).unwrap()).unwrap();
        assert_eq!(c.ship.hull, 1.0);
        assert!(encode(&c).is_ok());
    }

    #[test]
    fn invalid_fields_do_not_enter_the_game() {
        for (pointer, value) in [
            ("/jobs/0/task/Escort/of", json!(0)), ("/jobs/0/task/Escort/left", json!(4)), ("/jobs/0/task/Escort/to", json!(240)),
            ("/jobs/1/task/Hunt/system", json!(9999)), ("/jobs/1/id", json!(63)), ("/jobs/0/pay", json!(-5)),
            ("/record/visited", json!([])), ("/record/visited", json!([0,54,300])), ("/record/jobs", json!(u32::MAX)),
            ("/hold/1", json!(u32::MAX)), ("/hold/1", json!(35)), ("/paid/1", json!(-1)), ("/paid/0", json!(4)),
            ("/shifts/0/good", json!(15)), ("/shifts/0/system", json!(500)), ("/fittings/5", json!(2)), ("/known/0", json!(7)),
            ("/fuel", json!(15)), ("/hull", json!(1.1)), ("/day", json!(-0.2)), ("/price", json!(i64::MAX)), ("/price", Value::Null),
        ] {
            let mut raw: Value = serde_json::from_slice(LOADED).unwrap();
            *raw.pointer_mut(pointer).unwrap() = value;
            assert_eq!(decode(&serde_json::to_vec(&raw).unwrap()).unwrap_err().kind(), ErrorKind::InvalidData, "{pointer}");
        }
        let mut bad = decode(LOADED).unwrap();
        bad.ship.hull = f32::NAN;
        assert!(encode(&bad).is_err());
        assert!(decode(&vec![0; LIMIT as usize + 1]).is_err());
        assert_eq!(decode(br#"{"version":99,"unfamiliar":true}"#).unwrap_err().kind(), ErrorKind::Unsupported);
    }
}
