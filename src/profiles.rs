//! Pilot directories are authoritative. Only numeric identifiers ever become paths.

use crate::{career::{Career, disk::{self, LIMIT, invalid}, store::{self, ARCHIVE, BEFORE, Writer}}, settings::Level};
use serde::{Deserialize, Serialize};
use std::{fs, io::{self, ErrorKind}, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CareerId(u64);

impl std::fmt::LowerHex for CareerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { std::fmt::LowerHex::fmt(&self.0, f) }
}

impl std::fmt::Display for CareerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { std::fmt::Display::fmt(&self.0, f) }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Profile {
    pub id: CareerId,
    pub name: String,
    pub level: Level,
    last: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status { Active, Retired, Damaged, Newer }

pub struct Entry {
    pub profile: Profile,
    pub status: Status,
    pub stats: Vec<String>,
    pub backup: bool,
}

#[derive(Default)]
pub struct Catalog {
    pub entries: Vec<Entry>,
    pub notice: Option<&'static str>,
}

impl Catalog {
    pub fn first(&self) -> Option<CareerId> {
        self.entries.iter().find(|e| e.status == Status::Active).map(|e| e.profile.id)
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_micros() as u64
}

fn slot(root: &Path, id: CareerId) -> PathBuf {
    root.join("careers").join(format!("{id:016x}"))
}

fn check_name(name: &str) -> io::Result<&str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 24 || name.chars().any(char::is_control) { return Err(invalid("invalid pilot name")); }
    Ok(name)
}

fn meta(dir: &Path, id: CareerId) -> io::Result<Profile> {
    let mut p: Profile = serde_json::from_slice(&disk::read(&dir.join("metadata.json"), 4096)?).map_err(|_| invalid("invalid metadata"))?;
    if p.id != id { return Err(invalid("wrong pilot")); }
    p.name = check_name(&p.name)?.to_owned();
    Ok(p)
}

fn save_meta(dir: &Path, p: &Profile) -> io::Result<()> {
    store::replace(dir, "metadata.json", &serde_json::to_vec_pretty(p)?)
}

fn existing(root: &Path, id: CareerId) -> io::Result<PathBuf> {
    let dir = slot(root, id);
    if !root.join("careers").symlink_metadata()?.is_dir() || !dir.symlink_metadata()?.is_dir() {
        return Err(invalid("invalid pilot directory"));
    }
    Ok(dir)
}

/// Publish the whole directory at once. A crash while preparing it cannot expose half a pilot.
fn publish(root: &Path, profile: &Profile, c: &Career, original: Option<&[u8]>, retired: bool) -> io::Result<Writer> {
    let parent = root.join("careers");
    let dir = slot(root, profile.id);
    let stage = parent.join(format!(".new-{}-{}", profile.id, now()));
    fs::create_dir(&stage)?;
    let mut writer = Writer::open(&stage)?;
    if let Some(raw) = original { store::replace(&stage, BEFORE, raw)?; }
    save_meta(&stage, profile)?;
    writer.save(c, false)?;
    if retired { writer.retire()?; }
    fs::rename(&stage, &dir)?;
    store::sync(&parent)?;
    writer.dir = dir;
    Ok(writer)
}

fn import(root: &Path, id: CareerId, level: Level, retired: bool) -> io::Result<()> {
    let dir = slot(root, id);
    let mark = format!(".imported-{id}");
    if root.join(&mark).try_exists()? { return Ok(()); }
    if !dir.try_exists()? {
        let path = root.join(if retired { ARCHIVE } else { "career.json" });
        let bytes = match disk::read(&path, LIMIT) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        let career = disk::decode(&bytes)?;
        let name = if retired { "Earlier retirement" } else { "Original pilot" };
        let p = Profile { id, name: name.into(), level, last: 0 };
        publish(root, &p, &career, Some(&bytes), retired)?;
    }
    store::replace(root, &mark, b"imported\n")
}

fn summary(c: &Career) -> Vec<String> {
    let r = &c.record;
    vec![
        format!("{}   ·   Credits {}   ·   Day {:.0}", c.rank(), c.credits, c.day.floor() + 1.0),
        format!("Jumps {}   ·   Berths {}   ·   Systems visited {}", r.jumps, r.berths, r.visited.len()),
        format!("Crates sold {}   ·   Profit {}   ·   Raiders downed {}", r.crates_sold, r.profit, r.raiders),
        format!("Jobs done {}   ·   Earned {}   ·   Haulers guarded {}", r.jobs, r.earned, r.guarded),
        format!("Haulers robbed {}   ·   People freed {}", r.robbed, r.freed),
    ]
}

fn inspect(dir: &Path, id: CareerId) -> Entry {
    let profile = meta(dir, id);
    let retired = dir.join(ARCHIVE).try_exists().unwrap_or(true);
    let data = if retired { disk::read(&dir.join(ARCHIVE), LIMIT).and_then(|b| disk::decode(&b)) } else { Career::load(dir) };
    let status = match &data {
        Err(e) if e.kind() == ErrorKind::Unsupported => Status::Newer,
        Ok(_) if retired => Status::Retired,
        Ok(_) if profile.is_ok() => Status::Active,
        _ => Status::Damaged,
    };
    let backup = !retired && profile.is_ok() && status != Status::Newer && store::previous(dir).is_ok();
    let profile = profile.unwrap_or(Profile { id, name: "Unreadable pilot".into(), level: Level::Normal, last: 0 });
    Entry { profile, status, stats: data.as_ref().map(summary).unwrap_or_default(), backup }
}

pub fn catalog(root: &Path, level: Level) -> io::Result<Catalog> {
    let _guard = store::lock(root)?;
    let parent = root.join("careers");
    store::directory(&parent)?;
    let mut list = Catalog::default();
    for (id, retired) in [(1, false), (2, true)] {
        if let Err(e) = import(root, CareerId(id), level, retired) {
            list.notice = Some(if e.kind() == ErrorKind::Unsupported {
                "An earlier file needs a newer Apex. It is untouched."
            } else {
                "Could not import an earlier file. The original is untouched."
            });
        }
    }
    for item in fs::read_dir(&parent)? {
        let item = item?;
        if !item.file_type()?.is_dir() { continue; }
        let name = item.file_name();
        let Some(name) = name.to_str() else { continue };
        let Ok(id) = u64::from_str_radix(name, 16) else { continue };
        if id == 0 || name != format!("{id:016x}") { continue; }
        list.entries.push(inspect(&item.path(), CareerId(id)));
    }
    list.entries.sort_by_key(|e| std::cmp::Reverse((e.profile.last, e.profile.id)));
    let index = serde_json::to_vec_pretty(&list.entries.iter().map(|e| &e.profile).collect::<Vec<_>>())?;
    if disk::read(&root.join("profiles.json"), LIMIT).ok().as_ref() != Some(&index)
        && store::replace(root, "profiles.json", &index).is_err()
    {
        list.notice.get_or_insert("Could not save the pilot list. Showing the pilots on disk.");
    }
    Ok(list)
}

pub fn create(root: &Path, name: &str, level: Level, c: &Career) -> io::Result<(Writer, Profile)> {
    insert(root, name, level, c, now())
}

pub fn duplicate(root: &Path, profile: &Profile, c: &Career) -> io::Result<()> {
    let name = format!("Copy of {}", profile.name.chars().take(16).collect::<String>());
    // A copy has never been played. Continue should still lead to the original.
    insert(root, &name, profile.level, c, 0)?;
    Ok(())
}

fn insert(root: &Path, name: &str, level: Level, c: &Career, last: u64) -> io::Result<(Writer, Profile)> {
    let _guard = store::lock(root)?;
    store::directory(&root.join("careers"))?;
    let mut id = CareerId(now().max(3));
    while slot(root, id).try_exists()? { id.0 += 1; }
    let p = Profile { id, name: check_name(name)?.into(), level, last };
    Ok((publish(root, &p, c, None, false)?, p))
}

pub fn resume(root: &Path, id: CareerId) -> io::Result<(Writer, Profile, Career)> {
    let dir = existing(root, id)?;
    let writer = Writer::open(&dir)?;
    let mut p = meta(&dir, id)?;
    let career = Career::load(&dir)?;
    p.last = now();
    save_meta(&dir, &p)?;
    Ok((writer, p, career))
}

pub fn difficulty(writer: &Writer, p: &mut Profile, level: Level) -> io::Result<()> {
    let mut changed = p.clone();
    changed.level = level;
    save_meta(&writer.dir, &changed)?;
    *p = changed;
    Ok(())
}

pub fn rename(root: &Path, id: CareerId, name: &str) -> io::Result<()> {
    let dir = existing(root, id)?;
    let _guard = Writer::open(&dir)?;
    let mut p = meta(&dir, id)?;
    Career::load(&dir)?;
    p.name = check_name(name)?.into();
    save_meta(&dir, &p)
}

pub fn delete(root: &Path, id: CareerId) -> io::Result<()> {
    let _root = store::lock(root)?;
    let dir = existing(root, id)?;
    let _guard = Writer::open(&dir)?;
    meta(&dir, id)?;
    Career::load(&dir)?;
    let gone = root.join("careers").join(format!(".deleted-{id}"));
    fs::rename(dir, &gone)?;
    store::sync(&root.join("careers"))?;
    fs::remove_dir_all(gone)
}

pub fn recover(root: &Path, id: CareerId) -> io::Result<()> {
    let dir = existing(root, id)?;
    meta(&dir, id)?;
    Writer::open(&dir)?.recover()?;
    Ok(())
}

pub fn sample(retired: bool) -> Catalog {
    let mut c = Career::new(73);
    if retired {
        c.record.profit = 500_000;
        c.record.crates_sold = 8734;
        c.credits += c.record.profit;
        c.record.jumps = 823;
        c.record.berths = 625;
        c.record.visited = (0..91).collect();
        c.day = 842.0;
    }
    let entries = ["Már", "Oriel"].into_iter().enumerate().map(|(i, name)| Entry {
        profile: Profile { id: CareerId(100 + i as u64), name: name.into(), level: Level::Normal, last: 0 },
        status: if retired { Status::Retired } else { Status::Active },
        stats: summary(&c), backup: !retired,
    }).collect();
    Catalog { entries, notice: None }
}

#[cfg(test)]
mod compatibility;
