//! Title, settings, pause and end screens.

use super::*;

/// One of several answers. The one that counts is lit.
fn choice(p: &mut ChildSpawnerCommands, label: &str, on: bool, what: Do) {
    if on { strong(p, label, what) } else { plain(p, label, what) }
}
fn setting(p: &mut ChildSpawnerCommands, label: &str, fill: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn(row(16.0)).with_children(|p| {
        p.spawn(Node { width: px(190), flex_shrink: 0.0, ..default() }).with_child(text(label, bold(17.0), PAPER));
        p.spawn(row(8.0)).with_children(fill);
    });
}
/// Steps from `low` to `high` in a row, lit up to where the setting stands.
fn steps(p: &mut ChildSpawnerCommands, label: &str, (low, high): (u8, u8), now: u8, set: impl Fn(u8) -> Set) {
    setting(p, label, |p| {
        p.spawn(row(3.0)).with_children(|p| {
            for v in low.max(1)..=high {
                let (rest, hot) = if v <= now { (TEAL, Color::srgb(0.55, 0.95, 0.82)) } else { (INK_3, MUTED) };
                p.spawn(button(Do::Set(set(v)), Node { width: px(30), height: px(24), ..default() }, rest, hot)).insert(Name::new(format!("{label} {v}")));
            }
        });
        if low == 0 {
            p.spawn(button(Do::Set(set(0)), Node { padding: pad(14.0, 7.0), margin: UiRect::left(px(8)), ..default() }, if now == 0 { AMBER } else { INK_2 }, if now == 0 { AMBER } else { INK_3 }))
                .insert(Name::new(format!("{label} off")))
                .with_child((text("Off", bold(15.0), if now == 0 { DARK } else { PAPER }), TextLayout::no_wrap()));
        }
    });
}
pub(super) fn settings_dialog(p: &mut ChildSpawnerCommands, tab: Tab, s: &Settings, controller: bool) {
    let on_off = |p: &mut ChildSpawnerCommands, label: &str, now: bool, set: fn(bool) -> Set| {
        setting(p, label, |p| {
            for (word, v) in [("On", true), ("Off", false)] {
                let (rest, hot, ink) = if v == now { (AMBER, Color::srgb(1.0, 0.78, 0.46), DARK) } else { (INK_2, INK_3, PAPER) };
                // Read out loud, a bare "On" would not say what for.
                p.spawn((button(Do::Set(set(v)), Node { padding: pad(18.0, 9.0), ..default() }, rest, hot), Name::new(format!("{label}: {word}"))))
                    .with_child((text(word, bold(16.0), ink), TextLayout::no_wrap()));
            }
        });
    };
    dialog(p, 980.0, |p| {
        p.spawn(text("Settings", head(44.0), PAPER));
        p.spawn(row(8.0)).with_children(|p| {
            for (label, t) in [("Display", Tab::Display), ("Sound", Tab::Sound), ("Controls", Tab::Controls), ("Difficulty", Tab::Difficulty)] {
                choice(p, label, t == tab, Do::Tab(t));
            }
        });
        // As high as the longest page, so the dialog keeps still when turning to another.
        p.spawn(Node { min_height: px(476), ..col(22.0) }).with_children(|p| match tab {
            Tab::Display => {
                setting(p, "Show in", |p| {
                    choice(p, "Window", !s.full_screen, Do::Set(Set::FullScreen(false)));
                    choice(p, "Full screen", s.full_screen, Do::Set(Set::FullScreen(true)));
                });
                p.spawn(col(10.0)).with_children(|p| {
                    p.spawn(text("Resolution", bold(17.0), PAPER));
                    let mut list = vec![("Automatic", "Fits this display".to_string(), None)];
                    list.extend(DISPLAYS.iter().map(|(name, w, h)| (*name, format!("{w} × {h}"), Some(UVec2::new(*w, *h)))));
                    for three in list.chunks(3) {
                        p.spawn(row(8.0)).with_children(|p| {
                            for (name, size, value) in three {
                                let on = s.resolution == *value;
                                let node = Node { width: px(294), padding: pad(16.0, 9.0), justify_content: JustifyContent::SpaceBetween, ..default() };
                                p.spawn(button(Do::Set(Set::Resolution(*value)), node, if on { AMBER } else { INK_2 }, if on { AMBER } else { INK_3 })).with_children(|p| {
                                    p.spawn((text(*name, bold(16.0), if on { DARK } else { PAPER }), TextLayout::no_wrap()));
                                    p.spawn((text(size.clone(), body(15.0), if on { DARK } else { MUTED }), TextLayout::no_wrap()));
                                });
                            }
                        });
                    }
                    p.spawn((text("", body(16.0), PAPER), Live::Picture));
                });
                setting(p, "If it gets too much", |p| {
                    choice(p, "Keep it smooth", !s.every_pixel, Do::Set(Set::EveryPixel(false)));
                    choice(p, "Keep every pixel", s.every_pixel, Do::Set(Set::EveryPixel(true)));
                    let advice = if s.every_pixel { "Sharpest, but large sizes may stutter." } else { "Fewer pixels when needed. Text stays sharp." };
                    p.spawn(text(advice, body(16.0), MUTED)).insert(Node { margin: UiRect::left(px(10)), ..default() });
                });
                on_off(p, "Show frame rate", s.frame_rate, Set::FrameRate);
                on_off(p, "Shake when hit", s.shake, Set::Shake);
            }
            Tab::Sound => {
                steps(p, "Effects", (0, LOUDEST), s.effects_volume, Set::Effects);
                steps(p, "Music", (0, LOUDEST), s.music_volume, Set::Music);
                setting(p, "Ship's computer", |p| {
                    for who in Speaker::ALL {
                        choice(p, who.name(), s.speaker == who, Do::Set(Set::Speaker(who)));
                    }
                });
                if s.speaker != Speaker::Off {
                    steps(p, "Its volume", (1, LOUDEST), s.speaker_volume, Set::SpeakerVolume);
                }
                p.spawn(text(s.speaker.describe(), body(16.0), MUTED));
            }
            Tab::Controls => {
                steps(p, "Mouse speed", (1, SWIFTEST), s.mouse_speed, Set::MouseSpeed);
                if controller {
                    steps(p, "Stick speed", (1, SWIFTEST), s.stick_speed, Set::StickSpeed);
                    on_off(p, "Vibration, triggers", s.rumble, Set::Rumble);
                }
                setting(p, if controller { "Stick or mouse up" } else { "Mouse or arrow up" }, |p| {
                    choice(p, "Nose up", !s.flipped, Do::Set(Set::Flipped(false)));
                    choice(p, "Nose down", s.flipped, Do::Set(Set::Flipped(true)));
                });
                key_list(p, controller);
            }
            Tab::Difficulty => {
                for level in Level::ALL {
                    p.spawn(row(20.0)).with_children(|p| {
                        let on = s.level == level;
                        p.spawn(button(Do::Set(Set::Level(level)), Node { width: px(150), flex_shrink: 0.0, padding: pad(18.0, 11.0), ..default() }, if on { AMBER } else { INK_2 }, if on { AMBER } else { INK_3 }))
                            .with_child((text(level.name(), bold(17.0), if on { DARK } else { PAPER }), TextLayout::no_wrap()));
                        p.spawn(text(level.describe(), body(17.0), if on { PAPER } else { MUTED }));
                    });
                }
                p.spawn(text("Each pilot keeps a difficulty. Your last choice sets the next pilot’s level. Prices, pay and ranks stay the same.", body(16.0), MUTED));
            }
        });
        p.spawn(row(10.0)).with_children(|p| strong(p, "Close", Do::Close));
    });
}

pub(super) fn title(p: &mut ChildSpawnerCommands, front: &Front, controller: bool) {
    p.spawn((
        Pickable::IGNORE,
        Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: px(620), height: percent(100), padding: UiRect::new(px(84), px(20), px(0), px(0)), justify_content: JustifyContent::Center, ..col(0.0) },
        BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.80), 0.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.0), 100.0)])),
    ))
    .with_children(|p| {
        p.spawn((text("APEX", head(168.0), PAPER), LetterSpacing::Px(14.0)));
        p.spawn((Node { width: px(76), height: px(3), margin: UiRect::new(px(6), px(0), px(-6), px(18)), ..default() }, BackgroundColor(AMBER)));
        p.spawn(text(about::TAGLINE, body(19.0), PAPER)).insert(Node { max_width: px(420), margin: UiRect::new(px(6), px(0), px(0), px(40)), ..default() });
        let entry = |p: &mut ChildSpawnerCommands, label: &str, what: Do, first: bool| {
            p.spawn(button(what, Node { width: px(300), padding: pad(18.0, 11.0), margin: UiRect::bottom(px(8)), justify_content: JustifyContent::FlexStart, ..default() }, if first { AMBER } else { INK }, if first { Color::srgb(1.0, 0.78, 0.46) } else { INK_3 }))
                .with_child(text(label, bold(19.0), if first { DARK } else { PAPER }));
        };
        if front.has_save {
            entry(p, "Continue", Do::Continue, true);
            entry(p, "New career", Do::Begin, false);
            entry(p, "First flight", Do::Lessons, false);
        } else {
            // Newcomers are pointed at the lessons.
            entry(p, "First flight", Do::Lessons, true);
            entry(p, "New career", Do::Begin, false);
        }
        entry(p, "Settings", Do::Open(Sheet::Settings), false);
        entry(p, "Careers", Do::Open(Sheet::Careers), false);
        entry(p, "About", Do::Open(Sheet::About), false);
        entry(p, "Quit", Do::Open(Sheet::Quit), false);
        if let Some(line) = front.pilots.message { p.spawn(text(line, body(16.0), AMBER)); }
        // Nothing else on this screen would show that it was found.
        if controller {
            p.spawn(text("Controller ready.\nD-pad moves, Cross selects, Circle goes back.", body(15.0), PAPER)).insert(Node { max_width: px(420), margin: UiRect::new(px(6), px(0), px(18), px(0)), ..default() });
        }
    });
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: px(26), bottom: px(20), ..default() })).with_child(text(format!("Version {}   {}", about::VERSION, about::COPYRIGHT), body(14.0), MUTED));
}

pub(super) fn about_dialog(p: &mut ChildSpawnerCommands, graphics: Option<&RenderAdapterInfo>, copied: Option<bool>) {
    dialog(p, 640.0, |p| {
        p.spawn(col(2.0)).with_children(|p| {
            p.spawn((text("APEX", head(76.0), PAPER), LetterSpacing::Px(6.0)));
            p.spawn(text(format!("Version {}", about::VERSION), bold(17.0), AMBER)).insert(Node { margin: UiRect::new(px(3), px(0), px(-12), px(6)), ..default() });
            p.spawn(text(about::TAGLINE, body(17.0), PAPER));
        });
        p.spawn(col(5.0)).with_children(|p| {
            for (k, v) in about::facts(graphics) {
                p.spawn(row(10.0)).with_children(|p| {
                    p.spawn(Node { width: px(104), flex_shrink: 0.0, ..default() }).with_child(text(k, body(15.0), MUTED));
                    p.spawn(text(v, bold(15.0), PAPER));
                });
            }
        });
        p.spawn(col(2.0)).with_children(|p| {
            p.spawn(text(about::COPYRIGHT, bold(14.0), PAPER));
            p.spawn(text(about::LICENCE, body(14.0), PAPER));
            p.spawn(text(about::THANKS, body(14.0), MUTED));
        });
        p.spawn(Node { margin: UiRect::top(px(6)), ..row(10.0) }).with_children(|p| {
            let copy = match copied { None => "Copy for a Bug Report", Some(true) => "Copied", Some(false) => "Could not copy" };
            for (label, what, width, (rest, hot, ink)) in [("Close", Do::Close, 190.0, (AMBER, Color::srgb(1.0, 0.78, 0.46), DARK)), (copy, Do::Report, 250.0, (INK_2, INK_3, if copied == Some(true) { TEAL } else { PAPER }))] {
                // As wide as the longest label, so nothing moves when it changes.
                p.spawn(button(what, Node { width: px(width), padding: pad(0.0, 13.0), ..default() }, rest, hot)).with_child((text(label, bold(18.0), ink), TextLayout::no_wrap()));
            }
        });
    });
}

pub(super) fn quit_dialog(p: &mut ChildSpawnerCommands, screen: Screen, front: &Front, life: &Career) {
    dialog(p, 540.0, |p| {
        p.spawn(text("Quit Apex?", head(40.0), PAPER));
        let line = match screen {
            _ if front.pilots.training => "Training ends here. Nothing from this flight will be saved.",
            Screen::Flight if front.saved_day.is_none() => "Your career is saved when you first berth. This flight will be lost.",
            Screen::Flight if front.saved_day.is_some_and(|d| life.day > d) => "Your career was last saved when you berthed. Everything since then, including the last jump, will be lost.",
            Screen::Flight => "Your career was last saved at the station. This flight will be lost.",
            Screen::Docked => "Apex will save your career before quitting.",
            _ => "",
        };
        if !line.is_empty() {
            p.spawn(text(line, body(17.0), PAPER));
        }
        p.spawn(row(10.0)).with_children(|p| {
            strong(p, "Quit", Do::Quit);
            plain(p, if screen == Screen::Flight { "Keep flying" } else { "Stay" }, Do::Close);
        });
    });
}

pub(super) fn pause(p: &mut ChildSpawnerCommands, controller: bool) {
    dialog(p, if controller { 900.0 } else { 720.0 }, |p| {
        p.spawn(text("Paused", head(44.0), PAPER));
        key_list(p, controller);
        p.spawn(row(10.0)).with_children(|p| {
            strong(p, "Resume", Do::Close);
            plain(p, "Settings", Do::Open(Sheet::Settings));
            plain(p, "About", Do::Open(Sheet::About));
            plain(p, "Start screen", Do::ToTitle);
            plain(p, "Quit", Do::Open(Sheet::Quit));
        });
    });
}

fn key_list(p: &mut ChildSpawnerCommands, controller: bool) {
    let lists: &[(&str, f32, &[(&str, &str)])] = if controller {
        &[
            ("Controller", 92.0, &[("Left stick", "Turn"), ("Right stick", "Throttle, roll"), ("D-pad", "Slide"), ("R2", "Fire"), ("L2", "Boost"), ("L1", "Drift"), ("R1", "Target")]),
            ("", 76.0, &[("Cross", "Jump"), ("Circle", "Stop"), ("Triangle", "Berthing pilot"), ("Square", "Cockpit view"), ("Touchpad", "Chart"), ("Options", "Pause")]),
            ("In menus", 56.0, &[("D-pad", "Move"), ("Cross", "Select"), ("Circle", "Back"), ("L1, R1", "Turn page")]),
            ("Keyboard", 16.0, &[("G", "Deal, bribe, rob"), ("C", "Dump contraband"), ("K", "End the lessons")]),
        ]
    } else {
        &[
            ("", 152.0, &[("Mouse, arrows", "Turn"), ("A, D", "Roll"), ("W, S, X", "Throttle, stop"), ("Q, E, R, F", "Slide"), ("Shift", "Boost"), ("Space", "Drift"), ("C", "Dump contraband"), ("Arrows, Return", "Menus"), ("Backspace", "Erase a letter in Rename")]),
            ("", 152.0, &[("Left button, Return", "Fire"), ("T, right button", "Target"), ("M", "Chart"), ("J", "Jump"), ("B", "Berthing pilot"), ("V", "Cockpit view"), ("G", "Deal, bribe, rob"), ("Tab, Esc", "Next page, back"), ("K", "End the lessons")]),
        ]
    };
    p.spawn(Node { align_items: AlignItems::FlexStart, ..row(if controller { 34.0 } else { 40.0 }) }).with_children(|p| {
        for (title, wide, list) in lists {
            p.spawn(col(6.0)).with_children(|p| {
                if controller {
                    // The second column goes on with the first.
                    p.spawn(text(if title.is_empty() { " " } else { *title }, body(14.0), MUTED));
                }
                for (k, v) in *list {
                    p.spawn(row(12.0)).with_children(|p| {
                        p.spawn(Node { width: px(*wide), flex_shrink: 0.0, ..default() }).with_child((text(*k, bold(15.0), AMBER), TextLayout::no_wrap()));
                        p.spawn((text(*v, body(15.0), PAPER), TextLayout::no_wrap()));
                    });
                }
            });
        }
    });
}

pub(super) fn ending(p: &mut ChildSpawnerCommands, front: &Front, life: &Career, drift: &Drift) {
    p.spawn((
        Pickable::IGNORE,
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.97), 0.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.95), 38.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.15), 75.0)])),
    ));
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(84), top: px(0), height: percent(100), justify_content: JustifyContent::Center, ..col(26.0) })).with_children(|p| {
        let here = &drift.0.systems[life.system].name;
        let (title, line, tint) = if front.retired {
            ("SAFE HARBOUR", format!("You sell the ship at {here}, walk to the window, and watch someone else fly the lane badly."), TEAL)
        } else {
            ("LOST", format!("The wardens at {here} log a flash, a cloud of ceramic, and no beacon."), RED)
        };
        p.spawn(col(4.0)).with_children(|p| {
            p.spawn((text(title, head(124.0), tint), LetterSpacing::Px(8.0)));
            p.spawn(text(line, body(20.0), PAPER)).insert(Node { max_width: px(640), ..default() });
        });
        let r = &life.record;
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, max_width: px(760), row_gap: px(18), ..row(46.0) }).with_children(|p| {
            for (k, v) in [
                ("Rank", life.rank().to_string()),
                ("Trading profit", credits(r.profit)),
                ("Credits", credits(life.credits)),
                ("Raiders", r.raiders.to_string()),
                ("Jobs done", r.jobs.to_string()),
                ("Jumps", r.jumps.to_string()),
                ("Systems seen", format!("{} of {}", r.visited.len(), drift.0.systems.len())),
                ("Days out", format!("{:.0}", life.day.ceil())),
            ] {
                p.spawn(col(0.0)).with_children(|p| {
                    p.spawn(text(v, head(40.0), PAPER));
                    p.spawn(text(k, body(14.0), MUTED));
                });
            }
        });
        p.spawn(row(10.0)).with_children(|p| {
            if let Some(line) = front.pilots.message { p.spawn(text(line, body(16.0), AMBER)); }
            if front.has_save && !front.retired {
                strong(p, "Return to your last berth", Do::Continue);
                plain(p, "Start screen", Do::ToTitle);
            } else {
                strong(p, "Start screen", Do::ToTitle);
            }
            plain(p, "Quit", Do::Open(Sheet::Quit));
        });
    });
}
