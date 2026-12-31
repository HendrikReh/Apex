//! Trade in flight and station entry.

use super::*;

pub(super) struct TradingPlugin;

impl Plugin for TradingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Tick, deals.in_set(Step::Deal))
            .add_systems(OnEnter(Screen::Docked), crate::ui::trading::dock);
    }
}

/// Business with a smuggler, done in passing.
#[allow(clippy::too_many_arguments)]
fn deals(
    contact: Res<Contact>,
    drift: Res<Drift>,
    mut state: ResMut<Traffic>,
    mut life: ResMut<Life>,
    player: Query<&Transform, With<Player>>,
    ships: Query<(&Transform, &Side), Without<Player>>,
    mut notes: MessageWriter<Note>,
    mut outcomes: MessageWriter<input::Outcome>,
) {
    let Ok(me) = player.single() else { return };
    let near = input::smuggler(me, &ships);
    if !near || state.stock == 0 || matches!(state.check, Check::Aboard { .. }) {
        return;
    }
    if !state.offered {
        state.offered = true;
        note(&mut notes, format!("A voice without a name: unstamped crates, {} credits each. G to take one.", life.0.whisper(&drift.0)));
    }
    if *contact == Contact::Deal {
        match life.0.deal(&drift.0) {
            Ok(price) => {
                state.stock -= 1;
                outcomes.write(input::Outcome::Bought { price, left: state.stock });
            }
            Err(why) => { outcomes.write(input::Outcome::Refused(why.text())); }
        }
    }
}
