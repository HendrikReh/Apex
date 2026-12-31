//! Station entry, order feedback and checkpoint handling.

use super::*;
use crate::career::station::Receipt;

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Feedback<'w> {
    pub(super) notes: MessageWriter<'w, Note>,
    cues: MessageWriter<'w, Cue>,
    deeds: MessageWriter<'w, Deed>,
}

impl Feedback<'_> {
    /// Finish the save before the next button can act on its result.
    pub(super) fn transact(&mut self, order: Order, life: &mut Life, drift: &Drift, front: &mut Front, run: &Run) {
        let receipt = match order.apply(&mut life.0, &drift.0) {
            Ok(receipt) => receipt,
            Err(why) => {
                self.notes.write(Note(why.into()));
                self.cues.write(Cue::Deny);
                return;
            }
        };
        front.orders += 1;
        match receipt {
            Receipt::Trade { requested, traded, stopped } => {
                for _ in 0..traded { self.deeds.write(Deed::Traded); }
                if let Some(why) = stopped {
                    let action = if matches!(order, Order::Buy(..)) { "Bought" } else { "Sold" };
                    self.notes.write(Note(format!("{action} {traded} of {requested}. {}", why.text())));
                }
            }
            Receipt::Freed(n) => {
                self.notes.write(Note(if n == 1 { "One of them stays at the lock for a moment, looking back at your ship.".into() } else { format!("{n} people walk out into the light. Nobody asks what they cost.") }));
            }
            Receipt::Done => {}
        }
        if !matches!(order, Order::GiveUp(_)) { self.cues.write(Cue::Coin); }
        save(life, front, run, Pending::Stay, matches!(receipt, Receipt::Trade { .. }));
    }
}

pub(crate) fn dock(life: Res<Life>, mut front: ResMut<Front>, run: Res<Run>) {
    front.sheet = Sheet::None;
    front.desk = Desk::Market;
    checkpoint(&life, &mut front, &run, Pending::Stay);
}

pub(super) fn checkpoint(life: &Life, front: &mut Front, run: &Run, pending: Pending) -> bool {
    save(life, front, run, pending, false)
}

fn save(life: &Life, front: &mut Front, run: &Run, pending: Pending, trade: bool) -> bool {
    if !front.pilots.training && let Some(folder) = run.folder() {
        let result = front.pilots.checkpoint(folder, &life.0, pending, trade);
        if let Err(e) = result {
            error!("career operation {pending:?} failed: {e}");
            front.troubles.push((if pending == Pending::Retire { Task::Retire } else { Task::Save }, e.kind()));
            front.sheet = Sheet::Failed(pending);
            return false;
        }
        front.has_save = pending != Pending::Retire;
        if front.has_save {
            front.saved_day = Some(life.0.day);
        }
    }
    front.sheet = Sheet::None;
    true
}
