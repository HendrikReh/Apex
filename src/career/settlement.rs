//! Immediate consequences of a wreck and the job claims settled after convoy arrivals.

use super::Career;
use crate::{folk::Side, work::JobId};

#[derive(Debug, PartialEq)]
pub enum Loss {
    Player,
    Bounty(i64),
    Hunter,
    Crime(i64),
    Shard,
    Other,
}

/// Only a wreck can issue a claim. Consuming it prevents a second payment for the same ship.
pub struct Claim(JobChange);

enum JobChange {
    LostEscort(JobId),
    Raider(Option<JobId>),
    Hauler,
    Missed(JobId),
}

#[derive(Debug, PartialEq)]
pub enum Settlement {
    LostEscort(u32),
    Completed(Vec<(String, i64)>),
    Missed,
}

impl Career {
    pub fn wreck(&mut self, side: Side, mine: bool, skill: f32, order: f32, mark: Option<JobId>, ward: Option<JobId>) -> (Loss, Option<Claim>) {
        let loss = match side {
            Side::Player => Loss::Player,
            Side::Raider if mine => {
                let pay = if self.outlaw() { 0 } else { 90 + (skill * 260.0) as i64 };
                self.credits += pay;
                self.record.raiders += 1;
                self.writs.private += 25;
                Loss::Bounty(pay)
            }
            Side::Hunter => Loss::Hunter,
            Side::Muster | Side::Warden | Side::Hauler if mine => {
                self.crime(if side == Side::Hauler { 500 } else { 900 }, order);
                Loss::Crime(self.writs.due())
            }
            Side::Shard if mine => Loss::Shard,
            _ => Loss::Other,
        };
        let change = match (ward, side, mine) {
            (Some(id), _, _) => Some(JobChange::LostEscort(id)),
            (_, Side::Raider, true) => Some(JobChange::Raider(mark)),
            (_, Side::Hauler, true) => Some(JobChange::Hauler),
            (_, _, false) => mark.map(JobChange::Missed),
            _ => None,
        };
        (loss, change.map(Claim))
    }

    pub fn redeem(&mut self, claim: Claim) -> Option<Settlement> {
        Some(match claim.0 {
            JobChange::LostEscort(id) => Settlement::LostEscort(self.convoy(id, false)?.1),
            JobChange::Raider(mark) => Settlement::Completed(self.raider_down(mark)),
            JobChange::Hauler => Settlement::Completed(self.hauler_down()),
            JobChange::Missed(id) => {
                self.drop_job(id);
                Settlement::Missed
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{career::OUTLAW, work::{Job, Task}};

    fn job(id: u64, task: Task) -> Job { Job { id: JobId(id), task, by: 4.0, pay: 300 } }

    #[test]
    fn one_kill_can_pay_one_bounty_and_finish_two_distinct_contracts() {
        let mut c = Career::new(1);
        c.jobs.push(job(1, Task::Hunt { name: "Flint".into(), system: crate::galaxy::SystemId(c.system) }));
        c.jobs.push(job(2, Task::Clear { system: crate::galaxy::SystemId(c.system), left: 1, of: 1 }));
        let before = c.credits;
        let (loss, claim) = c.wreck(Side::Raider, true, 0.5, 0.9, Some(JobId(1)), None);
        assert_eq!(loss, Loss::Bounty(220));
        assert_eq!((c.credits - before, c.record.raiders, c.writs.private), (220, 1, 25));
        assert!(matches!(c.redeem(claim.unwrap()), Some(Settlement::Completed(jobs)) if jobs.len() == 2));
        assert_eq!((c.credits - before, c.record.jobs, c.record.earned), (820, 2, 600));
        assert!(c.jobs.is_empty());
        c.writs.criminal = OUTLAW;
        assert_eq!(c.wreck(Side::Raider, true, 1.0, 0.9, None, None).0, Loss::Bounty(0));
    }

    #[test]
    fn killing_an_escort_cannot_earn_a_hauler_contract() {
        let mut c = Career::new(1);
        c.jobs.push(job(7, Task::Escort { to: crate::galaxy::SystemId(2), left: 1, of: 1 }));
        c.jobs.push(job(8, Task::Sink { system: crate::galaxy::SystemId(c.system), left: 1, of: 1 }));
        let before = c.credits;
        let (loss, claim) = c.wreck(Side::Hauler, true, 0.0, 1.0, None, Some(JobId(7)));
        assert_eq!(loss, Loss::Crime(500));
        assert_eq!(c.redeem(claim.unwrap()), Some(Settlement::LostEscort(0)));
        assert_eq!((c.credits, c.jobs.len(), c.jobs[0].id), (before, 1, JobId(8)));
    }

    #[test]
    fn losing_the_quarry_drops_the_job_without_payment() {
        let mut c = Career::new(1);
        c.jobs.push(job(3, Task::Hunt { name: "Flint".into(), system: crate::galaxy::SystemId(c.system) }));
        let (loss, claim) = c.wreck(Side::Raider, false, 1.0, 1.0, Some(JobId(3)), None);
        assert_eq!(loss, Loss::Other);
        assert_eq!(c.redeem(claim.unwrap()), Some(Settlement::Missed));
        assert!(c.jobs.is_empty());
        assert_eq!((c.record.earned, c.record.raiders, c.writs.private), (0, 0, 0));
    }
}
