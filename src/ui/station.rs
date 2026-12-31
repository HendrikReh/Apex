//! Station desks and the route chart.

use super::*;

#[derive(Component)]
pub(super) enum Part {
    Desk,
    Account,
    Labels,
    Details,
    Dot(usize),
}

pub(super) fn station(p: &mut ChildSpawnerCommands, front: &Front, life: &Career, drift: &Drift, tutor: &Tutor) {
    let system = &drift.0.systems[life.system];
    // The heading has to stay readable when the sun stands behind it.
    p.spawn((
        Pickable::IGNORE,
        Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: px(230), ..default() },
        BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.88), 0.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.72), 45.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.01, 0.0), 100.0)])),
    ));
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(40), top: px(34), bottom: px(34), width: px(880), ..col(14.0) })).with_children(|p| {
        p.spawn(col(0.0)).with_children(|p| {
            p.spawn(text(system.name.clone(), head(58.0), PAPER));
            p.spawn(text(format!("{}: {}. {}.", system.trade.label(), system.trade.blurb(), system.order_label()), body(17.0), PAPER));
        });
        p.spawn(row(8.0)).with_children(|p| {
            let met = life.known.iter().any(|k| *k > 0);
            for (d, label) in [(Desk::Market, "Market"), (Desk::Yard, "Yard"), (Desk::Jobs, "Jobs")].into_iter().chain(met.then_some((Desk::Log, "Log"))) {
                if front.desk == d { strong(p, label, Do::Desk(d)) } else { plain(p, label, Do::Desk(d)) }
            }
        });
        p.spawn((Part::Desk, col(0.0))).with_children(|p| desk(p, front, life, drift));
    });
    // The pilot's side of the counter.
    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: px(40), top: px(40), width: px(330), ..col(12.0) })).with_children(|p| {
        if let Some((i, l)) = tutor.lesson() {
            p.spawn(panel(Node { padding: pad(20.0, 16.0), ..col(6.0) })).with_children(|p| {
                p.spawn(text(format!("Lesson {} of {}: {}", i + 1, LESSONS.len(), l.title), bold(16.0), AMBER));
                p.spawn(text(l.text, body(15.0), PAPER));
            });
        } else if tutor.passed {
            p.spawn(panel(Node { padding: pad(20.0, 16.0), ..col(6.0) })).with_children(|p| {
                p.spawn(text("That is all there is to teach", bold(16.0), TEAL));
                let line = if front.pilots.training { "Training ends when you leave. Choose New career to fly for keeps." }
                    else { "The rest is practice. The career you started is yours to keep." };
                p.spawn(text(line, body(15.0), PAPER));
            });
        }
        p.spawn((Part::Account, col(12.0))).with_children(|p| account(p, life, drift));
        let wide = Node { width: percent(100), padding: pad(18.0, 12.0), ..default() };
        p.spawn(button(Do::Open(Sheet::Chart), wide.clone(), INK_2, INK_3)).with_child(text("Chart", bold(16.0), PAPER));
        if front.pilots.training {
            p.spawn(text("Training · no saves", bold(16.0), AMBER));
        } else if front.pilots.active.is_some() {
            p.spawn(button(Do::Duplicate, wide.clone(), INK_2, INK_3)).with_child(text("Duplicate career", bold(16.0), PAPER));
        }
        if life.may_retire() && !front.pilots.training {
            p.spawn(button(Do::Open(Sheet::Retire), wide.clone(), INK_2, INK_3)).with_child(text("Retire", bold(16.0), TEAL));
        }
        p.spawn(button(Do::Launch, wide, AMBER, Color::srgb(1.0, 0.78, 0.46))).with_child(text("Launch", bold(18.0), DARK));
        p.spawn(row(8.0)).with_children(|p| {
            plain(p, "Settings", Do::Open(Sheet::Settings));
            plain(p, "Start screen", Do::ToTitle);
        });
        p.spawn(row(8.0)).with_children(|p| {
            plain(p, "About", Do::Open(Sheet::About));
            plain(p, "Quit", Do::Open(Sheet::Quit));
        });
    });
    notes_column(p, false);
}

fn desk(p: &mut ChildSpawnerCommands, front: &Front, life: &Career, drift: &Drift) {
    match front.desk {
        Desk::Market => market(p, life, drift),
        Desk::Yard => yard(p, life),
        Desk::Jobs => job_board(p, life, drift),
        Desk::Log => visitors_log(p, life),
    }
}

fn account(p: &mut ChildSpawnerCommands, life: &Career, drift: &Drift) {
    let system = &drift.0.systems[life.system];
    p.spawn(panel(Node { padding: pad(20.0, 18.0), ..col(9.0) })).with_children(|p| {
        p.spawn(text(credits(life.credits), head(46.0), AMBER));
        p.spawn(text("credits", body(14.0), MUTED)).insert(Node { margin: UiRect::top(px(-14)), ..default() });
        let line = |p: &mut ChildSpawnerCommands, k: &str, v: String| {
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(|p| {
                p.spawn(text(k, body(15.0), MUTED));
                p.spawn(text(v, bold(15.0), PAPER));
            });
        };
        line(p, "Rank", life.rank().into());
        if let Some((next, t)) = life.next_rank() {
            p.spawn((Node { height: px(3), ..default() }, BackgroundColor(INK_3))).with_child((Node { width: percent(t * 100.0), height: px(3), ..default() }, BackgroundColor(TEAL)));
            line(p, "Next", next.into());
        }
        line(p, "Hold", format!("{} of {}", life.ship.loaded(), life.ship.space()));
        line(p, "Fuel", format!("{:.1} of {:.1} ly", life.ship.fuel, life.ship.range()));
        line(p, "Hull", format!("{:.0}%", life.ship.stored_hull() * 100.0));
        line(p, "Day", format!("{:.0}", life.day + 1.0));
        if life.writs.criminal > 0 { line(p, "Criminal debt", credits(life.writs.criminal)); }
        if life.writs.legacy > 0 { line(p, "Old writ", credits(life.writs.legacy)); }
        if life.writs.private > 0 { line(p, "Private bounty", credits(life.writs.private)); }
        if life.outlaw() { p.spawn(text("Outlaw", bold(15.0), RED)); }
    });
    let (fuel, hull) = life.service_price();
    let wide = Node { width: percent(100), padding: pad(18.0, 12.0), ..default() };
    if fuel + hull > 0 {
        let what = match (fuel > 0, hull > 0) { (true, true) => "Refuel and repair", (true, false) => "Refuel", _ => "Repair" };
        p.spawn(button(Do::Order(Order::Service), wide.clone(), INK_2, INK_3)).with_child(text(format!("{what}, {} credits", credits(fuel + hull)), bold(16.0), PAPER));
    }
    let due = life.writs.due();
    if due > 0 && life.credits >= due {
        p.spawn(button(Do::Order(Order::Settle), wide.clone(), INK_2, INK_3)).with_child(text(format!("Pay the wardens, {} credits", credits(due)), bold(16.0), PAPER));
    }
    let captives = life.ship.hold[CAPTIVES];
    if captives > 0 && GOODS[CAPTIVES].can_release(system.order) {
        p.spawn(button(Do::Order(Order::Free), wide.clone(), INK_2, INK_3)).with_child(text(if captives == 1 { "Set the captive free".into() } else { format!("Set {captives} captives free") }, bold(16.0), TEAL));
    }
}

const COLS: [f32; 5] = [184.0, 76.0, 84.0, 84.0, 124.0];

fn market(p: &mut ChildSpawnerCommands, life: &Career, drift: &Drift) {
    let counter = Counter { system: &drift.0.systems[life.system], index: life.system, day: life.day };
    let cell = |p: &mut ChildSpawnerCommands, w: f32, s: String, f: TextFont, c: Color, right: bool| {
        p.spawn(Node { width: px(w), flex_shrink: 0.0, justify_content: if right { JustifyContent::FlexEnd } else { JustifyContent::FlexStart }, ..default() }).with_child(text(s, f, c));
    };
    p.spawn(panel(Node { padding: pad(20.0, 14.0), ..col(3.0) })).with_children(|p| {
        p.spawn(row(8.0)).with_children(|p| {
            for (i, h) in ["Goods", "In stock", "Buy at", "Sell at", "You hold"].into_iter().enumerate() {
                cell(p, COLS[i], h.into(), body(14.0), MUTED, i > 0);
            }
        });
        for (k, good) in GOODS.iter().enumerate() {
            let quote = counter.quote(k, &life.shifts);
            let (stock, held) = (quote.stock, life.ship.hold[k]);
            // Nobody puts these on the list. They are there when somebody has them.
            if good.illicit() && stock == 0 && held == 0 {
                continue;
            }
            let wanted = quote.bid.is_some();
            p.spawn(Node { height: px(37), border: UiRect::top(px(1)), ..row(8.0) }).insert(BorderColor::all(LINE)).with_children(|p| {
                let rescued = k == CAPTIVES && held > 0 && held == life.ship.rescued();
                cell(p, COLS[0], good.name.into(), bold(17.0), if rescued { TEAL } else if good.illicit() { RED } else { PAPER }, false);
                cell(p, COLS[1], stock.to_string(), body(16.0), if stock == 0 { MUTED } else { PAPER }, true);
                cell(p, COLS[2], quote.ask.map_or_else(|| "–".into(), credits), body(16.0), PAPER, true);
                // Selling at a profit shows in green, at a loss in red.
                let tint = match quote.bid.zip(life.ship.cost(k)) { Some((bid, c)) if bid > c => TEAL, Some((bid, c)) if bid < c => RED, _ => PAPER };
                cell(p, COLS[3], quote.bid.map_or_else(|| "no one".into(), credits), body(16.0), if wanted { tint } else { MUTED }, true);
                let holding = match life.ship.cost(k) {
                    _ if k == CAPTIVES && life.ship.rescued() > 0 => format!("{held}, {} rescued", life.ship.rescued()),
                    Some(c) if c > 0 => format!("{held} at {}", credits(c)),
                    Some(_) => format!("{held}, found"),
                    None => "–".into(),
                };
                cell(p, COLS[4], holding, body(16.0), if held > 0 { PAPER } else { MUTED }, true);
                p.spawn(Node { margin: UiRect::left(px(14)), ..row(5.0) }).with_children(|p| {
                    let small = Node { width: px(54), padding: pad(0.0, 5.0), ..default() };
                    for (label, what, open) in [("Buy", Do::Order(Order::Buy(good.id, 1)), stock > 0), ("Buy 5", Do::Order(Order::Buy(good.id, 5)), stock > 0), ("Sell", Do::Order(Order::Sell(good.id)), held > 0 && wanted), ("All", Do::Order(Order::SellAll(good.id)), held > 0 && wanted)] {
                        if open {
                            p.spawn(button(what, small.clone(), INK_2, INK_3)).with_child(text(label, bold(14.0), PAPER));
                        } else {
                            p.spawn(Node { width: px(54), justify_content: JustifyContent::Center, ..default() }).with_child(text(label, bold(14.0), MUTED.with_alpha(0.35)));
                        }
                    }
                });
            });
        }
    });
}

fn yard(p: &mut ChildSpawnerCommands, life: &Career) {
    p.spawn(panel(Node { padding: pad(20.0, 8.0), ..col(0.0) })).with_children(|p| {
        for (i, f) in Fitting::ALL.into_iter().enumerate() {
            let owned = life.ship.fitted(f);
            p.spawn(Node { height: px(78), border: UiRect::top(px(if i == 0 { 0 } else { 1 })), justify_content: JustifyContent::SpaceBetween, ..row(16.0) }).insert(BorderColor::all(LINE)).with_children(|p| {
                p.spawn(col(2.0)).with_children(|p| {
                    p.spawn(row(12.0)).with_children(|p| {
                        p.spawn(text(f.label(), bold(19.0), PAPER));
                        p.spawn(row(4.0)).with_children(|p| {
                            for t in 0..f.tiers() {
                                p.spawn((Node { width: px(18), height: px(6), ..default() }, BackgroundColor(if t < owned { TEAL } else { INK_3 })));
                            }
                        });
                    });
                    p.spawn(text(f.blurb(), body(16.0), MUTED));
                });
                if owned >= f.tiers() {
                    faint(p, "Fitted");
                } else if life.credits < f.price(owned) {
                    faint(p, &format!("{} credits", credits(f.price(owned))));
                } else {
                    strong(p, &format!("Fit for {}", credits(f.price(owned))), Do::Order(Order::Fit(f)));
                }
            });
        }
    });
}

/// Work besides cargo: what the pilot has agreed to, then what else is on offer.
fn job_board(p: &mut ChildSpawnerCommands, life: &Career, drift: &Drift) {
    let galaxy = &drift.0;
    let far = |to: usize| match galaxy.route(life.system, to, life.ship.range()) {
        Some(r) if r.len() == 1 => "here".to_string(),
        Some(r) if r.len() == 2 => "1 jump".to_string(),
        Some(r) => format!("{} jumps", r.len() - 1),
        None => "out of reach".to_string(),
    };
    let card = |p: &mut ChildSpawnerCommands, i: usize, j: &Job, mine: bool| {
        p.spawn(Node { border: UiRect::top(px(if i == 0 { 0 } else { 1 })), padding: pad(0.0, 11.0), justify_content: JustifyContent::SpaceBetween, ..row(18.0) }).insert(BorderColor::all(LINE)).with_children(|p| {
            p.spawn(Node { max_width: px(560), ..col(2.0) }).with_children(|p| {
                p.spawn(row(12.0)).with_children(|p| {
                    p.spawn(text(j.title(), bold(18.0), if j.lawful() { PAPER } else { RED }));
                    p.spawn(text(format!("{} credits", credits(j.pay)), bold(16.0), AMBER));
                });
                p.spawn(text(j.text(galaxy), body(16.0), PAPER));
                p.spawn(text(format!("{}, until day {:.0}{}", far(j.place()), j.by, if mine { format!(". {}.", j.status(galaxy, life.system)) } else { String::new() }), body(14.0), MUTED));
            });
            p.spawn(row(8.0)).with_children(|p| {
                plain(p, "Chart", Do::Show(j.place()));
                if mine { plain(p, "Give up", Do::Order(Order::GiveUp(j.id))) } else { strong(p, "Take it", Do::Order(Order::Take(j.id))) }
            });
        });
    };
    if !life.jobs.is_empty() {
        p.spawn(panel(Node { padding: pad(20.0, 8.0), ..col(0.0) })).with_children(|p| {
            for (i, j) in life.jobs.iter().enumerate() {
                card(p, i, j, true);
            }
        });
    }
    let offers = life.offers(galaxy);
    p.spawn(panel(Node { padding: pad(20.0, 8.0), ..col(0.0) })).with_children(|p| {
        for (i, j) in offers.iter().take(6 - life.jobs.len()).enumerate() {
            card(p, i, j, false);
        }
        if offers.is_empty() {
            p.spawn(text("The board is empty. New work goes up every few days.", body(16.0), MUTED)).insert(Node { margin: UiRect::vertical(px(10)), ..default() });
        }
    });
}

/// What has been learnt about the visitors so far. Says nothing about how many kinds there are.
fn visitors_log(p: &mut ChildSpawnerCommands, life: &Career) {
    p.spawn(panel(Node { padding: pad(24.0, 20.0), ..col(22.0) })).with_children(|p| {
        for (v, known) in VISITORS.iter().zip(life.known).filter(|(_, k)| *k > 0) {
            p.spawn(col(7.0)).with_children(|p| {
                p.spawn(text(v.name, bold(20.0), TEAL));
                for line in &v.learned[..known as usize] {
                    p.spawn(text(*line, body(17.0), PAPER));
                }
                if (known as usize) < v.learned.len() {
                    p.spawn(text("There is more to this. Keep one in sight for a while the next time.", body(16.0), MUTED));
                }
            });
        }
    });
}

const MAP: f32 = 700.0;

struct Map {
    points: Vec<Vec2>,
    scale: f32,
}

impl Map {
    fn new(front: &Front, life: &Career, drift: &Drift) -> Self {
        let flat = |s: &crate::galaxy::System| Vec2::new(s.at[0], s.at[2]);
        let systems = &drift.0.systems;
        let (middle, radius) = if front.wide {
            (Vec2::ZERO, systems.iter().map(|s| flat(s).abs().max_element()).fold(1.0, f32::max) + 2.0)
        } else {
            (flat(&systems[life.system]), life.ship.range() * 1.9)
        };
        let scale = MAP * 0.5 / radius;
        let points = systems.iter().map(|s| (flat(s) - middle) * scale + MAP * 0.5).collect();
        Self { points, scale }
    }

    fn place(&self, i: usize) -> Vec2 { self.points[i] }

    fn visible(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.points.len()).filter(|&i| {
            let at = self.place(i);
            at.min_element() > 8.0 && at.max_element() < MAP - 8.0
        })
    }
}

fn dot(i: usize, front: &Front, life: &Career) -> Node {
    let size = if i == life.system || front.picked == Some(i) { 13.0 } else if front.wide { 6.5 } else { 9.0 };
    Node { width: px(size), height: px(size), border_radius: BorderRadius::MAX, ..default() }
}

pub(super) fn chart(p: &mut ChildSpawnerCommands, front: &Front, life: &Career, drift: &Drift, course: &Course) {
    let g = &drift.0;
    let map = Map::new(front, life, drift);
    let route = front.picked.and_then(|to| g.route(life.system, to, life.ship.range()));
    dialog(p, MAP + 450.0, |p| {
        p.spawn(Node { align_items: AlignItems::Stretch, ..row(30.0) }).with_children(|p| {
            p.spawn((Node { width: px(MAP), height: px(MAP), flex_shrink: 0.0, overflow: Overflow::clip(), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.02, 0.9)))).with_children(|p| {
                let here = map.place(life.system);
                for (range, tint) in [(life.ship.range(), LINE), (life.ship.fuel, AMBER.with_alpha(0.55))] {
                    let r = range * map.scale;
                    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(here.x - r), top: px(here.y - r), width: px(r * 2.0), height: px(r * 2.0), border: UiRect::all(px(1.5)), border_radius: BorderRadius::MAX, ..default() }, BorderColor::all(tint)));
                }
                p.spawn((Part::Labels, Pickable::IGNORE, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }))
                    .with_children(|p| labels(p, front, life, drift, &map, route.as_deref()));
                for i in map.visible() {
                    let s = &g.systems[i];
                    let at = map.place(i);
                    let c = crate::sky::black_body(s.kelvin);
                    let seen = life.record.visited.contains(&i);
                    let tint = Color::from(LinearRgba::WHITE.mix(&c, 0.75)).with_alpha(if seen { 1.0 } else { 0.72 });
                    p.spawn((Button, Act(Do::Pick(i)), Name::new(s.name.clone()), Hovered::default(), Node { position_type: PositionType::Absolute, left: px(at.x - 11.0), top: px(at.y - 11.0), width: px(22), height: px(22), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }))
                        .with_child((Part::Dot(i), Pickable::IGNORE, dot(i, front, life), BackgroundColor(tint)));
                }
            });
            p.spawn((Part::Details, Node { justify_content: JustifyContent::SpaceBetween, flex_grow: 1.0, flex_basis: px(0), ..col(14.0) })).with_children(|p| {
                details(p, front, life, drift, course, route.as_deref());
            });
        });
    });
}

fn labels(p: &mut ChildSpawnerCommands, front: &Front, life: &Career, drift: &Drift, map: &Map, route: Option<&[usize]>) {
    let g = &drift.0;
    for leg in route.iter().flat_map(|r| r.windows(2)) {
        let (a, b) = (map.place(leg[0]), map.place(leg[1]));
        let (mid, d) = ((a + b) / 2.0, b - a);
        p.spawn((
            Pickable::IGNORE,
            Node { position_type: PositionType::Absolute, left: px(mid.x - d.length() / 2.0), top: px(mid.y - 1.0), width: px(d.length()), height: px(2), ..default() },
            UiTransform::from_rotation(Rot2::radians(d.y.atan2(d.x))),
            BackgroundColor(TEAL.with_alpha(0.75)),
        ));
    }
    // The most useful names go first. Any that would cover another is left out.
    let near = |i: usize| g.distance(life.system, i) <= life.ship.range();
    let on_route = |i: usize| route.as_ref().is_some_and(|r| r.contains(&i));
    let mut order: Vec<usize> = map.visible().collect();
    order.sort_by(|&a, &b| {
        let rank = |i: usize| if i == life.system { 0 } else if front.picked == Some(i) { 1 } else if on_route(i) { 2 } else if near(i) { 3 } else { 4 };
        rank(a).cmp(&rank(b)).then(g.distance(life.system, a).total_cmp(&g.distance(life.system, b)))
    });
    let mut taken: Vec<Rect> = Vec::new();
    for &i in &order {
        let must = i == life.system || front.picked == Some(i) || on_route(i);
        if front.wide && !must {
            continue;
        }
        let (at, name) = (map.place(i), &g.systems[i].name);
        let wide = name.len() as f32 * 7.6 + 6.0;
        let spots = [Vec2::new(10.0, -10.0), Vec2::new(-10.0 - wide, -10.0), Vec2::new(-wide / 2.0, 9.0), Vec2::new(-wide / 2.0, -28.0)];
        let fits = |r: &Rect| r.min.x > 0.0 && r.max.x < MAP && taken.iter().all(|t| t.intersect(*r).is_empty()) && !order.iter().any(|&o| o != i && r.contains(map.place(o)));
        let boxes = spots.map(|o| Rect::from_corners(at + o, at + o + Vec2::new(wide, 19.0)));
        let Some(r) = boxes.iter().find(|r| fits(r)).or(must.then_some(&boxes[0])).copied() else { continue };
        taken.push(r);
        let tint = if i == life.system { AMBER } else if front.picked == Some(i) { TEAL } else if near(i) { PAPER } else { MUTED.with_alpha(0.7) };
        p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(r.min.x), top: px(r.min.y), ..default() })).with_child(text(name.clone(), body(14.0), tint));
    }
}

fn details(p: &mut ChildSpawnerCommands, front: &Front, life: &Career, drift: &Drift, course: &Course, route: Option<&[usize]>) {
    let g = &drift.0;
    p.spawn(col(14.0)).with_children(|p| {
        p.spawn(text("The Sallow Drift", head(38.0), PAPER));
        match front.picked.filter(|i| *i != life.system) {
            None => {
                p.spawn(text("Pick a system. The outer circle is as far as your drive can jump, the amber one is as far as your fuel goes.", body(16.0), PAPER));
            }
            Some(i) => {
                let s = &g.systems[i];
                p.spawn(col(2.0)).with_children(|p| {
                    p.spawn(text(s.name.clone(), bold(24.0), TEAL));
                    p.spawn(text(format!("{}: {}.", s.trade.label(), s.trade.blurb()), body(16.0), PAPER));
                });
                p.spawn(col(6.0)).with_children(|p| {
                    let jumps = route.as_ref().map_or("no way there".into(), |r| if r.len() == 2 { "1 jump".into() } else { format!("{} jumps", r.len() - 1) });
                    for (k, v, c) in [
                        ("Distance", format!("{:.1} ly", g.distance(life.system, i)), PAPER),
                        ("Route", jumps, PAPER),
                        ("Station", s.harbour().label().to_string(), PAPER),
                        ("Order", s.order_label().to_string(), if s.order < 0.2 { RED } else if s.order < 0.45 { AMBER } else { PAPER }),
                        ("Visited", if life.record.visited.contains(&i) { "yes" } else { "no" }.to_string(), PAPER),
                    ] {
                        p.spawn(row(10.0)).with_children(|p| {
                            p.spawn(Node { width: px(84), ..default() }).with_child(text(k, body(15.0), MUTED));
                            p.spawn(text(v, bold(15.0), c));
                        });
                    }
                });
                if let Some(first) = route.as_ref().and_then(|r| r.get(1)).filter(|f| **f != i) {
                    p.spawn(text(format!("First stop: {}.", g.systems[*first].name), body(15.0), MUTED));
                }
            }
        }
    });
    p.spawn(row(10.0)).with_children(|p| {
        if route.as_ref().is_some_and(|r| r.len() > 1) {
            strong(p, "Set course", Do::Plot);
        } else if course.to.is_some() {
            faint(p, "Course set");
        }
        plain(p, if front.wide { "Nearby" } else { "Whole Drift" }, Do::Zoom);
        plain(p, "Close", Do::Close);
    });
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Mounted<'w, 's> {
    parts: Query<'w, 's, (Entity, &'static Part)>,
    buttons: Query<'w, 's, (&'static Act, &'static Children, &'static mut Skin, &'static mut Node)>,
}

impl Mounted<'_, '_> {
    pub(super) fn counter(&mut self, commands: &mut Commands, front: &Front, life: &Career, drift: &Drift, order: bool) {
        for (entity, part) in &self.parts {
            match part {
                Part::Desk => { commands.entity(entity).despawn_children().with_children(|p| desk(p, front, life, drift)); }
                Part::Account if order => { commands.entity(entity).despawn_children().with_children(|p| account(p, life, drift)); }
                _ => {}
            }
        }
        for (act, children, mut skin, mut node) in &mut self.buttons {
            let Do::Desk(d) = act.0 else { continue };
            let selected = front.desk == d;
            *skin = if selected { Skin(AMBER, Color::srgb(1.0, 0.78, 0.46)) } else { Skin(INK_2, INK_3) };
            node.padding = pad(if selected { 20.0 } else { 18.0 }, 9.0);
            commands.entity(children[0]).insert(TextColor(if selected { DARK } else { PAPER }));
        }
    }

    pub(super) fn select(&self, commands: &mut Commands, front: &Front, life: &Career, drift: &Drift, course: &Course, previous: Option<usize>) {
        let map = Map::new(front, life, drift);
        let route = front.picked.and_then(|to| drift.0.route(life.system, to, life.ship.range()));
        for (entity, part) in &self.parts {
            match *part {
                Part::Labels => { commands.entity(entity).despawn_children().with_children(|p| labels(p, front, life, drift, &map, route.as_deref())); }
                Part::Details => { commands.entity(entity).despawn_children().with_children(|p| details(p, front, life, drift, course, route.as_deref())); }
                Part::Dot(i) if previous == Some(i) || front.picked == Some(i) => { commands.entity(entity).insert(dot(i, front, life)); }
                _ => {}
            }
        }
    }
}
