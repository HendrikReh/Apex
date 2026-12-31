//! Menus without a mouse: the arrow keys move a ring from button to button, Return presses the one it is on and
//! Tab turns the page. On the chart the ring picks systems, and a second look at one sets the course.
//! A controller presses the same keys, see `src/pad.rs`.

use bevy::{
    prelude::*,
    ui::UiGlobalTransform,
    ui_widgets::{Activate, Button},
    window::CursorMoved,
};

use crate::{
    pad::Pad,
    play::{Cue, Life, Screen},
    settings::Settings,
    ui::{Act, Do, Front, Modal, Sheet},
};

#[derive(Resource, Default)]
pub struct Ring {
    /// Hidden until a key asks for it, and again as soon as the mouse moves.
    on: bool,
    /// A controller works the menus. It has nothing else to point with, so the ring shows at once.
    led: bool,
    /// The button it is on, by what it does. Buttons themselves come and go with every change.
    what: Option<Do>,
    at: Vec2,
    place: Option<(Screen, Sheet)>,
    /// A fire control used in a menu stays disarmed until released.
    pub held: bool,
    /// Seconds until an arrow key that is held down counts again.
    again: f32,
}

type Buttons<'w, 's> = Query<'w, 's, (Entity, &'static Act, &'static ComputedNode, &'static UiGlobalTransform), With<Button>>;
type Spot = (Entity, Do, Rect);

/// All buttons that can be pressed right now. Behind a dialog there are none.
fn spots(buttons: &Buttons, modal: &Query<Entity, With<Modal>>, parents: &Query<&ChildOf>) -> Vec<Spot> {
    let top = modal.iter().next();
    let inside = |e: Entity| top.is_none_or(|t| parents.iter_ancestors(e).any(|a| a == t));
    buttons.iter().filter(|b| b.2.size.min_element() > 0.0 && inside(b.0)).map(|(e, act, node, at)| (e, act.0, Rect::from_center_size(at.translation, node.size))).collect()
}

/// The next one in this direction: near, and rather straight ahead than off to the side.
fn next(from: Rect, all: &[Rect], dir: Vec2) -> Option<usize> {
    let half = |r: &Rect, d: Vec2| (r.half_size() * d.abs()).element_sum();
    let across = dir.perp();
    let score = |r: &Rect| {
        let gap = r.center() - from.center();
        let (ahead, aside) = (gap.dot(dir), gap.dot(across).abs());
        let beside = (aside - half(&from, across) - half(r, across)).max(0.0);
        (ahead > 2.0 && beside <= ahead * 8.0).then(|| (ahead - half(&from, dir) - half(r, dir)).max(0.0) + 2.0 * beside + 0.3 * aside + 0.1 * ahead)
    };
    all.iter().enumerate().filter_map(|(i, r)| Some((i, score(r)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|b| b.0)
}

/// Among systems on the chart it is the nearest within 45 degrees. Tried on many galaxies, other rules left a few out
/// that no arrow would lead to.
fn next_system(from: Vec2, all: &[Vec2], dir: Vec2) -> Option<usize> {
    let score = |at: &Vec2| {
        let gap = *at - from;
        let ahead = gap.dot(dir);
        (ahead > 0.5 && gap.dot(dir.perp()).abs() <= ahead).then_some(gap.length())
    };
    all.iter().enumerate().filter_map(|(i, p)| Some((i, score(p)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|b| b.0)
}

/// Where the ring starts. Where Return could cost something, that is the way out.
fn first(all: &[Spot], front: &Front, life: &Life) -> Option<usize> {
    let find = |what: Do| all.iter().position(|s| s.1 == what);
    match front.sheet {
        Sheet::Delete | Sheet::Recover | Sheet::Rename | Sheet::Quit | Sheet::NewPilot(_) | Sheet::Retire | Sheet::Failed(crate::ui::Pending::Retire) => find(Do::Close),
        Sheet::Failed(_) => find(Do::Retry),
        Sheet::Chart => find(Do::Pick(front.picked.unwrap_or(life.0.system))),
        _ => None,
    }
    .or_else(|| (0..all.len()).min_by_key(|&i| ((all[i].2.min.y / 12.0) as i32, all[i].2.min.x as i32)))
}

fn follow(all: &[Spot], now: usize, dir: Vec2) -> Option<usize> {
    // Only at the edge of the chart does an arrow lead away from the systems.
    let system = |i: &usize| matches!(all[*i].1, Do::Pick(_));
    if system(&now) {
        let picks: Vec<usize> = (0..all.len()).filter(system).collect();
        let places: Vec<Vec2> = picks.iter().map(|&i| all[i].2.center()).collect();
        if let Some(i) = next_system(all[now].2.center(), &places, dir) {
            return Some(picks[i]);
        }
    }
    next(all[now].2, &all.iter().map(|s| s.2).collect::<Vec<_>>(), dir)
}

#[allow(clippy::too_many_arguments)]
pub fn steer(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons_down: Res<ButtonInput<MouseButton>>,
    mut mouse: MessageReader<CursorMoved>,
    screen: Res<State<Screen>>,
    front: Res<Front>,
    life: Res<Life>,
    settings: Res<Settings>,
    pad: Res<Pad>,
    mut ring: ResMut<Ring>,
    buttons: Buttons,
    modal: Query<Entity, With<Modal>>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
    mut out: MessageWriter<Do>,
    mut cues: MessageWriter<Cue>,
) {
    use KeyCode::*;
    let ring = &mut *ring;
    let trigger = keys.any_pressed([Enter, NumpadEnter, ControlLeft]) || buttons_down.pressed(MouseButton::Left);
    ring.held = trigger && (ring.held || *screen.get() != Screen::Flight || front.sheet != Sheet::None);
    if mouse.read().any(|m| m.delta.is_some_and(|d| d.length() > 0.5)) {
        ring.on = false;
    }
    let place = (*screen.get(), front.sheet);
    let before = ring.place.replace(place);
    if place == (Screen::Flight, Sheet::None) {
        (ring.on, ring.what) = (false, None);
        return;
    }
    // A press only counts if the ring was there to be seen before it.
    let shown = ring.on;
    ring.on |= pad.leading && (!ring.led || before != Some(place));
    ring.led = pad.leading;
    if before != Some(place) {
        ring.what = None;
        // The buttons still belong to the screen before. The ring would look for its place among them.
        if before.is_none_or(|b| b.0 != place.0) {
            return;
        }
    }
    if !ring.on && !keys.any_pressed([ArrowLeft, ArrowRight, ArrowUp, ArrowDown, Tab, Enter, NumpadEnter]) {
        return;
    }
    let all = spots(&buttons, &modal, &parents);
    // A button that is gone hands over to its neighbour.
    let near = |to: Vec2, only: Option<Do>| {
        (0..all.len()).filter(|&i| only.is_none_or(|d| all[i].1 == d)).min_by(|&a, &b| all[a].2.center().distance(to).total_cmp(&all[b].2.center().distance(to)))
    };
    let now = match ring.what {
        Some(what) => near(ring.at, Some(what)).or_else(|| near(ring.at, None)),
        None => first(&all, &front, &life),
    };
    let Some(mut now) = now else { return };

    if keys.just_pressed(Tab) {
        let back = keys.any_pressed([ShiftLeft, ShiftRight]);
        let mut pages: Vec<&Spot> = all.iter().filter(|s| matches!(s.1, Do::Tab(_) | Do::Desk(_))).collect();
        pages.sort_by(|a, b| a.2.min.x.total_cmp(&b.2.min.x));
        if front.sheet == Sheet::Chart {
            out.write(Do::Zoom);
        } else if let Some(i) = pages.iter().position(|s| front.open(s.1)) {
            let page = pages[(i + if back { pages.len() - 1 } else { 1 }) % pages.len()];
            (ring.on, ring.what, ring.at) = (true, Some(page.1), page.2.center());
            out.write(page.1);
        }
        cues.write(Cue::Click);
        return;
    }

    let arrows = [(ArrowLeft, Vec2::NEG_X), (ArrowRight, Vec2::X), (ArrowUp, Vec2::NEG_Y), (ArrowDown, Vec2::Y)];
    let mut dir = arrows.iter().find(|a| keys.just_pressed(a.0)).map(|a| a.1);
    if dir.is_some() {
        ring.again = 0.35;
    } else if let Some(held) = arrows.iter().find(|a| keys.pressed(a.0)) {
        ring.again -= time.delta_secs();
        if ring.again <= 0.0 {
            ring.again = 0.08;
            dir = Some(held.1);
        }
    }
    let go = keys.any_just_pressed([Enter, NumpadEnter]);
    // The first key only shows where the ring is.
    if !shown && (dir.is_some() || go) {
        ring.on = true;
        ring.held |= go;
    } else if let Some(dir) = dir {
        if let Some(mut to) = follow(&all, now, dir) {
            let (from, onto) = (all[now].1, all[to].1);
            match (from, onto) {
                (Do::Set(a), Do::Set(b)) if a.kin(b) => {
                    // Along a row of steps the setting follows the ring.
                    if b.steps() {
                        out.write(onto);
                    }
                }
                // Coming from elsewhere, the ring lands on what is set.
                (_, Do::Set(b)) => to = (0..all.len()).find(|&i| matches!(all[i].1, Do::Set(s) if s.kin(b) && settings.has(s))).unwrap_or(to),
                (_, Do::Pick(_)) => {
                    out.write(onto);
                }
                _ => {}
            }
            now = to;
        }
    } else if go {
        ring.held = true;
        match all[now].1 {
            Do::Pick(i) if front.picked == Some(i) => {
                out.write(Do::Plot);
                cues.write(Cue::Click);
            }
            _ => commands.trigger(Activate { entity: all[now].0 }),
        }
    }
    (ring.what, ring.at) = (Some(all[now].1), all[now].2.center());
}

/// Runs after the screen is built, so that a new button wears the ring at once.
pub fn paint(ring: Res<Ring>, buttons: Query<(Entity, &Act, &UiGlobalTransform, Has<Outline>), With<Button>>, modal: Query<Entity, With<Modal>>, parents: Query<&ChildOf>, mut commands: Commands) {
    let top = modal.iter().next();
    let on = ring
        .what
        .filter(|_| ring.on)
        .and_then(|what| buttons.iter().filter(|b| b.1.0 == what && top.is_none_or(|t| parents.iter_ancestors(b.0).any(|a| a == t))).min_by(|a, b| a.2.translation.distance(ring.at).total_cmp(&b.2.translation.distance(ring.at))))
        .map(|b| b.0);
    for (e, _, _, worn) in &buttons {
        if worn && on != Some(e) {
            commands.entity(e).remove::<Outline>();
        } else if !worn && on == Some(e) {
            commands.entity(e).insert(Outline::new(px(2), px(3), Color::srgb(0.93, 0.92, 0.88)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galaxy::Galaxy;

    #[test]
    fn return_defaults_to_keeping_the_career() {
        use crate::ui::{Pending, Start};
        let life = Life(crate::career::Career::new(1));
        for (sheet, risk, safe) in [
            (Sheet::NewPilot(Start::Lessons), Do::StartPilot, Do::Close),
            (Sheet::NewPilot(Start::Docked), Do::StartPilot, Do::Close),
            (Sheet::Failed(Pending::Quit), Do::QuitUnsaved, Do::Retry),
            (Sheet::Failed(Pending::Retire), Do::Retry, Do::Close),
            (Sheet::Delete, Do::Delete, Do::Close),
            (Sheet::Recover, Do::Recover, Do::Close),
            (Sheet::Retire, Do::Retire, Do::Close),
        ] {
            let mut front = Front::default();
            front.sheet = sheet;
            let all = [(Entity::PLACEHOLDER, risk, Rect::default()), (Entity::PLACEHOLDER, safe, Rect::default())];
            assert_eq!(first(&all, &front, &life), Some(1));
        }
    }

    const DIRS: [Vec2; 4] = [Vec2::NEG_X, Vec2::X, Vec2::NEG_Y, Vec2::Y];

    /// How many can be reached from the first with the arrow keys alone.
    fn reached<T: Copy>(all: &[T], next: impl Fn(T, &[T], Vec2) -> Option<usize>) -> usize {
        let mut seen = vec![false; all.len()];
        let mut todo = vec![0];
        while let Some(i) = todo.pop() {
            if !std::mem::replace(&mut seen[i], true) {
                todo.extend(DIRS.iter().filter_map(|d| next(all[i], all, *d)));
            }
        }
        seen.iter().filter(|s| **s).count()
    }

    #[test]
    fn the_station_can_be_walked_with_arrows() {
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::new(x, y, x + w, y + h);
        // Three desks, eleven goods with two to four buttons each, and the column on the right.
        let mut all: Vec<Rect> = (0..3).map(|i| at(40.0 + i as f32 * 100.0, 150.0, 90.0, 38.0)).collect();
        for row in 0..11 {
            all.extend((0..if row % 3 == 0 { 4 } else { 2 }).map(|i| at(660.0 + i as f32 * 59.0, 260.0 + row as f32 * 37.0, 54.0, 27.0)));
        }
        let buy = 3;
        assert_eq!(next(all[buy], &all, Vec2::X), Some(buy + 1));
        assert_eq!(next(all[buy], &all, Vec2::Y), Some(buy + 4));
        assert_eq!(next(all[0], &all, Vec2::X), Some(1));
        assert_eq!(next(all[0], &all, Vec2::Y), Some(buy));
        assert_eq!(next(all[0], &all, Vec2::NEG_X), None);
        all.extend([at(1550.0, 400.0, 330.0, 44.0), at(1550.0, 456.0, 330.0, 46.0), at(1550.0, 514.0, 100.0, 38.0), at(1658.0, 514.0, 130.0, 38.0)]);
        assert_eq!(reached(&all, next), all.len());
        assert!(next(all[buy + 3], &all, Vec2::X).is_some_and(|i| i >= all.len() - 4));
    }

    #[test]
    fn every_system_on_the_chart_can_be_reached() {
        for seed in (0..30).map(|i| 1984 + i * 131) {
            let g = Galaxy::new(seed, crate::career::SYSTEMS);
            let reach = g.systems.iter().map(|s| s.at[0].abs().max(s.at[2].abs())).fold(1.0, f32::max) + 2.0;
            for (middle, scale) in [(0, 350.0 / reach), (0, 350.0 / 13.3), (40, 350.0 / 13.3)] {
                let from = if scale < 350.0 / 14.0 { Vec2::ZERO } else { Vec2::new(g.systems[middle].at[0], g.systems[middle].at[2]) };
                let mut order: Vec<usize> = (0..g.systems.len()).collect();
                order.swap(0, middle);
                let all: Vec<Vec2> = order.iter().map(|&i| (Vec2::new(g.systems[i].at[0], g.systems[i].at[2]) - from) * scale).filter(|p| p.abs().max_element() < 342.0).collect();
                assert_eq!(reached(&all, next_system), all.len(), "seed {seed}, around {middle}");
            }
        }
    }
}
