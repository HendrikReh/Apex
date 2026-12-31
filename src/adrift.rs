//! What drifts through a system besides ships: rocks, satellites and wrecks. Only says what is where, so a test can check that the way in stays free.

use crate::{
    flight::LANE,
    galaxy::{Rng, System, Trade},
};
use bevy::prelude::*;

/// Where a ship comes out of a jump.
pub const ARRIVAL: Vec3 = Vec3::new(500.0, 260.0, -4200.0);
/// Nothing solid closer than this to the way from there to the station.
const BERTH: f32 = 130.0;

/// What a rock is made of, and how it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grain {
    /// Plain rock.
    Grit,
    /// Old and grey, bowls on bowls.
    Cratered,
    /// Metal that was molten once.
    Iron,
    /// Long and full of holes.
    Pumice,
    /// A heap that never became one rock.
    Rubble,
    /// Ice, split along its grain.
    Crystal,
}

impl Grain {
    pub const ALL: [Self; 6] = [Self::Grit, Self::Cratered, Self::Iron, Self::Pumice, Self::Rubble, Self::Crystal];
    pub fn files(self) -> &'static [&'static str] {
        match self {
            Self::Grit => &["rock_0", "rock_1", "rock_2", "rock_3"],
            Self::Cratered => &["cratered_0", "cratered_1"],
            Self::Iron => &["iron_0", "iron_1"],
            Self::Pumice => &["pumice_0", "pumice_1"],
            Self::Rubble => &["rubble_0", "rubble_1"],
            Self::Crystal => &["crystal_0", "crystal_1"],
        }
    }
    /// Long rocks are hit in the middle, not beside it.
    fn girth(self) -> f32 {
        match self {
            Self::Pumice => 0.62,
            Self::Crystal => 0.80,
            Self::Rubble => 0.92,
            _ => 1.0,
        }
    }
    /// The rock most of a system's field is made of. People settle where there is something to dig.
    pub fn of(system: &System) -> Self {
        match system.trade {
            Trade::Quarry => Self::Iron,
            Trade::Cistern => Self::Crystal,
            _ => [Self::Grit, Self::Cratered, Self::Pumice, Self::Rubble][(system.seed >> 7) as usize % 4],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Lump {
    pub grain: Grain,
    pub shape: usize,
    pub at: Vec3,
    pub turn: Quat,
    pub size: f32,
    pub spin: Vec3,
    /// Small stones that keep it company: where, in radii, and how large in metres.
    pub crumbs: Vec<(Vec3, f32)>,
}

impl Lump {
    /// How far from its middle it is solid.
    pub fn radius(&self) -> f32 {
        self.size * self.grain.girth()
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Craft {
    Relay,
    Eye,
    Needle,
    Ward,
    Hulk,
    Stern,
}

impl Craft {
    pub const ALL: [Self; 6] = [Self::Relay, Self::Eye, Self::Needle, Self::Ward, Self::Hulk, Self::Stern];
    pub fn file(self) -> &'static str {
        match self {
            Self::Relay => "relay",
            Self::Eye => "eye",
            Self::Needle => "needle",
            Self::Ward => "ward",
            Self::Hulk => "hulk",
            Self::Stern => "stern",
        }
    }
    pub fn scale(self) -> f32 {
        if self.wreck() { 1.0 } else { 1.5 }
    }
    /// Solid in the middle. Wings and booms give way.
    pub fn radius(self) -> f32 {
        match self {
            Self::Relay => 7.0,
            Self::Eye => 7.5,
            Self::Needle => 6.0,
            Self::Ward => 4.5,
            Self::Hulk => 8.0,
            Self::Stern => 6.0,
        }
    }
    pub fn wreck(self) -> bool {
        matches!(self, Self::Hulk | Self::Stern)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Relic {
    pub craft: Craft,
    pub at: Vec3,
    pub turn: Quat,
    pub spin: Vec3,
}

/// How far a point is from the way in: out of the jump, to the mouth of the lane, down to the station.
fn off_course(p: Vec3) -> f32 {
    let along = |a: Vec3, b: Vec3| p.distance(a + (b - a) * ((p - a).dot(b - a) / a.distance_squared(b)).clamp(0.0, 1.0));
    along(ARRIVAL, LANE).min(along(LANE, Vec3::ZERO))
}

/// The same system always has the same rocks.
pub fn rocks(system: &System) -> Vec<Lump> {
    let mut rng = Rng::new(system.seed ^ 0xA57E);
    let mut kind = Rng::new(system.seed ^ 0x57E4);
    let common = Grain::of(system);
    let heading = rng.range(0.0, std::f32::consts::TAU);
    let middle = Vec3::new(heading.cos(), rng.range(-0.15, 0.15), heading.sin()) * rng.range(3200.0, 4600.0);
    let along = middle.cross(Vec3::Y).normalize();
    let mut all = vec![];
    for _ in 0..rng.below(120) + 130 {
        let t = rng.range(-1.0, 1.0);
        let scatter = Vec3::new(rng.range(-1.0, 1.0), rng.range(-0.5, 0.5), rng.range(-1.0, 1.0)) * 620.0;
        let at = middle + along * t * 3400.0 - middle.normalize() * t * t * 900.0 + scatter;
        let size = 4.0 + 70.0 * rng.unit().powi(4) + 9.0 * rng.unit();
        let turn = Quat::from_euler(EulerRot::XYZ, rng.range(0.0, 6.3), rng.range(0.0, 6.3), rng.range(0.0, 6.3));
        let spin = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * 1.6 / size.sqrt() * 0.12;
        let grain = if kind.unit() < 0.8 { common } else { kind.pick(&[Grain::Grit, Grain::Cratered, Grain::Rubble, common]) };
        let shape = kind.below(grain.files().len());
        let crumbs = if size > 18.0 { 12 + kind.below(14) } else { 0 };
        let crumbs = (0..crumbs)
            .map(|_| {
                let out = Vec3::new(kind.range(-1.0, 1.0), kind.range(-1.0, 1.0), kind.range(-1.0, 1.0)).normalize_or(Vec3::Y);
                (out * (1.08 + 0.9 * kind.unit().powi(2)), 0.4 + 2.1 * kind.unit().powi(2))
            })
            .collect();
        let lump = Lump { grain, shape, at, turn, size, spin, crumbs };
        if off_course(at) > lump.size + BERTH {
            all.push(lump);
        }
    }
    all
}

/// Satellites beside the way in, and what is left of ships where nobody looks after it. Panels face the star.
pub fn relics(system: &System, to_sun: Vec3) -> Vec<Relic> {
    let mut rng = Rng::new(system.seed ^ 0x0B17);
    let mut crafts = vec![];
    if system.order > 0.45 || rng.unit() < 0.5 {
        crafts.push(Craft::Relay);
    }
    if system.order > 0.6 {
        crafts.push(Craft::Ward);
    }
    if system.trade == Trade::Archive || rng.unit() < 0.2 {
        crafts.push(Craft::Eye);
    }
    if rng.unit() < 0.3 {
        crafts.push(Craft::Needle);
    }
    if rng.unit() < if system.order < 0.45 { 0.75 } else { 0.10 } {
        crafts.push(Craft::Hulk);
    }
    let way = LANE - ARRIVAL;
    let across = way.cross(Vec3::Y).normalize();
    let count = crafts.len() as f32;
    let mut all = vec![];
    for (i, craft) in crafts.into_iter().enumerate() {
        let side = if (i % 2 == 0) == (system.seed & 1 == 0) { 1.0 } else { -1.0 };
        let share = 0.16 + 0.76 * (i as f32 + rng.range(0.2, 0.8)) / count;
        let at = ARRIVAL + way * share + across * side * rng.range(150.0, 260.0) + Vec3::Y * rng.range(-60.0, 70.0);
        if craft.wreck() {
            let turn = |rng: &mut Rng| Quat::from_euler(EulerRot::XYZ, rng.range(0.0, 6.3), rng.range(0.0, 6.3), rng.range(0.0, 6.3));
            let spin = |rng: &mut Rng| Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * 0.05;
            all.push(Relic { craft, at, turn: turn(&mut rng), spin: spin(&mut rng) });
            // It broke in two, and the halves have not got far.
            let apart = (across * side + Vec3::new(rng.range(-0.5, 0.5), rng.range(-0.6, 0.6), rng.range(-0.5, 0.5))) * rng.range(38.0, 60.0);
            all.push(Relic { craft: Craft::Stern, at: at + apart, turn: turn(&mut rng), spin: spin(&mut rng) });
        } else {
            let nose = Quat::from_axis_angle(to_sun, rng.range(0.0, std::f32::consts::TAU)) * to_sun.any_orthonormal_vector();
            all.push(Relic { craft, at, turn: Transform::default().looking_to(nose, to_sun).rotation, spin: to_sun * 0.012 * side });
        }
    }
    all
}

/// Where the wreck lies, if there is one.
pub fn wreck(system: &System) -> Option<Vec3> {
    relics(system, Vec3::Y).iter().find(|r| r.craft == Craft::Hulk).map(|r| r.at)
}

/// Where its cargo drifts, and how many crates. Whoever took the ship apart could not carry everything, but somebody may have been here since.
pub fn salvage(system: &System, rng: &mut Rng) -> Option<(Vec3, usize)> {
    let at = wreck(system)?;
    (rng.unit() < 0.6).then(|| (at + Vec3::Y * 26.0, 1 + rng.below(3)))
}

#[cfg(test)]
pub(crate) fn clear_of_the_way(system: &System) {
    let rocks = rocks(system).into_iter().map(|r| (r.at, r.size));
    let relics = relics(system, Vec3::X).into_iter().map(|r| (r.at, r.craft.radius() * r.craft.scale()));
    for (at, radius) in rocks.chain(relics) {
        assert!(off_course(at) > radius + 60.0, "{}: something {radius:.0} m wide is {:.0} m from the way in", system.name, off_course(at));
        assert!(at.length() > radius + 500.0, "{}: something stands at the station", system.name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{career::SYSTEMS, galaxy::Galaxy};

    #[test]
    fn nothing_solid_stands_in_the_way() {
        for system in &Galaxy::new(1984, SYSTEMS).systems { clear_of_the_way(system); }
    }

    #[test]
    fn every_kind_of_rock_and_craft_turns_up_somewhere() {
        let galaxy = Galaxy::new(1984, SYSTEMS);
        for grain in Grain::ALL {
            assert!(galaxy.systems.iter().any(|s| Grain::of(s) == grain), "no field of {grain:?}");
        }
        for craft in Craft::ALL {
            assert!(galaxy.systems.iter().any(|s| relics(s, Vec3::X).iter().any(|r| r.craft == craft)), "no {craft:?}");
        }
    }

    #[test]
    fn wrecks_lie_where_nobody_keeps_order() {
        let galaxy = Galaxy::new(1984, SYSTEMS);
        let share = |wild: bool| {
            let some: Vec<_> = galaxy.systems.iter().filter(|s| (s.order < 0.45) == wild).collect();
            some.iter().filter(|s| wreck(s).is_some()).count() as f32 / some.len() as f32
        };
        assert!(share(true) > share(false) * 2.0, "{} against {}", share(true), share(false));
    }
}
