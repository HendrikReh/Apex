//! The on-disk boundary. No decoded indices are used by the game before validation.

use super::*;
use crate::work::{MOST, Task};
use std::{collections::HashSet, io::{ErrorKind, Read}, path::Path};

pub const LIMIT: u64 = 2 * 1024 * 1024;
const MONEY: i64 = 1_000_000_000_000;
const DAYS: f32 = 10_000_000.0;
/// A whole hull, with room for what repairs in earlier builds rounded up.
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

// Both generations used indexed cargo. Only the first allowed the shorter original catalogue.
#[derive(Deserialize)]
struct Snapshot {
    seed: u64,
    credits: i64,
    system: usize,
    day: f32,
    fuel: f32,
    hull: f32,
    hold: Vec<u32>,
    paid: Vec<i64>,
    fittings: [u8; 6],
    shifts: Vec<Shift>,
    record: Record,
    trained: bool,
    #[serde(default)]
    price: i64,
    #[serde(default)]
    known: [u8; 3],
    #[serde(default)]
    jobs: Vec<Job>,
    #[serde(default)]
    taken: Vec<u64>,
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
    if s.system >= SYSTEMS || s.fittings.iter().zip(Fitting::ALL).any(|(&n, f)| n > f.tiers())
        || !(0.0..=DAYS).contains(&s.day) || !(0.0..=WHOLE).contains(&s.hull)
        || !(0.0..=BASE_RANGE + 2.0 * s.fittings[Fitting::Drive as usize] as f32 + 0.001).contains(&s.fuel)
        || !(0..=MONEY).contains(&s.credits) || !(0..=MONEY).contains(&s.price) || s.known.iter().any(|&v| v > 3)
    {
        return Err(invalid("invalid ship or balances"));
    }
    let n = s.hold.len();
    let capacity = 16 + 12 * s.fittings[Fitting::Hold as usize] as u64;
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
        || s.shifts.iter().any(|v| v.system >= SYSTEMS || v.good >= GOODS.len()
            || !(0.0..=s.day).contains(&v.day) || !(-1_000_000.0..=1_000_000.0).contains(&v.amount))
    {
        return Err(invalid("invalid station stock"));
    }
    let mut hold = [0; GOODS.len()];
    let mut paid = [0; GOODS.len()];
    hold[..n].copy_from_slice(&s.hold);
    paid[..n].copy_from_slice(&s.paid);
    Ok(Career {
        version: SAVE_VERSION, seed: s.seed, credits: s.credits, system: s.system, day: s.day, fuel: s.fuel, hull: s.hull.min(1.0),
        hold, paid, fittings: s.fittings, shifts: s.shifts, record: s.record, trained: s.trained, price: s.price,
        known: s.known, jobs: s.jobs, taken: s.taken,
    })
}

pub fn encode(career: &Career) -> io::Result<Vec<u8>> {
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
    fn migration_is_lossless_and_idempotent() {
        for bytes in [LOADED, include_bytes!("../../tests/fixtures/early-v1.json").as_slice(), include_bytes!("../../tests/fixtures/apex-v2.json").as_slice()] {
            let one = encode(&decode(bytes).unwrap()).unwrap();
            let two = encode(&decode(&one).unwrap()).unwrap();
            assert_eq!(one, two);
            let mut raw = serde_json::from_slice::<Value>(bytes).unwrap();
            raw["version"] = json!(SAVE_VERSION);
            if raw["hold"].as_array().unwrap().len() == 12 {
                assert!(decode(&serde_json::to_vec(&raw).unwrap()).is_err());
            } else {
                assert_eq!(raw, serde_json::from_slice::<Value>(&two).unwrap());
            }
        }
    }

    /// Earlier builds wrote what a repair had rounded up.
    #[test]
    fn a_hull_rounded_up_by_an_earlier_build_still_loads() {
        let mut raw: Value = serde_json::from_slice(include_bytes!("../../tests/fixtures/early-v1.json")).unwrap();
        raw["hull"] = json!(1.0f32 + f32::EPSILON);
        let c = decode(&serde_json::to_vec(&raw).unwrap()).unwrap();
        assert_eq!(c.hull, 1.0);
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
            ("/fuel", json!(15)), ("/hull", json!(1.1)), ("/day", json!(-0.2)), ("/price", json!(i64::MAX)),
        ] {
            let mut raw: Value = serde_json::from_slice(LOADED).unwrap();
            *raw.pointer_mut(pointer).unwrap() = value;
            assert_eq!(decode(&serde_json::to_vec(&raw).unwrap()).unwrap_err().kind(), ErrorKind::InvalidData, "{pointer}");
        }
        let mut bad = decode(LOADED).unwrap();
        bad.hull = f32::NAN;
        assert!(encode(&bad).is_err());
        assert!(decode(&vec![0; LIMIT as usize + 1]).is_err());
        assert_eq!(decode(br#"{"version":99,"unfamiliar":true}"#).unwrap_err().kind(), ErrorKind::Unsupported);
    }
}
