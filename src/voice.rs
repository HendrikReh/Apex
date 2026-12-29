//! What the ship's computer says, and when it holds its tongue. The words are in tools/make_voice.py, `sound.rs` plays them.

use bevy::{platform::collections::HashMap, prelude::*};

use crate::{flight::Berth, warn::Warning};

/// The urgent ones come first, the worst at the top.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Line {
    HullFailing,
    ShieldDown,
    TooFast,
    LancesHot,
    Hunter,
    Raiders,
    Raider,
    Patrol,
    Aboard,
    LancesReady,
    ShieldBack,
    FuelLow,
    Clear,
    Clean,
    Price,
    Launch,
    Lane,
    Pilot,
    Berthed,
    Charge,
    Arrive,
    Wreck,
    Full,
    Contact,
    /// For the log, which is still to come.
    Find,
    /// Somebody picked this voice in the settings.
    Hello,
}

/// Every line in the order above, the name of its recording, and how many seconds pass before it may come again.
pub const LINES: [(Line, &str, f32); 26] = [
    (Line::HullFailing, "hull_failing", 45.0),
    (Line::ShieldDown, "shield_down", 15.0),
    (Line::TooFast, "too_fast", 12.0),
    (Line::LancesHot, "lances_hot", 20.0),
    (Line::Hunter, "hunter", 20.0),
    (Line::Raiders, "raiders", 20.0),
    (Line::Raider, "raider", 20.0),
    (Line::Patrol, "patrol", 10.0),
    (Line::Aboard, "aboard", 10.0),
    (Line::LancesReady, "lances_ready", 20.0),
    (Line::ShieldBack, "shield_back", 30.0),
    (Line::FuelLow, "fuel_low", 120.0),
    (Line::Clear, "clear", 30.0),
    (Line::Clean, "clean", 10.0),
    (Line::Price, "price", 300.0),
    (Line::Launch, "launch", 5.0),
    (Line::Lane, "lane", 60.0),
    (Line::Pilot, "pilot", 15.0),
    (Line::Berthed, "berthed", 5.0),
    (Line::Charge, "charge", 10.0),
    (Line::Arrive, "arrive", 5.0),
    (Line::Wreck, "wreck", 5.0),
    (Line::Full, "full", 60.0),
    (Line::Contact, "contact", 20.0),
    (Line::Find, "find", 10.0),
    (Line::Hello, "hello", 0.0),
];

impl Line {
    pub fn file(self) -> &'static str {
        LINES[self as usize].1
    }
    fn rest(self) -> f32 {
        LINES[self as usize].2
    }
    /// Cuts off small talk.
    fn urgent(self) -> bool {
        self <= Self::Aboard
    }
    /// How long it is worth waiting for a gap. Some things are over soon.
    fn patience(self) -> f32 {
        match self {
            Self::TooFast | Self::LancesHot => 2.0,
            Self::FuelLow => 15.0,
            _ => 6.0,
        }
    }
    /// Once this has happened, there is no point in saying the other one.
    fn outdates(self, other: Self) -> bool {
        use Line::*;
        matches!(
            (self, other),
            (LancesReady, LancesHot) | (LancesHot, LancesReady) | (ShieldBack, ShieldDown) | (ShieldDown, ShieldBack) | (Raiders | Raider | Hunter, Clear) | (Berthed, TooFast | Lane | Pilot | Full) | (Launch, Berthed) | (Arrive, Charge) | (Clean, Aboard)
        )
    }
}

/// Decides which line comes next.
#[derive(Resource, Default)]
pub struct Computer {
    clock: f32,
    /// Lines and how long they have been waiting, the oldest first.
    waiting: Vec<(Line, f32)>,
    now: Option<Line>,
    /// When each line was last begun.
    said: HashMap<Line, f32>,
}

impl Computer {
    /// Something happened that has a line.
    pub fn ask(&mut self, line: Line) {
        self.waiting.retain(|(w, _)| *w != line && !line.outdates(*w));
        if self.now != Some(line) && self.said.get(&line).is_none_or(|t| self.clock - t >= line.rest()) {
            self.waiting.push((line, 0.0));
        }
    }

    /// The line to begin now, even if that means to stop in the middle of another one. `busy` while one can still be heard.
    pub fn next(&mut self, dt: f32, busy: bool) -> Option<Line> {
        self.clock += dt;
        self.waiting.iter_mut().for_each(|w| w.1 += dt);
        self.waiting.retain(|(line, waited)| *waited < line.patience());
        if !busy {
            self.now = None;
        }
        let first = self.waiting.iter().enumerate().min_by_key(|(i, (line, _))| if line.urgent() { (0, *line as usize) } else { (1, *i) })?.0;
        let line = self.waiting[first].0;
        // Small talk gives way. Nothing gives way to small talk.
        if self.now.is_some_and(|now| now.urgent() || !(line.urgent() || line.outdates(now))) {
            return None;
        }
        self.waiting.remove(first);
        self.now = Some(line);
        self.said.insert(line, self.clock);
        Some(line)
    }

    /// Nobody is flying any more.
    pub fn hush(&mut self) {
        *self = Self::default();
    }
}

/// Foes this close make a fight.
const FIGHT: f32 = 2200.0;
/// The fight is over when none has been this close for a few seconds.
const GONE: f32 = 4500.0;
const BREATH: f32 = 3.0;

/// Notices when a state begins or ends. Single events, like a jump, ask for their line themselves.
#[derive(Default)]
pub struct Watch {
    before: Vec<Line>,
    /// The shield was down and is not full yet.
    bare: bool,
    fight: bool,
    peace: f32,
}

impl Watch {
    /// `lane` is what the display says about the approach, `foe` how far away the nearest one is.
    pub fn look(&mut self, warnings: &[Warning], lane: Berth, foe: Option<f32>, dt: f32) -> Vec<Line> {
        let mut now: Vec<_> = warnings
            .iter()
            .filter_map(|w| match w {
                Warning::HullFailing => Some(Line::HullFailing),
                Warning::ShieldDown => Some(Line::ShieldDown),
                Warning::Hot(_) => Some(Line::LancesHot),
                Warning::LowFuel => Some(Line::FuelLow),
                Warning::ShieldCharging => None,
            })
            .collect();
        // Whoever dodges shots in front of a station has not come to berth.
        now.extend(match if self.fight { Berth::Away } else { lane } {
            Berth::TooFast => Some(Line::TooFast),
            Berth::Lane => Some(Line::Lane),
            _ => None,
        });
        let mut say: Vec<_> = now.iter().filter(|l| !self.before.contains(l)).copied().collect();
        if self.before.contains(&Line::LancesHot) && !now.contains(&Line::LancesHot) {
            say.push(Line::LancesReady);
        }
        self.bare |= now.contains(&Line::ShieldDown);
        if self.bare && !warnings.iter().any(|w| matches!(w, Warning::ShieldDown | Warning::ShieldCharging)) {
            // Under fire the shield is neither down nor charging, but it is not back either.
            self.bare = false;
            say.push(Line::ShieldBack);
        }
        self.before = now;

        self.fight |= foe.is_some_and(|d| d < FIGHT);
        self.peace = if foe.is_some_and(|d| d < GONE) { 0.0 } else { self.peace + dt };
        if self.fight && self.peace > BREATH {
            self.fight = false;
            say.push(Line::Clear);
        }
        say
    }

    /// Running away is no victory.
    pub fn flee(&mut self) {
        self.fight = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_in_order() {
        for (i, (line, name, rest)) in LINES.iter().enumerate() {
            assert_eq!(*line as usize, i, "{name}");
            assert!(*rest >= 0.0 && line.file() == *name);
        }
    }

    #[test]
    fn small_talk_gives_way_and_never_the_other_way_round() {
        let mut c = Computer::default();
        c.ask(Line::Launch);
        assert_eq!(c.next(0.1, false), Some(Line::Launch));
        // More small talk waits its turn.
        c.ask(Line::Charge);
        assert_eq!(c.next(0.1, true), None);
        c.ask(Line::Raider);
        assert_eq!(c.next(0.1, true), Some(Line::Raider));
        // Something urgent is heard to the end, even if worse is waiting.
        c.ask(Line::HullFailing);
        assert_eq!(c.next(0.1, true), None);
        assert_eq!(c.next(0.1, false), Some(Line::HullFailing));
        assert_eq!(c.next(0.1, true), None);
        assert_eq!(c.next(0.1, false), Some(Line::Charge));
    }

    #[test]
    fn the_worst_goes_first_and_the_rest_in_turn() {
        let mut c = Computer::default();
        for line in [Line::Arrive, Line::Wreck, Line::LancesHot, Line::ShieldDown] {
            c.ask(line);
        }
        let said: Vec<_> = (0..4).filter_map(|_| c.next(0.1, false)).collect();
        assert_eq!(said, [Line::ShieldDown, Line::LancesHot, Line::Arrive, Line::Wreck]);
    }

    #[test]
    fn nothing_is_said_again_and_again() {
        let mut c = Computer::default();
        let mut times = 0;
        // Lances that jam every five seconds for a minute.
        for tick in 0..600 {
            if tick % 50 == 0 {
                c.ask(Line::LancesHot);
            }
            times += (c.next(0.1, false) == Some(Line::LancesHot)) as u32;
        }
        assert_eq!(times, 3);
    }

    #[test]
    fn old_news_is_no_news() {
        let mut c = Computer::default();
        c.ask(Line::Raiders);
        assert_eq!(c.next(0.1, false), Some(Line::Raiders));
        // Locked and free again while the computer was talking.
        c.ask(Line::LancesHot);
        c.ask(Line::LancesReady);
        assert_eq!(c.next(0.1, false), Some(Line::LancesReady));
        // Nobody wants to hear this half a minute later.
        c.ask(Line::Wreck);
        assert_eq!(c.next(30.0, true), None);
        assert_eq!(c.next(0.1, false), None);
        // Whoever leaves at once does not hear the welcome to the end.
        c.ask(Line::Berthed);
        assert_eq!(c.next(0.1, false), Some(Line::Berthed));
        c.ask(Line::Launch);
        assert_eq!(c.next(0.1, true), Some(Line::Launch));
    }

    #[test]
    fn states_are_announced_when_they_change() {
        let mut w = Watch::default();
        let mut look = |now: &[Warning], lane: Berth| w.look(now, lane, None, 0.1);
        assert_eq!(look(&[], Berth::Away), []);
        assert_eq!(look(&[Warning::Hot(3.0)], Berth::Away), [Line::LancesHot]);
        assert_eq!(look(&[Warning::Hot(2.0)], Berth::Away), []);
        assert_eq!(look(&[Warning::LowFuel], Berth::Away), [Line::FuelLow, Line::LancesReady]);
        assert_eq!(look(&[Warning::LowFuel], Berth::Lane), [Line::Lane]);
        assert_eq!(look(&[Warning::LowFuel, Warning::HullFailing], Berth::TooFast), [Line::HullFailing, Line::TooFast]);
    }

    #[test]
    fn only_a_shield_that_was_down_comes_back() {
        let mut w = Watch::default();
        let mut look = |now: &[Warning]| w.look(now, Berth::Away, None, 0.1);
        // Scratched and mended.
        assert_eq!(look(&[Warning::ShieldCharging]), []);
        assert_eq!(look(&[]), []);
        assert_eq!(look(&[Warning::ShieldDown]), [Line::ShieldDown]);
        assert_eq!(look(&[Warning::ShieldCharging]), []);
        assert_eq!(look(&[]), [Line::ShieldBack]);
        assert_eq!(look(&[]), []);
    }

    #[test]
    fn a_fight_ends_once_and_running_away_does_not_count() {
        let mut w = Watch::default();
        let mut run = |foe: Option<f32>, seconds: f32| (0..(seconds * 10.0) as u32).flat_map(|_| w.look(&[], Berth::Away, foe, 0.1)).collect::<Vec<_>>();
        // Somebody far off is no fight.
        assert_eq!(run(Some(4000.0), 5.0), []);
        assert_eq!(run(None, 5.0), []);
        assert_eq!(run(Some(900.0), 5.0), []);
        // They turn round for another pass.
        assert_eq!(run(Some(3500.0), 10.0), []);
        assert_eq!(run(None, 2.0), []);
        assert_eq!(run(None, 5.0), [Line::Clear]);
        assert_eq!(run(None, 60.0), []);
        assert_eq!(run(Some(900.0), 1.0), []);
        assert_eq!(w.look(&[], Berth::TooFast, Some(900.0), 0.1), []);
        w.flee();
        assert_eq!(w.look(&[], Berth::Lane, None, 10.0), [Line::Lane]);
    }
}
