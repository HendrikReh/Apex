//! Pilot selection and the boundary between a live session and the archive.

use super::*;
use crate::{career::store::Writer, profiles::{self, Catalog, Entry, Profile, Status}};
use std::{io, path::Path};

#[derive(Default)]
pub(super) struct Pilots {
    book: Catalog,
    index: usize,
    name: String,
    pub message: Option<&'static str>,
    pub training: bool,
    pub level: Level,
    pub active: Option<Profile>,
    pub writer: Option<Writer>,
}

pub(super) fn startup(mut front: ResMut<Front>, run: Res<Run>, settings: Res<Settings>) {
    front.pilots.level = settings.level;
    front.refresh(&run);
}

impl Front {
    pub(super) fn refresh(&mut self, run: &Run) {
        let Some(root) = run.folder() else { return };
        let p = &mut self.pilots;
        match profiles::catalog(root, p.level) {
            Ok(book) => {
                let previous = p.selected().map(|e| e.profile.id);
                p.index = book.entries.iter().position(|e| Some(e.profile.id) == previous).unwrap_or_default();
                p.message = book.notice.or_else(|| book.entries.iter().any(|e| matches!(e.status, Status::Damaged | Status::Newer))
                    .then_some("A pilot needs attention. See Careers."));
                self.has_save = book.first().is_some();
                p.book = book;
            }
            Err(e) => {
                warn!("career list unavailable: {e}");
                self.troubles.push((Task::List, e.kind()));
                p.message = Some("Could not read the pilot list. Open Careers to retry.");
            }
        }
    }

    pub(super) fn manage(&mut self, run: &Run, action: Do) {
        let p = &mut self.pilots;
        let Some(e) = p.selected() else { return };
        let id = e.profile.id;
        let active = e.status == Status::Active;
        let backup = e.backup;
        let Some(root) = run.folder() else { return };
        let result = match action {
            Do::Browse(next) => {
                let count = p.book.entries.len();
                p.index = (p.index + if next { 1 } else { count - 1 }) % count;
                p.message = p.book.notice;
                return;
            }
            Do::Open(sheet @ (Sheet::Rename | Sheet::Delete)) if active => {
                p.name = e.profile.name.clone();
                p.message = None;
                self.sheet = sheet;
                return;
            }
            Do::Open(Sheet::Recover) if backup => {
                p.message = None;
                self.sheet = Sheet::Recover;
                return;
            }
            Do::Rename if active => profiles::rename(root, id, &p.name),
            Do::Delete if active => profiles::delete(root, id),
            Do::Recover if backup => profiles::recover(root, id),
            _ => return,
        };
        if let Err(e) = result {
            warn!("could not change pilot: {e}");
            self.troubles.push((Task::Change, e.kind()));
            p.message = Some("Could not change this pilot. Check the name, disk and other open games.");
        } else {
            self.sheet = Sheet::Careers;
            self.refresh(run);
        }
    }

    pub fn preview_station(&mut self, training: bool) {
        self.pilots.training = training;
        if !training { self.pilots.active = profiles::sample(false).entries.into_iter().next().map(|e| e.profile); }
        self.stamp += 1;
    }

    /// Developer views always use invented pilots, even on a machine with saved careers.
    pub fn preview_pilot(&mut self, sheet: Sheet, retired: bool) {
        self.pilots.book = profiles::sample(retired);
        self.pilots.name = self.pilots.book.entries[0].profile.name.clone();
        self.has_save = !retired;
        self.sheet = sheet;
        self.stamp += 1;
    }
}

impl Pilots {
    fn selected(&self) -> Option<&Entry> {
        self.book.entries.get(self.index)
    }

    pub(super) fn returning(&self) -> bool {
        !self.book.entries.is_empty() || self.book.notice.is_some()
    }

    pub(super) fn resume(&mut self, root: &Path, sheet: Sheet) -> io::Result<Career> {
        // After a loss the same session still owns the lock.
        if let Some(writer) = &self.writer { return Career::load(&writer.dir); }
        let id = if sheet == Sheet::Careers {
            self.selected().filter(|e| e.status == Status::Active).map(|e| e.profile.id)
        } else { self.book.first() };
        let (writer, profile, career) = profiles::resume(root, id.ok_or(io::ErrorKind::NotFound)?)?;
        self.writer = Some(writer);
        self.active = Some(profile);
        self.message = None;
        Ok(career)
    }

    pub(super) fn checkpoint(&mut self, root: &Path, career: &Career, pending: Pending, trade: bool) -> io::Result<()> {
        if pending == Pending::Retire {
            self.writer.as_ref().ok_or(io::ErrorKind::NotFound)?.retire()?;
            self.writer = None;
        } else if let Some(writer) = &mut self.writer {
            writer.save(career, trade)?;
        } else {
            let name = format!("Pilot {}", self.book.entries.len() + 1);
            let (writer, profile) = profiles::create(root, &name, self.level, career)?;
            self.writer = Some(writer);
            self.active = Some(profile);
        }
        Ok(())
    }

    pub(super) fn change(&mut self, run: &Run, settings: &mut Settings, change: Set) -> io::Result<()> {
        if let Set::Level(level) = change {
            if self.training {
                settings.apply(change);
                return Ok(());
            }
            if let (Some(writer), Some(p)) = (&self.writer, &mut self.active) {
                profiles::difficulty(writer, p, level)?;
            }
            self.level = level;
        }
        settings.apply(change);
        if let Some(root) = run.folder() {
            Settings { level: self.level, ..settings.clone() }.save(root)?;
        }
        Ok(())
    }
}

pub(super) fn type_name(mut keys: MessageReader<bevy::input::keyboard::KeyboardInput>, mut front: ResMut<Front>) {
    for key in keys.read() {
        if front.sheet != Sheet::Rename || !key.state.is_pressed() { continue; }
        let name = &mut front.pilots.name;
        if key.key_code == KeyCode::Backspace {
            name.pop();
        } else if let Some(s) = &key.text {
            name.extend(s.chars().filter(|c| !c.is_control()).take(24usize.saturating_sub(name.chars().count())));
        } else { continue; }
        front.stamp += 1;
    }
}

pub(super) fn dialog_for(p: &mut ChildSpawnerCommands, front: &Front) {
    let pilots = &front.pilots;
    dialog(p, 660.0, |p| {
        if let Some(message) = pilots.message { p.spawn(text(message, body(16.0), AMBER)); }
        let Some(e) = pilots.selected() else {
            p.spawn(text("No pilots yet", head(38.0), PAPER));
            plain(p, "Back", Do::Close);
            return;
        };
        let profile = &e.profile;
        match front.sheet {
            Sheet::Careers => {
                let count = pilots.book.entries.len();
                p.spawn(row(12.0)).with_children(|p| {
                    if count > 1 { plain(p, "Previous", Do::Browse(false)); }
                    p.spawn(text(format!("Pilot {} of {count}", pilots.index + 1), bold(17.0), MUTED));
                    if count > 1 { plain(p, "Next", Do::Browse(true)); }
                });
                p.spawn(text(&profile.name, head(34.0), PAPER));
                let status = match e.status {
                    Status::Active => "At the station",
                    Status::Retired => "Retired · read only",
                    Status::Damaged => if e.backup { "Unreadable checkpoint" } else { "Unreadable · no usable backup" },
                    Status::Newer => "Needs a newer Apex",
                };
                p.spawn(text(format!("{status}   ·   {}   ·   {:016x}", profile.level.name(), profile.id), body(16.0), TEAL));
                p.spawn(col(7.0)).with_children(|p| {
                    for line in &e.stats { p.spawn(text(line, body(17.0), PAPER)); }
                });
                p.spawn(row(8.0)).with_children(|p| {
                    if e.status == Status::Active {
                        strong(p, "Continue", Do::Continue);
                        plain(p, "Rename", Do::Open(Sheet::Rename));
                        plain(p, "Delete", Do::Open(Sheet::Delete));
                    }
                    if e.backup { plain(p, "Recover", Do::Open(Sheet::Recover)); }
                    plain(p, "Back", Do::Close);
                });
            }
            sheet => {
                let (title, line, label, action) = match sheet {
                    Sheet::Rename => ("Rename pilot", "Type a name with the keyboard. Backspace erases a letter.", "Save name", Do::Rename),
                    Sheet::Delete => ("Delete pilot?", "This removes the career and all its backups. It cannot be undone.", "Delete pilot", Do::Delete),
                    _ => ("Recover pilot?", "Restore the latest readable backup. The current file will be kept.", "Recover", Do::Recover),
                };
                p.spawn(text(title, head(38.0), PAPER));
                p.spawn(text(line, body(17.0), PAPER));
                let name = if sheet == Sheet::Rename { format!("{}_", pilots.name) } else { format!("{}   ·   {:016x}", profile.name, profile.id) };
                p.spawn(text(name, bold(20.0), TEAL));
                p.spawn(row(10.0)).with_children(|p| {
                    strong(p, "Cancel", Do::Close);
                    if sheet != Sheet::Rename || !pilots.name.trim().is_empty() { plain(p, label, action); }
                });
            }
        }
    });
}
