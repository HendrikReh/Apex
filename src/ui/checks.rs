//! Menu actions with real Bevy messages and disposable player directories.

use super::*;
use super::trading::{dock, checkpoint};

fn menu_app(run: Run, screen: Screen) -> App {
    let mut app = App::new();
    app.insert_resource(run)
        .insert_resource(State::new(screen))
        .insert_resource(NextState::<Screen>::default())
        .insert_resource(Time::<Real>::default())
        .insert_resource(Life(Career::new(1)))
        .insert_resource(Drift(crate::galaxy::Galaxy::new(1, crate::career::SYSTEMS)))
        .init_resource::<Front>()
        .init_resource::<Course>()
        .init_resource::<Tutor>()
        .init_resource::<Settings>()
        .add_message::<Do>()
        .add_message::<Arrive>()
        .add_message::<Cue>()
        .add_message::<Note>()
        .add_message::<Deed>()
        .add_systems(Update, act);
    app
}

#[test]
fn even_scripted_menu_actions_use_the_staged_career() {
    let mut app = menu_app(Run::Scenario(73), Screen::Title);
    app.world_mut().write_message(Do::Lessons);
    app.update();
    assert_eq!(app.world().resource::<Life>().0.seed, 73);
    assert!(app.world().resource::<Tutor>().step.is_some());
    app.world_mut().write_message(Do::Continue);
    app.update();
    assert_eq!(app.world().resource::<Life>().0.seed, 73);
    assert!(!app.world().resource::<Front>().has_save);
}

#[test]
fn staged_station_actions_do_not_create_a_checkpoint() {
    let mut app = menu_app(Run::Screenshot(1), Screen::Docked);
    app.world_mut().write_message(Do::Order(Order::Buy(crate::market::GoodId::Flour, 1)));
    app.world_mut().write_message(Do::Set(Set::Level(Level::Hard)));
    app.update();
    assert_eq!(app.world().resource::<Life>().0.ship.loaded(), 1);
    assert_eq!(app.world().resource::<Settings>().level, Level::Hard);
    assert!(!app.world().resource::<Front>().has_save);
    app.world_mut().resource_mut::<Life>().0.record.profit = 500_000;
    app.world_mut().resource_mut::<Front>().sheet = Sheet::Retire;
    app.world_mut().write_message(Do::Retire);
    app.update();
    assert!(app.world().resource::<Front>().retired);
}

#[test]
fn only_a_player_who_asks_reaches_the_clipboard() {
    // There is none here. A run that wants it fails, and the test leaves the real one alone.
    for (run, ask, copied) in [
        (Run::Player("/nowhere".into()), true, Some(false)), (Run::Player("/nowhere".into()), false, None),
        (Run::Scenario(1), true, Some(true)), (Run::Screenshot(1), true, Some(true)), (Run::Film(1), true, Some(true)), (Run::Benchmark(1), true, Some(true)),
    ] {
        let mut app = menu_app(run, Screen::Title);
        app.init_resource::<DiagnosticsStore>().init_resource::<Pad>().init_resource::<Diary>().add_systems(Update, write_report.pipe(copy_report));
        send(&mut app, Do::Report);
        assert_eq!(app.world().resource::<Front>().copied, None);
        app.world_mut().resource_mut::<Front>().sheet = Sheet::About;
        app.update();
        if ask { send(&mut app, Do::Report); }
        assert_eq!(app.world().resource::<Front>().copied, copied);
    }
}

#[test]
fn a_report_tells_what_failed_but_not_whose_or_where() {
    use bevy::ecs::system::RunSystemOnce;
    scratch(|dir| {
        let (writer, profile) = crate::profiles::create(dir, "Marlow Quill", Level::Normal, &Career::new(1)).unwrap();
        let mut app = menu_app(Run::Player(dir.into()), Screen::Docked);
        app.init_resource::<DiagnosticsStore>().init_resource::<Pad>().init_resource::<Diary>().init_resource::<crate::play::clock::Clock>()
            .add_systems(Update, diary::keep.after(act));
        // A folder where the checkpoint belongs makes every save fail.
        std::fs::remove_file(writer.dir.join("career.json")).unwrap();
        std::fs::create_dir(writer.dir.join("career.json")).unwrap();
        let id = format!("{:016x}", profile.id);
        let mut front = app.world_mut().resource_mut::<Front>();
        (front.pilots.writer, front.pilots.active) = (Some(writer), Some(profile));
        send(&mut app, Do::Order(Order::Buy(crate::market::GoodId::Flour, 1)));
        assert_eq!(app.world().resource::<Front>().sheet, Sheet::Failed(Pending::Stay));
        assert!(app.world().resource::<Front>().troubles.is_empty());
        app.world_mut().resource_mut::<Front>().sheet = Sheet::About;
        assert_eq!(app.world_mut().run_system_once(write_report).unwrap(), None);
        app.world_mut().write_message(Do::Report);
        let text = app.world_mut().run_system_once(write_report).unwrap().unwrap();
        assert!(text.contains("\nMode: career, ") && text.contains("could not save: ") && text.contains("\nBefore: 0 s ago, at the station, system 0\n"), "{text}");
        assert!(text.len() < 4096);
        for secret in ["Marlow", "Quill", &id, "career.json", "/Users", "Library", dir.to_str().unwrap(), &std::env::var("USER").unwrap_or("Library".into())] {
            assert!(!text.contains(secret), "{secret} in {text}");
        }
    });
}

#[test]
fn existing_career_requires_confirmation_before_lessons() {
    let mut app = menu_app(Run::Scenario(37), Screen::Title);
    app.world_mut().resource_mut::<Front>().has_save = true;
    app.world_mut().write_message(Do::Lessons);
    app.update();
    assert_eq!(app.world().resource::<Front>().sheet, Sheet::NewPilot(Start::Lessons));
    assert_eq!(app.world().resource::<Life>().0.seed, 1);
}

#[test]
fn failed_write_keeps_the_last_successful_day() {
    // A regular file in place of the directory makes creation fail even for a privileged test.
    scratch(|dir| {
        let path = dir.join("not-a-folder");
        std::fs::File::create_new(&path).unwrap();
        let mut front = Front { saved_day: Some(1.0), ..default() };
        let mut life = Life(Career::new(1));
        life.0.day = 2.0;
        assert!(!checkpoint(&life, &mut front, &Run::Player(path), Pending::Stay));
        assert_eq!(front.saved_day, Some(1.0));
    });
}

use crate::career::scratch;

fn send(app: &mut App, what: Do) {
    app.world_mut().write_message(what);
    app.update();
}

#[test]
fn compatibility_new_pilots_only_save_at_the_first_berth() {
    use bevy::ecs::system::RunSystemOnce;
    for (request, start, screen) in [(Do::Begin, Start::Docked, Screen::Docked), (Do::Lessons, Start::Lessons, Screen::Flight)] {
        scratch(|dir| {
            Career::new(73).save(dir).unwrap();
            let bytes = || std::fs::read(dir.join("career.json")).unwrap();
            let old = bytes();
            let mut app = menu_app(Run::Player(dir.into()), Screen::Title);
            app.world_mut().run_system_once(pilots::startup).unwrap();
            app.world_mut().write_message(request);
            send(&mut app, Do::StartPilot);
            assert_eq!(app.world().resource::<Front>().sheet, Sheet::NewPilot(start));
            send(&mut app, Do::Close);
            send(&mut app, Do::StartPilot);
            assert_eq!(bytes(), old);
            assert_eq!(app.world().resource::<Life>().0.seed, 1);
            send(&mut app, request);
            send(&mut app, Do::StartPilot);
            assert!(matches!(app.world().resource::<NextState<Screen>>(), NextState::Pending(s) if *s == screen));
            assert_eq!(app.world().resource::<Tutor>().step.is_some(), start == Start::Lessons);
            assert_eq!(bytes(), old);
            // Even an early return from the first lesson must pass through the same checkpoint.
            app.world_mut().run_system_once(dock).unwrap();
            assert_eq!(bytes(), old);
            let book = crate::profiles::catalog(dir, Level::Normal).unwrap();
            assert_eq!(book.entries.len(), 2);
            assert_eq!(Career::load(&app.world().resource::<Front>().pilots.writer.as_ref().unwrap().dir).unwrap().seed, 1984);
            assert_eq!(app.world().resource::<Front>().sheet, Sheet::None);
        });
    }
}

fn title_with_pilot(dir: &std::path::Path) -> App {
    use bevy::ecs::system::RunSystemOnce;
    let mut app = menu_app(Run::Player(dir.into()), Screen::Title);
    app.world_mut().run_system_once(pilots::startup).unwrap();
    app
}

#[test]
fn compatibility_training_cannot_save_even_after_berthing() {
    use bevy::ecs::system::RunSystemOnce;
    scratch(|dir| {
        let (w, p) = crate::profiles::create(dir, "First", Level::Hard, &Career::new(73)).unwrap();
        let path = w.dir.join("career.json");
        let before = std::fs::read(&path).unwrap();
        drop(w);
        let mut app = title_with_pilot(dir);
        send(&mut app, Do::Lessons);
        send(&mut app, Do::Train);
        assert!(app.world().resource::<Tutor>().step.is_some());
        app.insert_resource(State::new(Screen::Docked));
        app.world_mut().run_system_once(dock).unwrap();
        for action in [Do::Order(Order::Buy(crate::market::GoodId::Flour, 1)), Do::Set(Set::Level(Level::Easy)), Do::Duplicate, Do::Open(Sheet::Quit), Do::Quit] {
            send(&mut app, action);
        }
        assert!(app.should_exit().is_some());
        assert_eq!(app.world().resource::<Life>().0.ship.loaded(), 1);
        let front = app.world().resource::<Front>();
        assert!(front.pilots.training && front.pilots.writer.is_none() && front.saved_day.is_none() && !front.has_save);
        assert_eq!(Settings::load(dir).level, Level::Normal);
        let list = crate::profiles::catalog(dir, Level::Normal).unwrap();
        assert_eq!(list.entries.len(), 1);
        assert_eq!(list.first(), Some(p.id));
        assert_eq!(std::fs::read(path).unwrap(), before);
    });
}

#[test]
fn compatibility_continue_locks_one_pilot_and_duplicates_only_while_docked() {
    use crate::profiles;
    scratch(|dir| {
        let (writer, p) = profiles::create(dir, "First", Level::Hard, &Career::new(73)).unwrap();
        let mut app = title_with_pilot(dir);
        send(&mut app, Do::Continue);
        assert!(app.world().resource::<Front>().pilots.message.is_some());
        assert_eq!(app.world().resource::<Life>().0.seed, 1);
        drop(writer);
        send(&mut app, Do::Continue);
        assert_eq!(app.world().resource::<Life>().0.seed, 73);
        assert_eq!(app.world().resource::<Settings>().level, Level::Hard);
        send(&mut app, Do::Set(Set::Music(3)));
        assert_eq!(Settings::load(dir).level, Level::Normal);
        assert_eq!(Settings::load(dir).music_volume, 3);
        send(&mut app, Do::Duplicate);
        assert_eq!(profiles::catalog(dir, Level::Normal).unwrap().entries.len(), 1);
        app.insert_resource(State::new(Screen::Docked));
        send(&mut app, Do::Duplicate);
        let book = profiles::catalog(dir, Level::Normal).unwrap();
        assert_eq!(book.first(), Some(p.id));
        let copy = book.entries[1].profile.id;
        send(&mut app, Do::Order(Order::Buy(crate::market::GoodId::Flour, 1)));
        send(&mut app, Do::Set(Set::Level(Level::Easy)));
        assert!(profiles::resume(dir, p.id).is_err());
        app.insert_resource(State::new(Screen::Over));
        app.world_mut().resource_mut::<Life>().0.credits = 0;
        send(&mut app, Do::Continue);
        assert!(app.world().resource::<Life>().0.credits > 0);
        send(&mut app, Do::ToTitle);
        assert_eq!(Settings::load(dir).level, Level::Easy);
        let (_, original, c) = profiles::resume(dir, p.id).unwrap();
        assert_eq!((original.level, c.ship.loaded()), (Level::Easy, 1));
        let (_, other, c) = profiles::resume(dir, copy).unwrap();
        assert_eq!((other.level, c.ship.loaded()), (Level::Hard, 0));
        let mut app = title_with_pilot(dir);
        send(&mut app, Do::Open(Sheet::Careers));
        // Select the copy even if two resumes landed on the same clock tick.
        if profiles::catalog(dir, Level::Easy).unwrap().first() != Some(copy) { send(&mut app, Do::Browse(true)); }
        send(&mut app, Do::Open(Sheet::Delete));
        send(&mut app, Do::Delete);
        assert!(profiles::resume(dir, copy).is_err());
        assert!(profiles::resume(dir, p.id).is_ok());
    });
}

#[test]
fn compatibility_manage_a_damaged_pilot_and_protect_the_archive() {
    use crate::profiles;
    scratch(|dir| {
        let (mut w, p) = profiles::create(dir, "Active", Level::Normal, &Career::new(73)).unwrap();
        let path = w.dir.join("career.json");
        let mut app = title_with_pilot(dir);
        send(&mut app, Do::Open(Sheet::Careers));
        send(&mut app, Do::Open(Sheet::Recover));
        assert_eq!(app.world().resource::<Front>().sheet, Sheet::Careers);
        w.save(&Career::new(22), false).unwrap();
        drop(w);
        std::fs::write(&path, "partial").unwrap();
        send(&mut app, Do::Close);
        send(&mut app, Do::Open(Sheet::Careers));
        send(&mut app, Do::Open(Sheet::Recover));
        send(&mut app, Do::Close);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "partial");
        send(&mut app, Do::Open(Sheet::Recover));
        send(&mut app, Do::Recover);
        assert!(app.world().resource::<Front>().has_save);
        send(&mut app, Do::Open(Sheet::Rename));
        use bevy::input::{ButtonState, keyboard::{Key, KeyboardInput}};
        app.add_message::<KeyboardInput>().add_systems(PreUpdate, pilots::type_name);
        for (key_code, text) in std::iter::repeat_n((KeyCode::Backspace, ""), 6).chain([(KeyCode::KeyZ, "Zoë")]) {
            app.world_mut().write_message(KeyboardInput {
                key_code, logical_key: Key::Character(text.into()), state: ButtonState::Pressed,
                text: Some(text.into()), repeat: false, window: Entity::PLACEHOLDER,
            });
        }
        send(&mut app, Do::Rename);
        app.world_mut().write_message(Do::Open(Sheet::Delete));
        send(&mut app, Do::Delete);
        assert_eq!(app.world().resource::<Front>().sheet, Sheet::Delete);
        send(&mut app, Do::Close);
        let (w, updated, c) = profiles::resume(dir, p.id).unwrap();
        assert_eq!(updated.name, "Zoë");
        assert_eq!(c.seed, 73);
        w.retire().unwrap();
        drop(w);
        send(&mut app, Do::Close);
        send(&mut app, Do::Open(Sheet::Careers));
        for action in [Do::Open(Sheet::Rename), Do::Open(Sheet::Delete), Do::Open(Sheet::Recover), Do::Continue, Do::Duplicate] {
            send(&mut app, action);
            assert_eq!(app.world().resource::<Front>().sheet, Sheet::Careers);
        }
        let book = profiles::catalog(dir, Level::Normal).unwrap();
        assert_eq!(book.entries.len(), 1);
        assert_eq!(book.entries[0].status, profiles::Status::Retired);
        assert!(!book.entries[0].stats.is_empty());
    });
}

#[test]
fn retry_after_a_write_error_does_not_buy_twice() {
    scratch(|dir| {
        Career::new(1).save(dir).unwrap();
        let writer = crate::career::store::Writer::open(dir).unwrap();
        let part = dir.join("career.json.part");
        std::fs::create_dir(&part).unwrap();
        let mut app = menu_app(Run::Player(dir.into()), Screen::Docked);
        app.world_mut().resource_mut::<Front>().pilots.writer = Some(writer);
        send(&mut app, Do::Order(Order::Buy(crate::market::GoodId::Flour, 1)));
        assert_eq!(app.world().resource::<Front>().sheet, Sheet::Failed(Pending::Stay));
        for what in [Do::Close, Do::ToTitle, Do::Order(Order::Buy(crate::market::GoodId::Flour, 1)), Do::Open(Sheet::Quit), Do::Quit, Do::Launch] {
            send(&mut app, what);
        }
        assert!(app.should_exit().is_none());
        assert!(matches!(app.world().resource::<NextState<Screen>>(), NextState::Unchanged));
        assert_eq!(Career::load(dir).unwrap().ship.loaded(), 0);
        std::fs::remove_dir(part).unwrap();
        send(&mut app, Do::Retry);
        assert_eq!(Career::load(dir).unwrap().ship.loaded(), 1);
        assert_eq!(app.world().resource::<Front>().sheet, Sheet::None);
    });
}

#[test]
fn failed_rename_blocks_launch_and_quit_until_retry_or_explicit_discard() {
    for pending in [Pending::Launch, Pending::Quit, Pending::Stay] {
        scratch(|dir| {
            let path = dir.join("career.json");
            std::fs::create_dir(&path).unwrap();
            let mut app = menu_app(Run::Player(dir.into()), Screen::Docked);
            app.world_mut().resource_mut::<Front>().pilots.writer = Some(crate::career::store::Writer::open(dir).unwrap());
            let action = match pending {
                Pending::Launch => Do::Launch,
                Pending::Quit => {
                    send(&mut app, Do::Open(Sheet::Quit));
                    Do::Quit
                }
                _ => Do::Order(Order::Buy(crate::market::GoodId::Flour, 1)),
            };
            send(&mut app, action);
            assert!(path.is_dir());
            assert_eq!(app.world().resource::<Front>().sheet, Sheet::Failed(pending));
            assert!(app.world().resource::<Front>().saved_day.is_none());
            assert!(app.should_exit().is_none());
            assert!(matches!(app.world().resource::<NextState<Screen>>(), NextState::Unchanged));
            if pending == Pending::Stay {
                send(&mut app, Do::QuitUnsaved);
                assert!(app.should_exit().is_some() && path.is_dir());
            } else {
                std::fs::remove_dir(path).unwrap();
                send(&mut app, Do::Retry);
                assert!(Career::load(dir).is_ok());
                assert_eq!(app.should_exit().is_some(), pending == Pending::Quit);
                assert_eq!(matches!(app.world().resource::<NextState<Screen>>(), NextState::Pending(Screen::Flight)), pending == Pending::Launch);
            }
        });
    }
}

#[test]
fn retirement_needs_a_successful_rename() {
    scratch(|dir| {
        let last = dir.join("career.last.json");
        let mut app = menu_app(Run::Player(dir.into()), Screen::Docked);
        app.world_mut().resource_mut::<Life>().0.record.profit = 500_000;
        app.world().resource::<Life>().0.save(dir).unwrap();
        app.world_mut().resource_mut::<Front>().pilots.writer = Some(crate::career::store::Writer::open(dir).unwrap());
        std::fs::create_dir(&last).unwrap();
        app.world_mut().resource_mut::<Front>().has_save = true;
        for cancel in [true, false] {
            send(&mut app, Do::Open(Sheet::Retire));
            send(&mut app, Do::Retire);
            let front = app.world().resource::<Front>();
            assert!(front.has_save && !front.retired);
            assert_eq!(front.sheet, Sheet::Failed(Pending::Retire));
            assert!(Career::load(dir).is_ok());
            if cancel {
                send(&mut app, Do::Close);
            }
        }
        std::fs::remove_dir(&last).unwrap();
        send(&mut app, Do::Retry);
        let front = app.world().resource::<Front>();
        assert!(front.retired && !front.has_save);
        assert!(last.is_file() && Career::load(dir).is_err());
        assert!(matches!(app.world().resource::<NextState<Screen>>(), NextState::Pending(Screen::Over)));
    });
}

#[test]
fn credits_are_grouped_in_thousands() {
    assert_eq!([0, 999, 1_000, 1_234_567, -4_200].map(credits), ["0", "999", "1 000", "1 234 567", "-4 200"]);
}

#[test]
fn launch_closes_the_station_to_further_orders_in_the_same_frame() {
    let mut app = menu_app(Run::Scenario(1), Screen::Docked);
    let buy = Do::Order(Order::Buy(crate::market::GoodId::Flour, 1));
    for action in [buy, Do::Launch, buy] { app.world_mut().write_message(action); }
    app.update();
    assert_eq!(app.world().resource::<Life>().0.ship.loaded(), 1);
    assert_eq!(app.world().resource::<Messages<Deed>>().len(), 1);
    assert!(matches!(*app.world().resource::<NextState<Screen>>(), NextState::Pending(Screen::Flight)));
    app.update();
    assert_eq!(app.world().resource::<Life>().0.ship.loaded(), 1);
}

#[test]
fn the_title_cannot_queue_a_purchase_for_the_first_station_frame() {
    let mut app = menu_app(Run::Scenario(1), Screen::Title);
    app.world_mut().write_message(Do::Begin);
    app.world_mut().write_message(Do::Order(Order::Buy(crate::market::GoodId::Flour, 1)));
    app.update();
    assert!(matches!(*app.world().resource::<NextState<Screen>>(), NextState::Pending(Screen::Docked)));
    app.insert_resource(State::new(Screen::Docked));
    app.update();
    assert_eq!(app.world().resource::<Life>().0.ship.loaded(), 0);
}

#[test]
fn a_partial_purchase_names_the_count_and_emits_only_completed_deeds() {
    let mut app = menu_app(Run::Scenario(1), Screen::Docked);
    app.world_mut().resource_mut::<Life>().0.ship.hold[0] = 14;
    send(&mut app, Do::Order(Order::Buy(crate::market::GoodId::Flour, 5)));
    let w = app.world();
    assert_eq!(w.resource::<Life>().0.ship.hold[1], 2);
    assert_eq!(w.resource::<Messages<Deed>>().len(), 2);
    assert!(w.resource::<Messages<Note>>().iter_current_update_messages().any(|n| n.0 == "Bought 2 of 5. The hold is full."));
}

#[test]
fn navigation_workload() {
    let mut app = menu_app(Run::Scenario(1), Screen::Docked);
    app.init_resource::<Pad>().init_resource::<crate::dev::Dev>()
        .insert_resource(Glyphs { blips: std::array::from_fn(|_| default()), me: default() })
        .add_systems(Update, redraw.after(act))
        .add_systems(PostUpdate, crate::mac::name_buttons);
    let buttons = |app: &mut App| {
        let w = app.world_mut();
        w.query::<(Entity, &Act)>().iter(w).map(|(e, a)| (e, a.0)).collect::<Vec<_>>()
    };
    app.update();
    let launch = buttons(&mut app).into_iter().find(|b| b.1 == Do::Launch).unwrap().0;
    for chart in [false, true] {
        if chart {
            send(&mut app, Do::Open(Sheet::Chart));
            send(&mut app, Do::Zoom);
        }
        let first = buttons(&mut app);
        let before = app.world().entities().count_spawned();
        let start = std::time::Instant::now();
        for n in 1..=24 {
            send(&mut app, if chart { Do::Pick(n) } else { Do::Desk(if n % 2 == 0 { Desk::Market } else { Desk::Yard }) });
        }
        let elapsed = start.elapsed();
        let after = buttons(&mut app);
        let retained = first.iter().filter(|b| after.contains(b)).count();
        eprintln!("chart={chart} 24 changes {elapsed:?} entities {before} -> {} retained {retained}/{}", app.world().entities().count_spawned(), first.len());
        if chart {
            assert_eq!(first.iter().filter(|b| matches!(b.1, Do::Pick(_))).count(), crate::career::SYSTEMS);
            for (e, action) in &first {
                if let Do::Pick(i) = *action {
                    let label = app.world().get::<bevy::a11y::AccessibilityNode>(*e).unwrap().label();
                    assert_eq!(label, Some(app.world().resource::<Drift>().0.systems[i].name.as_str()));
                }
            }
        } else {
            assert_eq!(before, app.world().entities().count_spawned());
        }
        for button in &first {
            if matches!(button.1, Do::Launch | Do::Desk(_) | Do::Pick(_)) { assert!(after.contains(button)); }
        }
    }
    send(&mut app, Do::Close);
    assert!(app.world().get::<Act>(launch).is_some());
    assert!(!buttons(&mut app).iter().any(|b| matches!(b.1, Do::Pick(_))));
    send(&mut app, Do::Order(Order::Buy(crate::market::GoodId::Flour, 1)));
    assert!(app.world().get::<Act>(launch).is_some());
    assert_eq!(app.world().resource::<Front>().orders, 1);
    let world = app.world_mut();
    let balance = credits(world.resource::<Life>().0.credits);
    assert!(world.query::<&Text>().iter(world).any(|t| t.0 == balance));
}

#[test]
fn trimming_fonts_keeps_hidden_text_and_releases_superseded_pages() {
    use bevy::text::{FontAtlas, FontAtlasKey, FontAtlasSet, GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};
    let mut images = Assets::<Image>::default();
    let mut fonts = FontAtlasSet::default();
    let mut pages: Vec<_> = (0..33).map(|_| FontAtlas::new(&mut images, UVec2::splat(512), default())).collect();
    let texture = pages[1].texture.id();
    let key = |id| FontAtlasKey { id, index: 0, font_size_bits: 16f32.to_bits(), variations_hash: 0, hinting: default(), font_smoothing: default() };
    fonts.insert(key(2), pages.split_off(2));
    fonts.insert(key(1), pages);
    let mut app = App::new();
    app.insert_resource(fonts).insert_resource(images).add_systems(Last, trim_fonts);
    let glyph = PositionedGlyph {
        position: Vec2::ZERO, section_index: 0, line_index: 0,
        atlas_info: GlyphAtlasInfo { texture, rect: default(), offset: Vec2::ZERO, is_alpha_mask: true },
    };
    app.world_mut().spawn((Visibility::Hidden, TextLayoutInfo { glyphs: vec![glyph], ..default() }));
    app.update();
    let fonts = app.world().resource::<FontAtlasSet>();
    assert_eq!(fonts.len(), 1);
    assert_eq!(fonts[&key(1)].len(), 1);
    assert_eq!(fonts[&key(1)][0].texture.id(), texture);
}
