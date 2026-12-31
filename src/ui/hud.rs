//! Flight instruments, radar and notes.

use super::*;

/// In flight the messages stand above the ship, clear of its engines.
pub(super) fn notes_column(p: &mut ChildSpawnerCommands, flying: bool) {
    let (top, bottom) = if flying { (px(114), Val::Auto) } else { (Val::Auto, px(26)) };
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, top, bottom, width: percent(100), align_items: AlignItems::Center, ..col(3.0) })).with_children(|p| {
        for i in 0..3 {
            p.spawn((text("", bold(17.0), PAPER), LogLine(i), TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
        }
    });
}

pub(super) fn hud(p: &mut ChildSpawnerCommands, lesson: bool, glyphs: &Glyphs) {
    let gauge = |p: &mut ChildSpawnerCommands, label: &str, bar: Bar, tint: Color| {
        p.spawn(row(10.0)).with_children(|p| {
            p.spawn(Node { width: px(62), ..default() }).with_child(text(label, body(14.0), MUTED));
            p.spawn((Node { width: px(190), height: px(7), ..default() }, BackgroundColor(Color::srgba(0.5, 0.55, 0.65, 0.20))))
                .with_child((bar, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(tint)));
        });
    };
    let corner = |left: bool| Node {
        position_type: PositionType::Absolute,
        bottom: px(26),
        left: if left { px(30) } else { Val::Auto },
        right: if left { Val::Auto } else { px(30) },
        padding: pad(18.0, 14.0),
        ..col(8.0)
    };
    p.spawn((Pickable::IGNORE, panel(corner(true)))).with_children(|p| {
        // The worst stands closest to the bars and stays there while others come and go above it.
        p.spawn(Node { position_type: PositionType::Absolute, left: px(18), bottom: percent(100), padding: UiRect::bottom(px(10)), flex_direction: FlexDirection::ColumnReverse, row_gap: px(2), ..default() }).with_children(|p| {
            for i in 0..Warning::MOST {
                p.spawn((text("", bold(18.0), RED), WarnLine(i), TextLayout::no_wrap(), TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
            }
        });
        gauge(p, "Shield", Bar::Shield, TEAL);
        gauge(p, "Hull", Bar::Hull, PAPER);
        gauge(p, "Heat", Bar::Heat, AMBER);
    });
    p.spawn((Pickable::IGNORE, panel(corner(false)))).with_children(|p| {
        p.spawn(Node { align_items: AlignItems::Baseline, ..row(8.0) }).with_children(|p| {
            p.spawn((text("0", head(40.0), PAPER), Live::Speed));
            p.spawn(text("m/s", body(14.0), MUTED));
        });
        gauge(p, "Throttle", Bar::Throttle, AMBER);
        gauge(p, "Fuel", Bar::Fuel, TEAL);
    });
    disc(p, glyphs);
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: px(34), top: px(24), align_items: AlignItems::FlexEnd, ..col(8.0) })).with_children(|p| {
        for (line, size, tint) in [(Live::Purse, 16.0, PAPER), (Live::Duty, 15.0, AMBER)] {
            p.spawn((text("", bold(size), tint), line, TextLayout::justify(Justify::Right), TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
        }
    });
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, top: px(22), width: percent(100), align_items: AlignItems::Center, ..col(4.0) })).with_children(|p| {
        p.spawn((text("", head(28.0), PAPER), Live::Course, TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
        p.spawn((text("", bold(15.0), PAPER), Live::Leg, TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
        p.spawn((text("", bold(18.0), AMBER), Live::Berth, TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
    });
    if lesson {
        p.spawn((Pickable::IGNORE, panel(Node { position_type: PositionType::Absolute, left: px(30), top: px(28), width: px(400), padding: pad(22.0, 18.0), ..col(8.0) }))).with_children(|p| {
            p.spawn((text("", bold(18.0), AMBER), Live::LessonTitle));
            p.spawn((text("", body(16.0), PAPER), Live::LessonText));
            p.spawn((text("", bold(16.0), TEAL), Live::LessonKeys));
            p.spawn((Node { width: percent(100), height: px(3), ..default() }, BackgroundColor(INK_3))).with_child((Bar::Lesson, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(TEAL)));
            p.spawn(text("K on the keyboard ends the lessons", body(13.0), MUTED));
        });
    }
    // Crosshair: four ticks around an open middle.
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: percent(50), top: percent(50), ..default() })).with_children(|p| {
        for (x, y, w, h) in [(-22.0, -1.0, 11.0, 2.0), (11.0, -1.0, 11.0, 2.0), (-1.0, 11.0, 2.0, 11.0), (-1.0, -18.0, 2.0, 7.0)] {
            p.spawn((Node { position_type: PositionType::Absolute, left: px(x), top: px(y), width: px(w), height: px(h), ..default() }, BackgroundColor(PAPER.with_alpha(0.85))));
        }
    });
    let spot = |size: f32, round: bool, tint: Color, line: f32| {
        (
            Pickable::IGNORE,
            Visibility::Hidden,
            Node { position_type: PositionType::Absolute, width: px(size), height: px(size), border: UiRect::all(px(line)), border_radius: if round { BorderRadius::MAX } else { BorderRadius::all(px(2)) }, ..default() },
            BorderColor::all(tint),
        )
    };
    p.spawn((Mark::Stick, spot(9.0, true, AMBER, 2.0)));
    p.spawn((Mark::Lead, spot(18.0, true, AMBER, 2.0)));
    p.spawn((Mark::Station, spot(16.0, false, TEAL, 2.0), UiTransform::from_rotation(Rot2::degrees(45.0))));
    for i in 0..8 {
        p.spawn((Mark::Crate(i), spot(10.0, false, AMBER, 2.0), UiTransform::from_rotation(Rot2::degrees(45.0))));
        // Threats sit on a ring around the crosshair, pointing at whoever is out there.
        p.spawn((Mark::Threat(i), Pickable::IGNORE, Visibility::Hidden, Node { position_type: PositionType::Absolute, width: px(26), height: px(5), border_radius: BorderRadius::all(px(2)), ..default() }, UiTransform::default(), BackgroundColor(RED)));
    }
    p.spawn((Mark::Target, spot(64.0, false, RED, 1.5))).with_child((
        Pickable::IGNORE,
        Node { position_type: PositionType::Absolute, left: percent(100), top: px(-2), margin: UiRect::left(px(10)), width: px(170), ..col(4.0) },
        children![
            (text("", bold(15.0), PAPER), Live::TargetName),
            (Node { width: px(110), height: px(4), ..default() }, BackgroundColor(INK_3), children![(Bar::TargetShield, Node { height: percent(100), ..default() }, BackgroundColor(TEAL))]),
            (Node { width: px(110), height: px(4), ..default() }, BackgroundColor(INK_3), children![(Bar::TargetHull, Node { height: percent(100), ..default() }, BackgroundColor(PAPER))]),
        ],
    ));
    notes_column(p, true);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn live_text(
    mut texts: Query<(&mut Text, &Live)>,
    life: Res<Life>,
    drift: Res<Drift>,
    course: Res<Course>,
    traffic: Res<Traffic>,
    tutor: Res<Tutor>,
    target: Res<Target>,
    hands: Res<Hands>,
    pad: Res<Pad>,
    player: Query<(&Transform, &Motion), With<Player>>,
    ships: Query<(&Transform, &Side, Option<&Quarry>)>,
    picture: Option<Res<crate::picture::Picture>>,
    stats: Res<DiagnosticsStore>,
) {
    if texts.is_empty() {
        return;
    }
    let me = player.single().ok();
    let rate = stats.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.average()).unwrap_or(0.0);
    for (mut text, live) in &mut texts {
        let now = match live {
            Live::Speed => me.map_or(String::new(), |(_, m)| format!("{:.0}", m.velocity.length())),
            Live::Purse => format!("{} credits\n{}\nHold {} of {}", credits(life.0.credits), life.0.rank(), life.0.ship.loaded(), life.0.ship.space()),
            Live::Duty => life.0.jobs.iter().map(|j| j.status(&drift.0, life.0.system)).collect::<Vec<_>>().join("\n"),
            Live::Course => match (course.leap, course.to) {
                (Leap::Charging(t), Some(to)) => format!("Jumping to {} in {:.0}", drift.0.systems[to].name, (4.0 - t).ceil()),
                (Leap::Tunnel(..), _) => String::new(),
                (_, Some(to)) => {
                    let goal = course.goal.unwrap_or(to);
                    let far = if goal == to { format!(", {:.1} ly", drift.0.distance(life.0.system, to)) } else { String::new() };
                    format!("{}, {}{far}", drift.0.systems[goal].name, course.jumps())
                }
                _ => String::new(),
            },
            Live::Leg => match (course.leap, course.to) {
                (Leap::Idle, Some(to)) if course.goal.is_some_and(|g| g != to) => format!("Next stop {}, {:.1} ly", drift.0.systems[to].name, drift.0.distance(life.0.system, to)),
                _ => String::new(),
            },
            Live::Berth => match hands.hired {
                _ if let Check::Hailed { left, .. } = traffic.check => format!("Stop and hold still. {} cuts the engines. {:.0}", if pad.flying { "Circle" } else { "X" }, left.ceil()),
                _ if let Check::Aboard { left, .. } = traffic.check => format!("Wardens aboard. Hold still. {:.0}", left.ceil()),
                _ if traffic.law.wanted() => "Wanted. To berth here is to give yourself up.".into(),
                true => format!("Berthing pilot flying. {} to take over.", if pad.flying { "Triangle" } else { "B" }),
                _ => match me.map_or(Berth::Away, |(_, m)| traffic.lane(false, m.velocity)) {
                    Berth::TooFast => "Too fast. Below 45.".into(),
                    Berth::Crooked => "Nose towards the station.".into(),
                    Berth::Lane => "In the lane.".into(),
                    _ => String::new(),
                },
            },
            Live::TargetName => match (target.0.and_then(|t| ships.get(t).ok()), me) {
                (Some((t, side, mark)), Some((m, _))) => {
                    let name = if *side == Side::Raider && tutor.step == Some(4) { "Practice drone" } else if let Some(mark) = mark { &mark.name } else { side.name(&life.0.known) };
                    let watching = side.visitor().and_then(|k| traffic.insight(life.0.known[k.slot()])).map_or(String::new(), |t| format!("\nWatching, {:.0}%", t * 100.0));
                    format!("{name}\n{:.0} m{watching}", t.translation.distance(m.translation))
                }
                _ => String::new(),
            },
            Live::LessonTitle => tutor.lesson().map_or(String::new(), |(i, l)| format!("{} of {}  {}", i + 1, LESSONS.len(), l.title)),
            Live::LessonText => tutor.lesson().map_or(String::new(), |(_, l)| l.text.into()),
            Live::LessonKeys => tutor.lesson().map_or(String::new(), |(_, l)| if pad.flying { l.pad } else { l.keys }.into()),
            Live::Rate => format!("{rate:.0} pictures a second"),
            Live::Picture => picture.as_ref().map_or(String::new(), |p| format!("Now drawing {}, {rate:.0} pictures a second.", p.describe())),
        };
        if text.0 != now {
            text.0 = now;
        }
    }
}

pub(super) fn bars(mut bars: Query<(&mut Node, &mut BackgroundColor, &Bar)>, life: Res<Life>, hands: Res<Hands>, tutor: Res<Tutor>, target: Res<Target>, player: Query<&Ship, With<Player>>, ships: Query<(&Ship, &Side)>) {
    let me = player.single().ok();
    // Of a stranger, not even that much can be told.
    let them = target.0.and_then(|t| ships.get(t).ok()).filter(|(_, side)| side.visitor().is_none_or(|k| life.0.known[k.slot()] > 0)).map(|t| t.0);
    for (mut node, mut tint, bar) in &mut bars {
        let hull = |s: &Ship| s.hull_share();
        let shield = |s: &Ship| s.shield_share();
        let v = match bar {
            Bar::Hull => me.map_or(0.0, hull),
            Bar::Shield => me.map_or(0.0, shield),
            Bar::Heat => me.map_or(0.0, |s| s.heat()),
            Bar::Throttle => hands.throttle,
            Bar::Fuel => life.0.ship.fuel / life.0.ship.range(),
            Bar::TargetHull => them.map_or(0.0, hull),
            Bar::TargetShield => them.map_or(0.0, shield),
            Bar::Lesson => tutor.done,
        };
        node.width = percent(v.clamp(0.0, 1.0) * 100.0);
        match bar {
            Bar::Hull => tint.0 = if v < FAILING { RED } else { PAPER },
            Bar::Heat => tint.0 = if me.is_some_and(|s| s.jammed()) { RED } else { AMBER },
            _ => {}
        }
    }
}

/// Says in words what the bars only hint at.
pub(super) fn alert(life: Res<Life>, drift: Res<Drift>, course: Res<Course>, player: Query<&Ship, With<Player>>, mut lines: Query<(&mut Text, &mut TextColor, &WarnLine)>) {
    if lines.is_empty() {
        return;
    }
    let now = player.single().map_or(vec![], |s| warnings(&gauges(s, &life.0, &drift.0, &course)));
    for (mut text, mut tint, line) in &mut lines {
        let what = now.get(line.0);
        let words = what.map_or(String::new(), |w| w.text());
        if text.0 != words {
            text.0 = words;
        }
        tint.set_if_neq(TextColor(match what {
            Some(Warning::ShieldCharging) => TEAL,
            Some(Warning::LowFuel) => AMBER,
            _ => RED,
        }));
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn marks(
    camera: Single<(&Camera, &Transform), With<MainCamera>>,
    hands: Res<Hands>,
    target: Res<Target>,
    traffic: Res<Traffic>,
    player: Query<(&Transform, &Motion), With<Player>>,
    ships: Query<(Entity, &Transform, &Motion, &Side), With<Ship>>,
    pods: Query<&Transform, With<Pod>>,
    mut marks: Query<(&Mark, &mut Node, &mut Visibility, &mut UiTransform, &mut BorderColor)>,
    mut threats: Query<&mut BackgroundColor, With<Mark>>,
) {
    let _ = &mut threats;
    let Ok((me, motion)) = player.single() else { return };
    let (camera, eye) = *camera;
    let Some(size) = camera.logical_viewport_size() else { return };
    let eye_global = GlobalTransform::from(*eye);
    let project = |at: Vec3| {
        let ahead = (at - eye.translation).dot(*eye.forward()) > 0.0;
        camera.world_to_viewport(&eye_global, at).ok().filter(|p| ahead && p.x > 0.0 && p.y > 0.0 && p.x < size.x && p.y < size.y)
    };
    // Direction on screen towards something that may be behind.
    let bearing = |at: Vec3| {
        let v = eye.rotation.inverse() * (at - eye.translation);
        Vec2::new(v.x, -v.y).normalize_or(Vec2::Y)
    };
    let quarrel = traffic.quarrel();
    let hostile = |s: &Side| enemies(*s, Side::Player, quarrel);
    let mut foes: Vec<_> = ships.iter().filter(|(_, _, _, s)| hostile(s)).map(|(_, t, ..)| t.translation).collect();
    foes.sort_by(|a, b| a.distance(me.translation).total_cmp(&b.distance(me.translation)));
    let crates: Vec<Vec3> = pods.iter().map(|t| t.translation).filter(|t| t.distance(me.translation) < radar::CRATES).take(8).collect();
    let chosen = target.0.and_then(|t| ships.get(t).ok());

    for (mark, mut node, mut seen, mut turn, mut border) in &mut marks {
        let half = |n: &Node| match n.width { Val::Px(w) => w / 2.0, _ => 0.0 };
        let spot = match mark {
            Mark::Stick => (hands.stick.length() > 0.03).then(|| size / 2.0 + hands.stick * 120.0),
            Mark::Target => chosen.and_then(|(_, t, _, side)| {
                *border = BorderColor::all(if hostile(side) { RED } else if side.visitor().is_some() { PAPER } else { TEAL });
                let near = (3200.0 / t.translation.distance(me.translation).max(1.0) * 6.0).clamp(34.0, 190.0);
                node.width = px(near);
                node.height = px(near);
                project(t.translation)
            }),
            Mark::Lead => chosen.filter(|c| hostile(c.3) && c.1.translation.distance(me.translation) < 1100.0).and_then(|(_, t, m, _)| {
                flight::lead(me.translation, t.translation, m.velocity - motion.velocity, SHOT_SPEED).and_then(project)
            }),
            Mark::Station => project(STATION).filter(|_| me.translation.distance(STATION) > 400.0),
            Mark::Crate(i) => crates.get(*i).copied().and_then(project),
            Mark::Threat(i) => foes.get(*i).filter(|f| project(**f).is_none_or(|p| p.distance(size / 2.0) > 190.0)).map(|f| {
                let d = bearing(*f);
                turn.rotation = Rot2::radians(d.y.atan2(d.x) + std::f32::consts::FRAC_PI_2);
                size / 2.0 + d * 170.0
            }),
        };
        match spot {
            Some(at) => {
                let (w, h) = (half(&node), match node.height { Val::Px(h) => h / 2.0, _ => 0.0 });
                node.left = px(at.x - w);
                node.top = px(at.y - h);
                seen.set_if_neq(Visibility::Inherited);
            }
            None => {
                seen.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// Half the width of the radar, and how many things it can show at once.
const DISC: f32 = 124.0;
const DOTS: usize = 28;
/// A shape has this much room, whatever its size.
const GLYPH: f32 = 16.0;

pub(super) fn draw_glyphs(mut images: ResMut<Assets<Image>>, mut commands: Commands) {
    // Two pixels per unit, which is what sharp displays have.
    let n = GLYPH as u32 * 2;
    let mut draw = |outside: &dyn Fn(Vec2) -> f32| {
        let cover = |i: u32| (0.5 - outside((Vec2::new((i % n) as f32, (i / n) as f32) + 0.5) / 2.0 - GLYPH / 2.0) * 2.0).clamp(0.0, 1.0);
        let data = (0..n * n).flat_map(|i| [255, 255, 255, (cover(i) * 255.0) as u8]).collect();
        images.add(Image::new(Extent3d { width: n, height: n, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD))
    };
    let blips = Blip::ALL.map(|b| draw(&move |p| b.edge(p / (b.size() / 2.0)) * b.size() / 2.0));
    // A dart, so that nobody takes it for a foe.
    let me = draw(&|p| (p.x.abs() * 0.92 - (p.y + 6.5) * 0.38).max((p.y - 5.5 + p.x.abs() * -0.75 + 2.5) * 0.8));
    commands.insert_resource(Glyphs { blips, me });
}

/// The radar without anything on it: a disc seen from behind and above, with the player's ship in the middle.
fn disc(p: &mut ChildSpawnerCommands, glyphs: &Glyphs) {
    let high = DISC * radar::TILT.hypot(radar::RISE);
    let at = |x: f32, y: f32, w: f32, h: f32| Node { position_type: PositionType::Absolute, left: px(x), top: px(y), width: px(w), height: px(h), ..default() };
    let ring = |r: f32| (Node { border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, ..at(DISC - r, high - r, r * 2.0, r * 2.0) }, UiTransform { scale: Vec2::new(1.0, radar::TILT), ..default() });
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, bottom: px(14), width: percent(100), justify_content: JustifyContent::Center, ..default() })).with_children(|p| {
        p.spawn(Node { width: px(DISC * 2.0), height: px(high * 2.0), ..default() }).with_children(|p| {
            p.spawn((ring(DISC), BackgroundColor(INK.with_alpha(0.94)), BorderColor::all(PAPER.with_alpha(0.34))));
            // Half the range.
            p.spawn((ring(DISC * radar::stretch(0.5)), BorderColor::all(PAPER.with_alpha(0.16))));
            // Straight ahead.
            p.spawn((at(DISC - 0.5, high - DISC * radar::TILT, 1.0, DISC * radar::TILT), BackgroundColor(PAPER.with_alpha(0.16))));
            p.spawn((at(DISC * 2.0 - 30.0, high * 2.0 - 22.0, 60.0, 16.0), Reach, text("", body(12.0), MUTED)));
            for i in 0..DOTS {
                p.spawn((Stalk(i), Visibility::Hidden, UiTransform::default(), at(DISC - 0.75, high - 0.5, 1.5, 1.0), BackgroundColor(PAPER)));
            }
            let middle = at(DISC - GLYPH / 2.0, high - GLYPH / 2.0, GLYPH, GLYPH);
            // The first one matters most, so it goes on top. Only the player's own ship is never covered.
            for i in (0..DOTS).rev() {
                p.spawn((Dot(i), Visibility::Hidden, UiTransform::default(), middle.clone(), ImageNode::default()));
            }
            p.spawn((middle, ImageNode { color: PAPER, image: glyphs.me.clone(), ..default() }));
        });
    });
}

/// Puts everything around the ship on the radar.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn scan(
    time: Res<Time>,
    traffic: Res<Traffic>,
    course: Res<Course>,
    glyphs: Res<Glyphs>,
    player: Query<&Transform, With<Player>>,
    ships: Query<(&Transform, &Side), With<Ship>>,
    pods: Query<&Transform, With<Pod>>,
    crafts: Query<(&Transform, &Craft)>,
    mut scope: Local<Scope>,
    mut dots: Query<(&Dot, &mut UiTransform, &mut ImageNode, &mut Visibility)>,
    mut stalks: Query<(&Stalk, &mut UiTransform, &mut BackgroundColor, &mut Visibility), Without<Dot>>,
    mut reach: Query<&mut Text, With<Reach>>,
) {
    let (Ok(me), Ok(mut reach)) = (player.single(), reach.single_mut()) else { return };
    let far = |at: &Transform| at.translation.distance(me.translation);
    let quarrel = traffic.quarrel();
    let mut around: Vec<(Blip, Vec3, f32)> = ships.iter().filter_map(|(t, side)| Some((Blip::ship(*side, quarrel, far(t))?, t.translation, far(t)))).collect();
    around.extend(pods.iter().filter(|t| far(t) < radar::CRATES).map(|t| (Blip::Crate, t.translation, far(t))));
    around.extend(crafts.iter().filter_map(|(t, craft)| Some((Blip::craft(*craft)?, t.translation, far(t)))));
    around.push((Blip::Station, STATION, STATION.distance(me.translation)));
    // Between two systems there is nothing around.
    if matches!(course.leap, Leap::Tunnel(..)) {
        around.clear();
    }
    around.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.total_cmp(&b.2)));
    scope.watch(around.first().filter(|a| a.0 == Blip::Foe).map(|a| a.2), time.delta_secs());
    let shown: Vec<(Blip, Spot)> = around.into_iter().filter_map(|(blip, at, _)| Some((blip, radar::spot(blip, me, at, scope.range)?))).take(DOTS).collect();

    let tint = |blip: Blip, spot: &Spot| {
        let colour = match blip {
            Blip::Foe => RED,
            Blip::Station | Blip::Friend => TEAL,
            Blip::Stranger => PAPER,
            Blip::Crate => AMBER,
            Blip::Relic => MUTED,
        };
        colour.with_alpha(if spot.beyond { 0.55 } else { 1.0 })
    };
    let to = |v: Vec2| Val2::px(v.x * DISC, v.y * DISC);
    for (dot, mut place, mut image, mut seen) in &mut dots {
        seen.set_if_neq(if dot.0 < shown.len() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((blip, spot)) = shown.get(dot.0) else { continue };
        place.translation = to(spot.head);
        let shape = &glyphs.blips[*blip as usize];
        if image.image != *shape {
            image.image = shape.clone();
        }
        image.color = tint(*blip, spot);
    }
    for (stalk, mut place, mut colour, mut seen) in &mut stalks {
        seen.set_if_neq(if stalk.0 < shown.len() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((blip, spot)) = shown.get(stalk.0) else { continue };
        place.translation = to((spot.foot + spot.head) / 2.0);
        place.scale.y = (spot.foot.y - spot.head.y).abs() * DISC;
        colour.0 = tint(*blip, spot).with_alpha(if spot.beyond { 0.4 } else { 0.75 });
    }
    let now = format!("{} m", credits(scope.goal() as i64));
    if reach.0 != now {
        reach.0 = now;
    }
}

pub(super) fn log(time: Res<Time<Real>>, mut log: ResMut<Log>, mut notes: MessageReader<Note>, mut lines: Query<(&mut Text, &mut TextColor, &LogLine)>) {
    let now = time.elapsed_secs();
    for n in notes.read() {
        // Repeating yourself does not make it more true.
        log.0.retain(|(t, _)| *t != n.0);
        log.0.push((n.0.clone(), now));
    }
    log.0.retain(|(_, at)| now - at < 6.0);
    let extra = log.0.len().saturating_sub(3);
    log.0.drain(..extra);
    for (mut text, mut tint, line) in &mut lines {
        let (now_text, alpha) = log.0.get(line.0).map_or((String::new(), 0.0), |(t, at)| (t.clone(), ((6.0 - (now - at)) / 1.2).clamp(0.0, 1.0)));
        if text.0 != now_text {
            text.0 = now_text;
        }
        tint.0 = PAPER.with_alpha(alpha);
    }
}
