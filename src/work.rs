//! The job board: what stations will pay for besides cargo. Pure data and rules; `duty.rs` acts them out in flight.

use crate::{
    career::Career,
    galaxy::{BASE_RANGE, Galaxy, Rng, SystemId},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct JobId(pub u64);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Task {
    /// Bounty hunting: one named raider, last seen somewhere.
    Hunt { name: String, system: SystemId },
    /// A hired gun for the Muster: thin out the raiders in a system.
    Clear { system: SystemId, left: u32, of: u32 },
    /// A hired gun for someone who gives no name: sink haulers. Against the law everywhere.
    Sink { system: SystemId, left: u32, of: u32 },
    /// A bodyguard: see haulers safely to another station.
    Escort { to: SystemId, left: u32, of: u32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: JobId,
    pub task: Task,
    /// For the whole job. Escorts are paid by the ship.
    pub pay: i64,
    /// The last day on which anyone still pays for it.
    pub by: f32,
}

/// Nobody hands a fourth job to a pilot with three.
pub const MOST: usize = 3;
/// Days before a board is wiped and written again.
const FRESH: f32 = 3.0;

impl Job {
    pub fn place(&self) -> usize {
        match self.task {
            Task::Hunt { system, .. } | Task::Clear { system, .. } | Task::Sink { system, .. } => system.0,
            Task::Escort { to, .. } => to.0,
        }
    }
    pub fn lawful(&self) -> bool {
        !matches!(self.task, Task::Sink { .. })
    }
    pub fn title(&self) -> String {
        match &self.task {
            Task::Hunt { name, .. } => format!("Bounty: {name}"),
            Task::Clear { .. } => "Hired gun for the Muster".into(),
            Task::Sink { .. } => "Hired gun, no questions".into(),
            Task::Escort { of: 1, .. } => "Bodyguard for a hauler".into(),
            Task::Escort { of, .. } => format!("Escort for {of} haulers"),
        }
    }
    pub fn text(&self, galaxy: &Galaxy) -> String {
        let place = &galaxy.systems[self.place()].name;
        match &self.task {
            Task::Hunt { name, .. } => format!("{name} robs the lanes at {place} and never flies alone."),
            Task::Clear { of, .. } => format!("The Muster is short of ships. Shoot down {of} raiders at {place}."),
            Task::Sink { of: 1, .. } => format!("Someone wants a Drayman at {place} never to arrive. The wardens would disagree."),
            Task::Sink { of, .. } => format!("Someone wants {of} Draymans at {place} never to arrive. The wardens would disagree."),
            Task::Escort { of: 1, .. } => format!("One Drayman, bound for {place}. It leaves when you do and jumps when you jump."),
            Task::Escort { .. } => format!("Bound for {place}. They leave when you do, jump when you jump, and pay for each one that arrives."),
        }
    }
    /// One line for the corner of the screen while flying.
    pub fn status(&self, galaxy: &Galaxy, here: usize) -> String {
        let place = &galaxy.systems[self.place()].name;
        let there = self.place() == here;
        match &self.task {
            Task::Hunt { name, .. } if there => format!("Find {name}"),
            Task::Hunt { name, .. } => format!("{name}, at {place}"),
            Task::Clear { left, .. } if there => format!("Raiders left: {left}"),
            Task::Clear { left, .. } => format!("{left} raiders at {place}"),
            Task::Sink { left, .. } if there => format!("Draymans left: {left}"),
            Task::Sink { left, .. } => format!("{left} Draymans at {place}"),
            Task::Escort { left: 1, .. } if there => "Escort: 1 hauler, to the station".into(),
            Task::Escort { left, .. } if there => format!("Escort: {left} haulers, to the station"),
            Task::Escort { left: 1, .. } => format!("Escort: 1 hauler to {place}"),
            Task::Escort { left, .. } => format!("Escort: {left} haulers to {place}"),
        }
    }
}

/// What hangs on the board today. The same day at the same station always shows the same jobs.
pub fn board(galaxy: &Galaxy, system: usize, day: f32) -> Vec<Job> {
    let here = &galaxy.systems[system];
    let round = (day / FRESH) as u64;
    let mut rng = Rng::new(here.seed.rotate_left(23) ^ round.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let near = galaxy.in_range(system, BASE_RANGE);
    if near.is_empty() {
        return vec![];
    }
    // One or two jumps out, and for the rough work the rougher of two places.
    let place = |rng: &mut Rng, rough: bool| {
        let mut one = || {
            let first = near[rng.below(near.len())];
            let next = galaxy.in_range(first, BASE_RANGE);
            let next: Vec<_> = next.into_iter().filter(|s| *s != system).collect();
            if rng.unit() < 0.4 && !next.is_empty() { next[rng.below(next.len())] } else { first }
        };
        let (a, b) = (one(), one());
        if rough && galaxy.systems[b].order < galaxy.systems[a].order { b } else { a }
    };
    let mut jobs: Vec<Job> = vec![];
    for i in 0..4 + rng.below(3) {
        let roll = rng.unit();
        // Shady work hangs where nobody reads the board twice.
        let shady = (0.75 - here.order).max(0.0) * 0.5;
        let far = |to: usize| galaxy.distance(system, to);
        let (task, pay) = if roll < shady {
            let to = place(&mut rng, false);
            let of = 1 + rng.below(2) as u32;
            (Task::Sink { system: SystemId(to), left: of, of }, of as i64 * 1_150 + (far(to) * 45.0) as i64)
        } else if roll < shady + (1.0 - shady) * 0.40 {
            let to = place(&mut rng, false);
            let of = [1, 2, 2, 3, 4][rng.below(5)];
            let risk = 1.6 - galaxy.systems[to].order;
            (Task::Escort { to: SystemId(to), left: of, of }, (of as f32 * (190.0 + far(to) * 34.0) * risk) as i64)
        } else if roll < shady + (1.0 - shady) * 0.72 {
            let to = place(&mut rng, true);
            (Task::Hunt { name: nickname(&mut rng), system: SystemId(to) }, 650 + (far(to) * 50.0) as i64 + rng.below(60) as i64 * 10)
        } else {
            let to = place(&mut rng, true);
            let of = 2 + rng.below(4) as u32;
            (Task::Clear { system: SystemId(to), left: of, of }, of as i64 * 230 + (far(to) * 40.0) as i64)
        };
        // No two of a kind for the same place.
        let same = |j: &Job| j.place() == match task { Task::Hunt { system, .. } | Task::Clear { system, .. } | Task::Sink { system, .. } => system.0, Task::Escort { to, .. } => to.0 } && std::mem::discriminant(&j.task) == std::mem::discriminant(&task);
        if jobs.iter().any(same) {
            continue;
        }
        let id = JobId(here.seed ^ round << 8 ^ i as u64);
        jobs.push(Job { id, task, pay: pay / 10 * 10, by: (round as f32 + 1.0) * FRESH + 6.0 });
    }
    jobs
}

/// Raiders pick their own names, or are given them by the people they rob.
fn nickname(rng: &mut Rng) -> String {
    const FIRST: [&str; 16] = ["Old", "Quiet", "Tin", "Lucky", "Black", "Sorry", "Red", "Little", "Mother", "Cold", "Blind", "Sweet", "Long", "Crooked", "Uncle", "Pale"];
    const LAST: [&str; 20] = ["Varrow", "Ambry", "Osk", "Fathom", "Marl", "Teasel", "Brack", "Hobb", "Sedge", "Corrie", "Withy", "Garrow", "Pike", "Nessa", "Ruddock", "Skerry", "Tam", "Yarrow", "Dredge", "Finch"];
    format!("{} {}", rng.pick(&FIRST), rng.pick(&LAST))
}

impl Career {
    /// Today's board without what this pilot has already taken from it.
    pub fn offers(&self, galaxy: &Galaxy) -> Vec<Job> {
        board(galaxy, self.system, self.day).into_iter().filter(|j| !self.taken.contains(&j.id)).collect()
    }
    pub fn accept(&mut self, galaxy: &Galaxy, id: JobId) -> Option<&'static str> {
        let Some(job) = self.offers(galaxy).into_iter().find(|j| j.id == id) else { return Some("Somebody else took it.") };
        if self.jobs.len() >= MOST {
            return Some("Three jobs are enough for one ship.");
        }
        let escort = |j: &Job| matches!(j.task, Task::Escort { .. });
        if escort(&job) && self.jobs.iter().any(escort) {
            return Some("One convoy at a time.");
        }
        self.taken.push(id);
        // Boards are long wiped by then.
        if self.taken.len() > 40 {
            self.taken.remove(0);
        }
        self.jobs.push(job);
        None
    }
    pub fn drop_job(&mut self, id: JobId) {
        self.jobs.retain(|j| j.id != id);
    }
    /// Takes back the jobs nobody is waiting for any more.
    pub fn overdue(&mut self) -> Vec<Job> {
        let day = self.day;
        let (late, still) = std::mem::take(&mut self.jobs).into_iter().partition(|j| j.by < day);
        self.jobs = still;
        late
    }
    fn paid_for(&mut self, id: JobId, pay: i64) {
        self.drop_job(id);
        self.credits += pay;
        self.record.jobs += 1;
        self.record.earned += pay;
    }

    /// A raider went down to the player's lances. Returns what that finished.
    pub fn raider_down(&mut self, mark: Option<JobId>) -> Vec<(String, i64)> {
        let here = self.system;
        let mut done = vec![];
        for j in &mut self.jobs {
            match &mut j.task {
                Task::Hunt { .. } if mark == Some(j.id) => done.push((j.id, j.title(), j.pay)),
                Task::Clear { system, left, .. } if system.0 == here => {
                    *left = left.saturating_sub(1);
                    if *left == 0 {
                        done.push((j.id, j.title(), j.pay));
                    }
                }
                _ => {}
            }
        }
        self.close(done)
    }
    /// The player sank a hauler.
    pub fn hauler_down(&mut self) -> Vec<(String, i64)> {
        let here = self.system;
        let mut done = vec![];
        for j in &mut self.jobs {
            if let Task::Sink { system, left, .. } = &mut j.task
                && system.0 == here
            {
                *left = left.saturating_sub(1);
                if *left == 0 {
                    done.push((j.id, j.title(), j.pay));
                }
            }
        }
        self.close(done)
    }
    fn close(&mut self, done: Vec<(JobId, String, i64)>) -> Vec<(String, i64)> {
        done.into_iter()
            .map(|(id, title, pay)| {
                self.paid_for(id, pay);
                (title, pay)
            })
            .collect()
    }
    /// One ship of the convoy has arrived, or never will. Returns the pay for it and how many are still out there.
    pub fn convoy(&mut self, id: JobId, arrived: bool) -> Option<(i64, u32)> {
        let j = self.jobs.iter_mut().find(|j| j.id == id)?;
        let Task::Escort { left, of, .. } = &mut j.task else { return None };
        *left = left.saturating_sub(1);
        let (left, pay) = (*left, if arrived { j.pay / *of as i64 } else { 0 });
        self.credits += pay;
        self.record.earned += pay;
        if arrived {
            self.record.guarded += 1;
        }
        if left == 0 {
            self.drop_job(id);
            // A convoy that lost its last ship on the doorstep still counts, one that lost them all does not.
            self.record.jobs += arrived as u32;
        }
        Some((pay, left))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::SYSTEMS;

    fn with(task: Task) -> Career {
        let mut c = Career::new(1);
        c.jobs.push(Job { id: JobId(7), task, pay: 900, by: 9.0 });
        c
    }

    #[test]
    fn boards_hold_still_for_a_day_and_offer_every_kind_of_work_somewhere() {
        let g = Galaxy::new(1984, SYSTEMS);
        let mut seen = [0; 4];
        for system in 0..g.systems.len() {
            let jobs = board(&g, system, 0.2);
            assert_eq!(jobs, board(&g, system, 0.9));
            for j in &jobs {
                assert!(j.place() != system && j.pay > 0 && j.by > 3.0, "{j:?}");
                assert!(g.route(system, j.place(), BASE_RANGE).is_some_and(|r| r.len() <= 3), "{j:?} is too far");
                seen[match j.task { Task::Hunt { .. } => 0, Task::Clear { .. } => 1, Task::Sink { .. } => 2, Task::Escort { .. } => 3 }] += 1;
            }
            let ids: std::collections::HashSet<_> = jobs.iter().map(|j| j.id).collect();
            assert_eq!(ids.len(), jobs.len());
        }
        assert!(seen.iter().all(|n| *n > 30), "{seen:?}");
        assert!(board(&g, 0, 0.0).len() >= 2, "a beginner needs something to choose from");
    }

    #[test]
    fn a_job_leaves_the_board_when_taken_and_never_comes_back() {
        let g = Galaxy::new(1984, SYSTEMS);
        let mut c = Career::new(1984);
        let id = c.offers(&g)[0].id;
        assert_eq!(c.accept(&g, id), None);
        assert!(c.offers(&g).iter().all(|j| j.id != id));
        assert!(c.accept(&g, id).is_some());
        c.drop_job(id);
        assert!(c.offers(&g).iter().all(|j| j.id != id));
    }

    #[test]
    fn a_bounty_is_paid_for_the_right_raider_only() {
        let mut c = with(Task::Hunt { name: "Old Finch".into(), system: SystemId(0) });
        assert!(c.raider_down(None).is_empty() && c.raider_down(Some(JobId(8))).is_empty());
        assert_eq!(c.raider_down(Some(JobId(7))).len(), 1);
        assert_eq!((c.credits, c.jobs.len(), c.record.jobs), (1_500, 0, 1));
    }

    #[test]
    fn hired_guns_are_paid_when_the_last_one_falls_and_only_in_the_right_place() {
        let mut c = with(Task::Clear { system: SystemId(3), left: 2, of: 2 });
        assert!(c.raider_down(None).is_empty());
        c.system = 3;
        assert!(c.raider_down(None).is_empty());
        assert_eq!(c.raider_down(None).len(), 1);
        let mut c = with(Task::Sink { system: SystemId(0), left: 1, of: 1 });
        assert_eq!((c.hauler_down().len(), c.credits), (1, 1_500));
    }

    #[test]
    fn a_convoy_pays_by_the_ship() {
        let mut c = with(Task::Escort { to: SystemId(4), left: 3, of: 3 });
        assert_eq!(c.convoy(JobId(7), false), Some((0, 2)));
        assert_eq!(c.convoy(JobId(7), true), Some((300, 1)));
        assert_eq!(c.convoy(JobId(7), true), Some((300, 0)));
        assert_eq!((c.credits, c.jobs.len(), c.record.jobs, c.record.guarded), (1_200, 0, 1, 2));
        assert_eq!(c.convoy(JobId(7), true), None);
    }

    #[test]
    fn late_jobs_are_taken_back() {
        let mut c = with(Task::Clear { system: SystemId(3), left: 2, of: 2 });
        assert!(c.overdue().is_empty());
        c.day = 9.5;
        assert_eq!((c.overdue().len(), c.jobs.len()), (1, 0));
    }
}
