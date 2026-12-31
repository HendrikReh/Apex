//! Two places where macOS talks to the game past the window: the menu bar and assistive technology.

use accesskit::{Action, NodeId};
use bevy::{
    a11y::{AccessibilityNode, ActionRequest},
    ecs::system::NonSendMarker,
    prelude::*,
    ui_widgets::{Activate, Button},
};
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::NSApplication;

pub struct MacPlugin;
impl Plugin for MacPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, ask_before_quitting).add_systems(PostUpdate, (name_buttons, press_for_assistants));
    }
}

/// "Quit Apex" in the menu, and Cmd+Q with it, would end the program on the spot. Sent to the
/// window's close button instead, it asks first, see `ui::closing`.
/// Quitting from the Dock and logging out still end the game at once.
fn ask_before_quitting(_main_thread: NonSendMarker) {
    let Some(here) = MainThreadMarker::new() else { return };
    let Some(bar) = NSApplication::sharedApplication(here).mainMenu() else { return };
    for item in bar.itemArray().iter().filter_map(|i| i.submenu()).flat_map(|m| m.itemArray().to_vec()) {
        if item.action() == Some(sel!(terminate:)) {
            // SAFETY: performClose: takes the sender as its only argument, as every menu action does,
            // and without a target of its own the item goes to the window in front.
            unsafe { item.setAction(Some(sel!(performClose:))) };
        }
    }
}

/// VoiceOver reads out what is written on a button.
pub(crate) fn name_buttons(mut buttons: Query<(Entity, &mut AccessibilityNode, Option<&Name>), Added<Button>>, children: Query<&Children>, texts: Query<&Text>) {
    for (entity, mut node, name) in &mut buttons {
        let written = children.iter_descendants(entity).filter_map(|c| texts.get(c).ok()).map(|t| t.0.as_str()).collect::<Vec<_>>().join(" ");
        let label = name.map_or(written, |n| n.to_string());
        node.set_label(label);
        node.add_action(Action::Click);
    }
}

fn press_for_assistants(mut requests: MessageReader<ActionRequest>, buttons: Query<Entity, With<Button>>, mut commands: Commands) {
    for request in requests.read().filter(|r| r.action == Action::Click) {
        if let Some(entity) = buttons.iter().find(|e| NodeId(e.to_bits()) == request.target_node) {
            commands.trigger(Activate { entity });
        }
    }
}
