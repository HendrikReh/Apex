//! Exercise checkpoint recovery and timing against disposable directories.

use super::*;
use crate::{career::{SYSTEMS, scratch}, market::{GOODS, Shift}};

#[test]
fn one_writer_and_an_interrupted_save() {
    scratch(|d| {
        let mut first = Writer::open(d).unwrap();
        first.save(&Career::new(1), false).unwrap();
        assert!(Writer::open(d).is_err());
        fs::write(d.join("career.json.part"), b"partial").unwrap();
        drop(first);
        let mut second = Writer::open(d).unwrap();
        assert_eq!(Career::load(d).unwrap().seed, 1);
        second.save(&Career::new(2), false).unwrap();
        assert_eq!(previous(d).unwrap().seed, 1);
        second.retire().unwrap();
        drop(second);
        assert!(Writer::open(d).is_err());
    });
}

#[test]
fn rapid_trades_and_recovery_keep_distinct_history() {
    scratch(|d| {
        let mut w = Writer::open(d).unwrap();
        assert!(w.recover().is_err());
        for n in 0..6 { w.save(&Career::new(n), false).unwrap(); }
        for n in 6..10 { w.save(&Career::new(n), true).unwrap(); }
        assert_eq!(history(d).unwrap().len(), 3);
        assert_eq!(previous(d).unwrap().seed, 5);
        for n in 1..=2 {
            let bad = format!("torn {n}");
            fs::write(d.join(PRIMARY), &bad).unwrap();
            assert!(w.save(&Career::new(10), false).is_err());
            assert_eq!(w.recover().unwrap().seed, 5);
            assert_eq!(fs::read_to_string(d.join(format!("unreadable-{n}.json"))).unwrap(), bad);
        }
        let future = br#"{"version":300}"#;
        fs::write(d.join(PRIMARY), future).unwrap();
        assert_eq!(w.recover().unwrap_err().kind(), ErrorKind::Unsupported);
        assert!(w.save(&Career::new(11), false).is_err());
        assert_eq!(fs::read(d.join(PRIMARY)).unwrap(), future);
    });
}

#[test]
fn migration_copy_survives_failed_rotation() {
    scratch(|d| {
        let mut w = Writer::open(d).unwrap();
        let original = include_bytes!("../../../tests/fixtures/early-v1.json");
        fs::write(d.join(PRIMARY), original).unwrap();
        w.save(&Career::load(d).unwrap(), false).unwrap();
        let live = fs::read(d.join(PRIMARY)).unwrap();
        fs::create_dir(d.join("previous-2.json.part")).unwrap();
        assert!(w.save(&Career::new(55), false).is_err());
        assert_eq!(fs::read(d.join(PRIMARY)).unwrap(), live);
        assert_eq!(fs::read(d.join(BEFORE)).unwrap(), original);
    });
}

#[test]
fn late_career_checkpoint_sample() {
    scratch(|d| {
        let mut c = disk::decode(include_bytes!("../../../tests/fixtures/apex-0.1.0.json")).unwrap();
        c.record.visited = (0..SYSTEMS).collect();
        c.record.jumps = 4000;
        c.day = 5000.0;
        c.shifts = (0..SYSTEMS * GOODS.len()).map(|i| Shift { system: crate::galaxy::SystemId(i / GOODS.len()), good: GOODS[i % GOODS.len()].id, day: c.day, amount: -3.0 }).collect();
        let mut writer = Writer::open(d).unwrap();
        writer.save(&c, false).unwrap();
        let mut ms = Vec::new();
        for _ in 0..20 {
            c.credits += 1;
            let start = Instant::now();
            writer.save(&c, false).unwrap();
            ms.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        ms.sort_by(f64::total_cmp);
        println!("APEX_SAMPLE {}", serde_json::json!({
            "seed": c.seed, "bytes": d.join(PRIMARY).metadata().unwrap().len(), "writes": ms.len(),
            "p50_ms": ms[9], "p95_ms": ms[18], "p99_ms": ms[19], "max_ms": ms[19],
        }));
        println!("20 writes, {} bytes, median {:.2} ms, p95 {:.2} ms, max {:.2} ms", d.join(PRIMARY).metadata().unwrap().len(), ms[9], ms[18], ms[19]);
        assert_eq!(Career::load(d).unwrap().credits, c.credits);
    });
}

#[test]
fn migration_copy_recovers_when_no_rotating_backup_survives() {
    scratch(|d| {
        let mut writer = Writer::open(d).unwrap();
        let original = include_bytes!("../../../tests/fixtures/early-v1.json");
        fs::write(d.join(BEFORE), original).unwrap();
        fs::write(d.join(PRIMARY), b"incomplete").unwrap();
        fs::write(snapshot(d, 1), b"incomplete").unwrap();
        assert_eq!(writer.recover().unwrap().seed, 1984);
        assert_eq!(fs::read(d.join(BEFORE)).unwrap(), original);
        assert_eq!(fs::read(d.join("unreadable-1.json")).unwrap(), b"incomplete");
    });
}

#[test]
fn an_oversized_or_misplaced_checkpoint_can_be_recovered() {
    scratch(|d| {
        let mut w = Writer::open(d).unwrap();
        for n in 1..=2 { w.save(&Career::new(n), false).unwrap(); }
        let primary = d.join(PRIMARY);
        let outside = d.join("outside.json");
        fs::write(&outside, b"not ours").unwrap();
        for n in 1..=3 {
            fs::remove_file(&primary).unwrap();
            match n {
                1 => File::create(&primary).unwrap().set_len(LIMIT + 1).unwrap(),
                2 => std::os::unix::fs::symlink(&outside, &primary).unwrap(),
                _ => fs::create_dir(&primary).unwrap(),
            }
            assert_eq!(Career::load(d).unwrap_err().kind(), ErrorKind::InvalidData);
            assert!(w.save(&Career::new(9), false).is_err());
            assert_eq!(w.recover().unwrap().seed, 1);
            assert_eq!(Career::load(d).unwrap().seed, 1);
            assert!(d.join(format!("unreadable-{n}.json")).symlink_metadata().is_ok());
        }
        assert_eq!(d.join("unreadable-1.json").metadata().unwrap().len(), LIMIT + 1);
        assert_eq!(fs::read(outside).unwrap(), b"not ours");
    });
}
