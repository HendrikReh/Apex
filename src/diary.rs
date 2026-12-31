//! What happened in the last minutes, for a bug report. It stays in memory until the player copies it.

use std::{collections::VecDeque, io::ErrorKind};

use bevy::prelude::*;

use crate::{dev::Run, pad::Pad, picture::Picture, play::{Life, Screen, clock::Clock}, ui::Front};

const EVENTS: usize = 24;
/// About a quarter of a minute.
const FRAMES: usize = 1024;
/// From here on the flight clock drops the whole gap, see `play::clock`.
const STALL: f32 = 250.0;

/// What can fail on disk or on the way to the clipboard.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Task { Save, Retire, Open, List, Change, Duplicate, Settings, Copy }

/// Only fixed kinds and numbers. As no text gets in, no name, path or file can get out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    At(Screen, usize),
    Controller(bool),
    Picture(UVec2),
    /// How many in a row, and the longest in milliseconds.
    Stall(u32, u32),
    Failed(Task, ErrorKind),
}

impl Event {
    /// A row of stalls or sizes is one entry, or it would push out what led to it.
    fn join(self, next: Self) -> Option<Self> {
        match (self, next) {
            (Self::Stall(n, a), Self::Stall(m, b)) => Some(Self::Stall(n.saturating_add(m), a.max(b))),
            (Self::Picture(_), Self::Picture(_)) => Some(next),
            _ => (self == next).then_some(next),
        }
    }

    fn words(self) -> String {
        match self {
            Self::At(screen, system) => match place(screen) {
                None => "start screen".into(),
                Some(at) => format!("{at}, system {system}"),
            },
            Self::Controller(here) => if here { "controller connected" } else { "controller gone" }.into(),
            Self::Picture(d) => format!("picture {} × {}", d.x, d.y),
            Self::Stall(1, ms) => format!("a stall of {ms} ms"),
            Self::Stall(n, ms) => format!("{n} stalls, the longest {ms} ms"),
            Self::Failed(task, why) => {
                let what = match task {
                    Task::Save => "save", Task::Retire => "retire", Task::Open => "open a pilot", Task::List => "list the pilots",
                    Task::Change => "change a pilot", Task::Duplicate => "copy a pilot", Task::Settings => "keep the settings", Task::Copy => "copy the report",
                };
                format!("could not {what}: {why}")
            }
        }
    }
}

pub fn place(screen: Screen) -> Option<&'static str> {
    match screen { Screen::Title => None, Screen::Flight => Some("in flight"), Screen::Docked => Some("at the station"), Screen::Over => Some("career over") }
}

#[derive(Resource, Default)]
pub struct Diary {
    events: VecDeque<(f32, Event)>,
    frames: VecDeque<f32>,
    skipped: u64,
}

impl Diary {
    pub fn note(&mut self, now: f32, event: Event) {
        if let Some((at, last)) = self.events.back_mut() && let Some(joined) = last.join(event) {
            (*at, *last) = (now, joined);
            return;
        }
        if self.events.len() == EVENTS { self.events.pop_front(); }
        self.events.push_back((now, event));
    }

    fn frame(&mut self, now: f32, ms: f32) {
        if self.frames.len() == FRAMES { self.frames.pop_front(); }
        self.frames.push_back(ms);
        if ms > STALL { self.note(now, Event::Stall(1, ms as u32)); }
    }

    /// Lines for the report, the newest event first.
    pub fn lines(&self, now: f32) -> Vec<(&'static str, String)> {
        let mut lines = vec![];
        let mut ms: Vec<f32> = self.frames.iter().copied().collect();
        if !ms.is_empty() {
            ms.sort_by(f32::total_cmp);
            let at = |percent: usize| ms[(ms.len() * percent).div_ceil(100) - 1];
            lines.push(("Last frames", format!("{}, half within {:.1} ms, 95% within {:.1}, 99% within {:.1}, longest {:.1}", ms.len(), at(50), at(95), at(99), at(100))));
        }
        if self.skipped > 0 { lines.push(("Flight steps skipped", self.skipped.to_string())); }
        lines.extend(self.events.iter().rev().map(|(at, e)| ("Before", format!("{:.0} s ago, {}", (now - at).max(0.0), e.words()))));
        lines
    }
}

/// Notices what changed since the last frame.
#[allow(clippy::too_many_arguments)]
pub fn keep(
    mut diary: ResMut<Diary>,
    time: Res<Time<Real>>,
    run: Res<Run>,
    screen: Res<State<Screen>>,
    life: Res<Life>,
    pad: Res<Pad>,
    clock: Res<Clock>,
    picture: Option<Res<Picture>>,
    windows: Query<&Window>,
    mut front: ResMut<Front>,
    mut last: Local<(Option<Event>, bool, UVec2)>,
) {
    let now = time.elapsed_secs();
    // A failure comes before the screen it leads to. Untouched, `front` causes no redraw.
    if !front.troubles.is_empty() {
        for (task, why) in std::mem::take(&mut front.troubles) { diary.note(now, Event::Failed(task, why)); }
    }
    let system = if *screen.get() == Screen::Title { 0 } else { life.0.system };
    let at = Event::At(*screen.get(), system);
    if last.0.replace(at) != Some(at) { diary.note(now, at); }
    if std::mem::replace(&mut last.1, pad.here) != pad.here { diary.note(now, Event::Controller(pad.here)); }
    if let Some(drawn) = picture.map(|p| p.drawn()) && std::mem::replace(&mut last.2, drawn) != drawn { diary.note(now, Event::Picture(drawn)); }
    diary.skipped = clock.discarded;
    // macOS slows down windows nobody is looking at. Those of test runs are never in front.
    if run.folder().is_none() || windows.iter().any(|w| w.focused) { diary.frame(now, time.delta_secs() * 1000.0); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_is_kept() {
        let mut d = Diary::default();
        for n in 0..5000 {
            d.note(n as f32, Event::At(Screen::Flight, n));
            d.frame(n as f32, n as f32 / 100.0);
        }
        assert_eq!((d.events.len(), d.frames.len()), (EVENTS, FRAMES));
        assert!(d.events.capacity() < 4 * EVENTS && d.frames.capacity() < 4 * FRAMES);
        let lines = d.lines(5000.0);
        assert_eq!(lines.len(), 1 + EVENTS);
        assert_eq!(lines[0], ("Last frames", "1024, half within 44.9 ms, 95% within 49.5, 99% within 49.9, longest 50.0".into()));
        assert_eq!(lines[1], ("Before", "1 s ago, in flight, system 4999".into()));
        assert_eq!(lines[EVENTS].1, "24 s ago, in flight, system 4976");
    }

    #[test]
    fn a_row_of_stalls_does_not_push_out_what_led_to_it() {
        let mut d = Diary::default();
        d.note(1.0, Event::Failed(Task::Save, ErrorKind::StorageFull));
        for n in 0..100 { d.frame(2.0, 300.0 + n as f32); }
        for n in 1..=100 { d.note(3.0, Event::Picture(UVec2::splat(n))); }
        d.skipped = 7;
        let words: Vec<_> = d.lines(5.0).into_iter().skip(1).map(|(k, v)| format!("{k}: {v}")).collect();
        assert_eq!(words, ["Flight steps skipped: 7", "Before: 2 s ago, picture 100 × 100", "Before: 3 s ago, 100 stalls, the longest 399 ms", "Before: 4 s ago, could not save: no storage space"]);
    }

    #[test]
    fn an_empty_diary_says_nothing() {
        assert!(Diary::default().lines(9.0).is_empty());
    }
}
