//! Screen and dialog permissions and the ordered action dispatcher.

use super::*;
use super::trading::{Feedback, checkpoint};

impl crate::play::clock::Phase {
    pub fn permits(self, action: crate::ui::Do) -> bool {
        use crate::ui::{Do::*, Sheet};
        match action {
            Begin | Lessons | StartPilot | Train | Browse(_) | Rename | Delete | Recover
                | Open(Sheet::Careers | Sheet::Rename | Sheet::Delete | Sheet::Recover | Sheet::NewPilot(_)) => self == Self::Title,
            Continue => matches!(self, Self::Title | Self::Terminal),
            Launch | Order(_) | Show(_)
                | Open(Sheet::Retire | Sheet::Failed(_)) | Retire | Retry | QuitUnsaved | Desk(_) | Duplicate => self == Self::Docked,
            Pick(_) | Zoom | Plot | Open(Sheet::Chart) => self == Self::Docked || self.helm(),
            Open(Sheet::Pause) => self.helm() || self == Self::Transit,
            ToTitle => self != Self::Title,
            Open(_) | Tab(_) | Set(_) | Close | Report | Quit => true,
        }
    }
}

impl Sheet {
    /// A stale button from behind a dialog can still send an activation.
    fn accepts(self, action: Do) -> bool {
        match (self, action) {
            (Sheet::Failed(Pending::Retire), Do::Close) => true,
            (Sheet::Failed(_), Do::Retry) => true,
            (Sheet::Failed(pending), Do::QuitUnsaved) => pending != Pending::Retire,
            (Sheet::Failed(_), _) => false,
            (_, Do::Retry | Do::QuitUnsaved) => false,
            (_, Do::Open(Sheet::Quit) | Do::Close) => true,
            (_, Do::StartPilot) => matches!(self, Sheet::NewPilot(_)),
            (_, Do::Train) => self == Sheet::NewPilot(Start::Lessons),
            (_, Do::Open(Sheet::Delete | Sheet::Recover | Sheet::Rename) | Do::Browse(_)) => self == Sheet::Careers,
            (_, Do::Rename) => self == Sheet::Rename,
            (_, Do::Delete) => self == Sheet::Delete,
            (_, Do::Recover) => self == Sheet::Recover,
            (Sheet::Careers, Do::Continue) => true,
            (_, Do::Retire) => self == Sheet::Retire,
            (_, Do::Quit) => self == Sheet::Quit,
            (Sheet::Pause, Do::ToTitle | Do::Open(Sheet::About | Sheet::Settings)) => true,
            (Sheet::Settings, Do::Tab(_) | Do::Set(_)) => true,
            (Sheet::Chart, Do::Pick(_) | Do::Plot | Do::Zoom) => true,
            (Sheet::About, Do::Report) => true,
            _ => self == Sheet::None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn act(
    run: Res<Run>,
    mut todo: MessageReader<Do>,
    mut front: ResMut<Front>,
    mut life: ResMut<Life>,
    mut drift: ResMut<Drift>,
    mut course: ResMut<Course>,
    mut tutor: ResMut<Tutor>,
    mut settings: ResMut<Settings>,
    screen: Res<State<Screen>>,
    mut next: ResMut<NextState<Screen>>,
    time: Res<Time<Real>>,
    mut arrivals: MessageWriter<Arrive>,
    mut exit: MessageWriter<AppExit>,
    mut feedback: Feedback,
) {
    let initial = front.sheet;
    front.covered = initial != Sheet::None;
    for what in todo.read().copied() {
        // The confirmation must already have been on screen when the input arrived.
        let confirm = matches!(what, Do::StartPilot | Do::Train | Do::Delete | Do::Recover | Do::Rename | Do::Retry | Do::QuitUnsaved | Do::Retire | Do::Quit);
        let phase = crate::play::clock::Phase::of(*screen.get(), course.leap);
        if !phase.permits(what) || !front.sheet.accepts(what) || (front.sheet != initial && confirm) {
            continue;
        }
        front.covered |= front.sheet != Sheet::None;
        front.stamp += 1;
        let docked = *screen.get() == Screen::Docked;
        let mut begin = |life: &mut Life, drift: &mut Drift, career: Career| {
            if drift.0.systems.is_empty() || life.0.seed != career.seed || life.0.generation != career.generation {
                drift.0 = crate::galaxy::Galaxy::generate(career.generation, career.seed, crate::career::SYSTEMS);
            }
            arrivals.write(Arrive(career.system));
            life.0 = career;
        };
        match what {
            Do::Begin | Do::Lessons | Do::StartPilot | Do::Train if *screen.get() == Screen::Title => {
                let start = match (what, front.sheet) {
                    (Do::StartPilot | Do::Train, Sheet::NewPilot(start)) => start,
                    (Do::Lessons, _) => Start::Lessons,
                    _ => Start::Docked,
                };
                if (front.has_save || front.pilots.returning()) && matches!(what, Do::Begin | Do::Lessons) {
                    front.sheet = Sheet::NewPilot(start);
                    continue;
                }
                front.pilots.training = what == Do::Train;
                front.has_save = false;
                front.pilots.message = None;
                let seed = run.seed(time.elapsed());
                begin(&mut life, &mut drift, Career::new(seed));
                *tutor = if start == Start::Lessons { Tutor::start() } else { Tutor::default() };
                *course = default();
                front.sheet = Sheet::None;
                front.retired = false;
                front.saved_day = None;
                next.set(if start == Start::Lessons { Screen::Flight } else { Screen::Docked });
                break;
            }
            Do::Continue if matches!(screen.get(), Screen::Title | Screen::Over) && front.has_save => {
                let Some(root) = run.folder() else { continue };
                let sheet = front.sheet;
                match front.pilots.resume(root, sheet) {
                    Ok(career) => {
                        if let Some(p) = &front.pilots.active { settings.level = p.level; }
                        front.saved_day = Some(career.day);
                        begin(&mut life, &mut drift, career);
                        *tutor = default();
                        *course = default();
                        front.sheet = Sheet::None;
                        next.set(Screen::Docked);
                        break;
                    }
                    Err(e) => {
                        warn!("could not open pilot: {e}");
                        front.troubles.push((Task::Open, e.kind()));
                        front.pilots.message = Some("Could not open this pilot. Check Careers and other open games.");
                    }
                }
            }
            Do::Open(Sheet::Rename | Sheet::Delete | Sheet::Recover) | Do::Browse(_) | Do::Rename | Do::Delete | Do::Recover => {
                front.manage(&run, what);
            }
            Do::Duplicate if docked && !front.pilots.training && front.pilots.writer.is_some() => {
                if let Some(root) = run.folder() && let Some(p) = &front.pilots.active {
                    let line = match crate::profiles::duplicate(root, p, &life.0) {
                        Ok(_) => "Copy saved. You are still flying the original.",
                        Err(e) => {
                            front.troubles.push((Task::Duplicate, e.kind()));
                            "Could not save a copy."
                        }
                    };
                    feedback.notes.write(Note(line.into()));
                }
            }
            Do::Open(sheet) => {
                if sheet == Sheet::Careers {
                    if *screen.get() != Screen::Title { continue; }
                    front.refresh(&run);
                }
                front.sheet = sheet;
                front.copied = None;
                if sheet == Sheet::Chart {
                    front.picked = course.goal.or(course.to);
                }
            }
            Do::Close => front.sheet = match front.sheet {
                Sheet::Rename | Sheet::Delete | Sheet::Recover => Sheet::Careers,
                Sheet::About | Sheet::Settings if *screen.get() == Screen::Flight => Sheet::Pause,
                _ => Sheet::None,
            },
            Do::ToTitle => {
                *tutor = default();
                front.sheet = Sheet::None;
                front.pilots.writer = None;
                front.pilots.active = None;
                front.pilots.training = false;
                settings.level = front.pilots.level;
                front.refresh(&run);
                next.set(Screen::Title);
                break;
            }
            Do::QuitUnsaved => { exit.write(AppExit::Success); break; }
            Do::Quit if !docked => { exit.write(AppExit::Success); break; }
            Do::Launch | Do::Quit | Do::Retire | Do::Retry if docked => {
                let pending = match (what, front.sheet) {
                    (Do::Retry, Sheet::Failed(pending)) => pending,
                    (Do::Launch, _) => Pending::Launch,
                    (Do::Quit, _) => Pending::Quit,
                    (Do::Retire, _) if life.0.may_retire() && !front.pilots.training => Pending::Retire,
                    _ => continue,
                };
                if checkpoint(&life, &mut front, &run, pending) {
                    match pending {
                        Pending::Stay => continue,
                        Pending::Launch => next.set(Screen::Flight),
                        Pending::Quit => { exit.write(AppExit::Success); }
                        Pending::Retire => {
                            front.retired = true;
                            front.has_save = false;
                            next.set(Screen::Over);
                        }
                    }
                    break;
                }
            }
            Do::Desk(d) => front.desk = d,
            Do::Order(order) if docked => feedback.transact(order, &mut life, &drift, &mut front, &run),
            Do::Show(system) => {
                front.sheet = Sheet::Chart;
                front.picked = Some(system);
            }
            Do::Pick(i) => front.picked = Some(i),
            Do::Zoom => front.wide = !front.wide,
            Do::Tab(tab) => front.tab = tab,
            Do::Set(change) => {
                if let Err(e) = front.pilots.change(&run, &mut settings, change) {
                    warn!("could not keep the settings: {e}");
                    front.troubles.push((Task::Settings, e.kind()));
                }
            }
            Do::Plot => {
                // Without a way there the old course stays.
                if let Some(goal) = front.picked.filter(|to| drift.0.route(life.0.system, *to, life.0.ship.range()).is_some_and(|r| r.len() > 1)) {
                    course.plot(&drift.0, life.0.system, Some(goal), life.0.ship.range());
                    feedback.notes.write(Note(format!("Course set for {}, {}.", drift.0.systems[goal].name, course.jumps())));
                    front.sheet = Sheet::None;
                }
            }
            _ => {}
        }
    }
    // A screen transition ends this batch. Its remaining clicks belong to the old screen.
    todo.clear();
}
