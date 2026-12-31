//! Synchronous checkpoints. A writer owns the pilot lock until play ends.

use super::{Career, disk::{self, LIMIT, invalid}};
use std::{fs::{self, File}, io::{self, ErrorKind, Write}, path::{Path, PathBuf}, time::{Duration, Instant}};

const PRIMARY: &str = "career.json";
pub const ARCHIVE: &str = "career.last.json";
pub const BEFORE: &str = "before-migration.json";
const GROUP: Duration = Duration::from_secs(30);

pub fn directory(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    if !path.symlink_metadata()?.is_dir() { return Err(invalid("expected a directory")); }
    Ok(())
}

pub fn lock(dir: &Path) -> io::Result<File> {
    directory(dir)?;
    let path = dir.join(".writer");
    if let Ok(meta) = path.symlink_metadata() && !meta.is_file() { return Err(invalid("invalid lock")); }
    let file = File::options().create(true).truncate(false).read(true).write(true).open(path)?;
    file.try_lock()?;
    Ok(file)
}

pub fn sync(dir: &Path) -> io::Result<()> {
    File::open(dir)?.sync_all()
}

/// A scratch file is never a checkpoint. Only a locked writer may clear a stale one.
pub fn replace(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let path = dir.join(name);
    let part = dir.join(format!("{name}.part"));
    if let Ok(meta) = part.symlink_metadata() {
        if !meta.is_file() { return Err(invalid("invalid temporary file")); }
        fs::remove_file(&part)?;
    }
    let mut f = File::create_new(&part)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    fs::rename(part, path)?;
    sync(dir)
}

fn history(dir: &Path) -> io::Result<Vec<u64>> {
    let mut ids = Vec::new();
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name();
        if let Some(raw) = name.to_str().and_then(|n| n.strip_prefix("previous-")).and_then(|n| n.strip_suffix(".json"))
            && let Ok(n) = raw.parse::<u64>() && raw == n.to_string()
        {
            ids.push(n);
        }
    }
    ids.sort_unstable_by(|a, b| b.cmp(a));
    Ok(ids)
}

/// Keep what cannot be read. A rename also works for a file that is too large, a link or a folder.
fn set_aside(dir: &Path) -> io::Result<()> {
    let mut id = 1u64;
    while dir.join(format!("unreadable-{id}.json")).symlink_metadata().is_ok() { id += 1; }
    fs::rename(dir.join(PRIMARY), dir.join(format!("unreadable-{id}.json")))?;
    sync(dir)
}

fn snapshot(dir: &Path, n: u64) -> PathBuf {
    dir.join(format!("previous-{n}.json"))
}

pub fn previous(dir: &Path) -> io::Result<Career> {
    for n in history(dir)? {
        if let Ok(career) = disk::read(&snapshot(dir, n), LIMIT).and_then(|b| disk::decode(&b)) {
            return Ok(career);
        }
    }
    disk::decode(&disk::read(&dir.join(BEFORE), LIMIT)?)
}

pub struct Writer {
    pub dir: PathBuf,
    _lock: File,
    last_trade: Option<Instant>,
}

impl Writer {
    pub fn open(dir: &Path) -> io::Result<Self> {
        let guard = lock(dir)?;
        if dir.join(ARCHIVE).try_exists()? { return Err(io::Error::new(ErrorKind::PermissionDenied, "retired career")); }
        Ok(Self { dir: dir.into(), _lock: guard, last_trade: None })
    }

    pub fn save(&mut self, career: &Career, trade: bool) -> io::Result<()> {
        self.write(career, trade, false)
    }

    fn write(&mut self, career: &Career, trade: bool, recovering: bool) -> io::Result<()> {
        let dir = &self.dir;
        if dir.join(ARCHIVE).try_exists()? { return Err(invalid("retired career")); }
        let bytes = disk::encode(career)?;
        let mut ids = history(dir)?;
        let grouped = trade && self.last_trade.is_some_and(|t| t.elapsed() < GROUP);
        match disk::read(&dir.join(PRIMARY), LIMIT).and_then(|old| disk::decode(&old).map(|_| old)) {
            Ok(old) => {
                if disk::version(&old)? < super::SAVE_VERSION as u64 && !dir.join(BEFORE).try_exists()? {
                    replace(dir, BEFORE, &old)?;
                }
                if old != bytes && !grouped {
                    let next = ids.first().copied().unwrap_or(0).checked_add(1).ok_or_else(|| invalid("backup index"))?;
                    for &id in ids.iter().skip(2) {
                        if !snapshot(dir, id).symlink_metadata()?.is_file() { return Err(invalid("invalid backup")); }
                    }
                    if !ids.first().is_some_and(|&n| disk::read(&snapshot(dir,n), LIMIT).is_ok_and(|b| b == old)) {
                        replace(dir, &format!("previous-{next}.json"), &old)?;
                        ids.insert(0, next);
                    }
                }
            }
            Err(e) if recovering && e.kind() == ErrorKind::InvalidData => set_aside(dir)?,
            Err(e) if e.kind() == ErrorKind::NotFound && (recovering || ids.is_empty()) => {}
            Err(e) => return Err(e),
        }
        replace(dir, PRIMARY, &bytes)?;
        for &id in ids.iter().skip(3) { fs::remove_file(snapshot(dir, id))?; }
        if ids.len() > 3 { sync(dir)?; }
        self.last_trade = trade.then(Instant::now);
        Ok(())
    }

    pub fn recover(&mut self) -> io::Result<Career> {
        let restored = previous(&self.dir)?;
        self.write(&restored, false, true)?;
        Ok(restored)
    }

    pub fn retire(&self) -> io::Result<()> {
        Career::load(&self.dir)?;
        if self.dir.join(ARCHIVE).try_exists()? { return Err(invalid("archive already exists")); }
        fs::rename(self.dir.join(PRIMARY), self.dir.join(ARCHIVE))?;
        sync(&self.dir)
    }
}

#[cfg(test)]
mod compatibility;
