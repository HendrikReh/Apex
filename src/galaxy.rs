//! The Sallow Drift: a seeded cluster of star systems. Pure data, no engine types.

use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

/// Range of an unmodified jump drive, in light years.
pub const BASE_RANGE: f32 = 7.0;
/// Longest gap the generator leaves between a system and the one it was hung from.
const LINK: f32 = 6.6;
const SPACING: f32 = 2.4;
pub const HOME: usize = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SystemId(pub usize);

/// A saved system number is meaningful only with its generation and seed.
#[derive(Default, Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Generation {
    #[default]
    #[serde(rename = "drift_v1")]
    DriftV1,
}

/// SplitMix64. Small, fast, and stable across versions, so a seed always gives the same Drift.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    #[cfg(test)]
    pub fn state(&self) -> u64 { self.0 }

    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x5A11_0D21_F7C3_9B4D)
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trade {
    Quarry,
    Orchard,
    Foundry,
    Cistern,
    Archive,
    Outpost,
}

impl Trade {
    pub const fn column(self) -> usize {
        match self {
            Self::Quarry => 0, Self::Orchard => 1, Self::Foundry => 2,
            Self::Cistern => 3, Self::Archive => 4, Self::Outpost => 5,
        }
    }

    pub const ALL: [Self; 6] = [Self::Quarry, Self::Orchard, Self::Foundry, Self::Cistern, Self::Archive, Self::Outpost];
    pub fn label(self) -> &'static str {
        match self {
            Self::Quarry => "Quarry",
            Self::Orchard => "Orchard",
            Self::Foundry => "Foundry",
            Self::Cistern => "Cistern",
            Self::Archive => "Archive",
            Self::Outpost => "Outpost",
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            Self::Quarry => "digs ore and salt, buys anything that grows",
            Self::Orchard => "feeds the Drift, short of machinery",
            Self::Foundry => "turns plate into parts, always hungry for salt",
            Self::Cistern => "melts comets for water, drinks its profits",
            Self::Archive => "keeps the records, pays well for comforts",
            Self::Outpost => "makes nothing, needs everything",
        }
    }
}

/// The kinds of station. The oldest ones stand where the law is strongest, everywhere else the trade decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Harbour {
    Spindle,
    Grist,
    Trellis,
    Bellows,
    Carafe,
    Orrery,
    LeanTo,
}

impl Harbour {
    pub const ALL: [Self; 7] = [Self::Spindle, Self::Grist, Self::Trellis, Self::Bellows, Self::Carafe, Self::Orrery, Self::LeanTo];
    /// Name of the model, and of its entry in `solids.json`.
    pub fn file(self) -> &'static str {
        match self {
            Self::Spindle => "spindle",
            Self::Grist => "grist",
            Self::Trellis => "trellis",
            Self::Bellows => "bellows",
            Self::Carafe => "carafe",
            Self::Orrery => "orrery",
            Self::LeanTo => "leanto",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Spindle => "Spindle",
            Self::Grist => "Grist",
            Self::Trellis => "Trellis",
            Self::Bellows => "Bellows",
            Self::Carafe => "Carafe",
            Self::Orrery => "Orrery",
            Self::LeanTo => "Lean-to",
        }
    }
}

/// Surface types have stable shader codes independent of declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum World {
    Temperate,
    Desert,
    Ice,
    Ember,
    Giant,
    Jungle,
    Sulphur,
    Basin,
    Orchid,
}

impl World {
    #[cfg(test)]
    pub const ALL: [Self; 9] = [Self::Temperate, Self::Desert, Self::Ice, Self::Ember, Self::Giant, Self::Jungle, Self::Sulphur, Self::Basin, Self::Orchid];

    pub const fn shader(self) -> u8 {
        match self {
            Self::Temperate => 0,
            Self::Desert => 1,
            Self::Ice => 2,
            Self::Ember => 3,
            Self::Giant => 4,
            Self::Jungle => 5,
            Self::Sulphur => 6,
            Self::Basin => 7,
            Self::Orchid => 8,
        }
    }

    /// The first roll only says how warm a place is. What came of it is up to the seed.
    fn grown(self, seed: u64) -> Self {
        let pick = |from: [Self; 4]| from[(seed >> 13) as usize % 4];
        match self {
            Self::Temperate => pick([Self::Temperate, Self::Temperate, Self::Jungle, Self::Orchid]),
            Self::Desert => pick([Self::Desert, Self::Desert, Self::Sulphur, Self::Basin]),
            Self::Ice => pick([Self::Ice, Self::Ice, Self::Ice, Self::Basin]),
            other => other,
        }
    }
}

#[derive(Clone, Debug)]
pub struct System {
    pub name: String,
    /// Light years from the middle of the Drift.
    pub at: [f32; 3],
    pub trade: Trade,
    /// 0 is lawless, 1 is patrolled everywhere.
    pub order: f32,
    /// Surface temperature of the star in kelvin.
    pub kelvin: f32,
    pub world: World,
    pub ringed: bool,
    /// Drives everything visual in the system.
    pub seed: u64,
}

impl System {
    pub fn order_label(&self) -> &'static str {
        match self.order {
            o if o < 0.2 => "Lawless",
            o if o < 0.45 => "Uneasy",
            o if o < 0.75 => "Watched",
            _ => "Patrolled",
        }
    }
    pub fn harbour(&self) -> Harbour {
        match self.trade {
            _ if self.order >= 0.9 => Harbour::Spindle,
            Trade::Quarry => Harbour::Grist,
            Trade::Orchard => Harbour::Trellis,
            Trade::Foundry => Harbour::Bellows,
            Trade::Cistern => Harbour::Carafe,
            Trade::Archive => Harbour::Orrery,
            Trade::Outpost => Harbour::LeanTo,
        }
    }
    /// Expected raiders on arrival.
    pub fn danger(&self) -> f32 {
        (1.0 - self.order) * 3.2
    }
}

#[derive(Clone, Debug)]
pub struct Galaxy {
    pub systems: Vec<System>,
}

impl Galaxy {
    /// Every system is hung within `LINK` of an earlier one, so the whole
    /// Drift can be reached with the drive the player starts with.
    pub fn new(seed: u64, count: usize) -> Self {
        Self::generate(Generation::default(), seed, count)
    }

    pub fn generate(generation: Generation, seed: u64, count: usize) -> Self {
        match generation { Generation::DriftV1 => Self::drift_v1(seed, count) }
    }

    fn drift_v1(seed: u64, count: usize) -> Self {
        let mut rng = Rng::new(seed);
        let mut names = HashSet::new();
        let mut systems: Vec<System> = Vec::with_capacity(count);
        while systems.len() < count {
            let at = if systems.is_empty() {
                [0.0; 3]
            } else {
                let parent = systems[rng.below(systems.len())].at;
                let turn = rng.range(0.0, std::f32::consts::TAU);
                let reach = rng.range(SPACING, LINK);
                let at = [parent[0] + turn.cos() * reach, parent[1] + rng.range(-1.6, 1.6), parent[2] + turn.sin() * reach];
                if gap(at, parent) > LINK || systems.iter().any(|s| gap(s.at, at) < SPACING) {
                    continue;
                }
                at
            };
            let home = systems.is_empty();
            let name = loop {
                let name = if home { "Underlamp".to_string() } else { name(&mut rng) };
                if names.insert(name.clone()) {
                    break name;
                }
            };
            let far = gap(at, [0.0; 3]);
            let mut system = System {
                name,
                at,
                trade: if home { Trade::Orchard } else { rng.pick(&Trade::ALL) },
                order: if home { 0.95 } else { (1.0 - far / 34.0 + rng.range(-0.3, 0.3)).clamp(0.02, 0.98) },
                kelvin: if home { 5400.0 } else { rng.pick(&[2900.0, 3400.0, 4300.0, 5400.0, 6200.0, 8200.0, 11500.0]) * rng.range(0.94, 1.06) },
                world: if home { World::Temperate } else { rng.pick(&[World::Temperate, World::Desert, World::Ice, World::Ember, World::Giant]) },
                ringed: !home && rng.unit() < 0.35,
                seed: rng.next(),
            };
            if !home {
                system.world = system.world.grown(system.seed);
            }
            systems.push(system);
        }
        Self { systems }
    }

    pub fn distance(&self, a: usize, b: usize) -> f32 {
        gap(self.systems[a].at, self.systems[b].at)
    }

    pub fn in_range(&self, from: usize, range: f32) -> Vec<usize> {
        (0..self.systems.len()).filter(|&i| i != from && self.distance(from, i) <= range).collect()
    }

    /// Fewest jumps from one system to another, both ends included.
    pub fn route(&self, from: usize, to: usize, range: f32) -> Option<Vec<usize>> {
        let mut came = vec![usize::MAX; self.systems.len()];
        came[from] = from;
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            if at == to {
                let mut path = vec![to];
                while *path.last().unwrap() != from {
                    path.push(came[*path.last().unwrap()]);
                }
                path.reverse();
                return Some(path);
            }
            for next in self.in_range(at, range) {
                if came[next] == usize::MAX {
                    came[next] = at;
                    queue.push_back(next);
                }
            }
        }
        None
    }
}

fn gap(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt()
}

/// Place names sound like things a tired surveyor would write down.
fn name(rng: &mut Rng) -> String {
    const FIRST: [&str; 32] = [
        "Ash", "Barrow", "Brine", "Candle", "Cinder", "Copper", "Dun", "Ember", "Fallow", "Farrow", "Gannet", "Gravel", "Hallow", "Heron",
        "Hollow", "Kettle", "Lantern", "Loam", "Marrow", "Mercy", "Nettle", "Otter", "Pewter", "Quarrel", "Rook", "Sallow", "Sorrel",
        "Tallow", "Thistle", "Umber", "Widow", "Wren",
    ];
    const LAST: [&str; 24] = [
        "by", "combe", "cross", "deep", "fall", "fell", "garth", "gate", "holm", "hythe", "mere", "moor", "ness", "reach", "rigg", "scar",
        "stead", "thorpe", "toft", "wake", "ward", "well", "wick", "wold",
    ];
    const ALONE: [&str; 8] = ["Ledger", "Tithe", "Mooring", "Promise", "Respite", "Folly", "Vigil", "Tally"];
    let first = rng.pick(&FIRST);
    match rng.below(10) {
        0 => format!("{first}'s {}", rng.pick(&ALONE)),
        1 => format!("Far {first}{}", rng.pick(&LAST)),
        _ => format!("{first}{}", rng.pick(&LAST)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_world_turns_up_and_home_stays_green() {
        let galaxy = Galaxy::new(1984, 240);
        assert_eq!(galaxy.systems[HOME].world, World::Temperate);
        for kind in [World::Temperate, World::Desert, World::Ice, World::Ember, World::Giant, World::Jungle, World::Sulphur, World::Basin, World::Orchid] {
            assert!(galaxy.systems.iter().any(|s| s.world == kind), "no {kind:?} in the Drift");
        }
    }

    #[test]
    fn every_kind_of_station_can_be_found() {
        for seed in [1984, 1, 2, 3] {
            let g = Galaxy::new(seed, crate::career::SYSTEMS);
            assert_eq!(g.systems[HOME].harbour(), Harbour::Spindle);
            for h in Harbour::ALL {
                let found: Vec<_> = (0..g.systems.len()).filter(|i| g.systems[*i].harbour() == h).collect();
                assert!(found.len() >= 3, "seed {seed}: {} of {h:?}", found.len());
            }
        }
    }

    #[test]
    fn a_seed_always_gives_the_same_drift() {
        let (a, b) = (Galaxy::new(7, 240), Galaxy::new(7, 240));
        assert!(a.systems.iter().zip(&b.systems).all(|(a, b)| a.name == b.name && a.at == b.at && a.seed == b.seed));
        assert_ne!(Galaxy::new(8, 240).systems[5].at, a.systems[5].at);
    }

    #[test]
    fn every_system_can_be_reached_with_the_first_drive() {
        for seed in 0..12 {
            let g = Galaxy::new(seed, 240);
            for to in 0..g.systems.len() {
                let path = g.route(HOME, to, BASE_RANGE).unwrap_or_else(|| panic!("seed {seed}: {to} is cut off"));
                assert!(path.windows(2).all(|w| g.distance(w[0], w[1]) <= BASE_RANGE));
            }
        }
    }

    #[test]
    fn names_are_unique_and_systems_keep_their_distance() {
        let g = Galaxy::new(3, 240);
        assert_eq!(g.systems.iter().map(|s| &s.name).collect::<HashSet<_>>().len(), 240);
        for a in 0..240 {
            assert!((0..a).all(|b| g.distance(a, b) >= SPACING));
        }
    }

    #[test]
    fn home_is_safe() {
        assert!((0..20).all(|seed| Galaxy::new(seed, 40).systems[HOME].order > 0.9));
    }
}

#[cfg(test)]
mod compatibility {
    use super::*;

    #[derive(Deserialize)]
    struct Sample {
        seed: u64, index: usize, id: u64, name: String, world: String, trade: String,
        at: [f32; 3], order: f32, route: Vec<usize>,
    }

    fn matches(g: &Galaxy, sample: &Sample) -> bool {
        let s = &g.systems[sample.index];
        s.seed == sample.id && s.name == sample.name && format!("{:?}", s.world) == sample.world && s.trade.label() == sample.trade
            && s.at.iter().zip(sample.at).all(|(a, b)| (a - b).abs() < 0.0001)
            && (s.order - sample.order).abs() < 0.00001
            && g.route(HOME, sample.index, BASE_RANGE).as_ref() == Some(&sample.route)
    }

    #[test]
    fn historical_systems_keep_their_identity_and_routes() {
        let rows: Vec<Sample> = serde_json::from_str(include_str!("../tests/fixtures/galaxies.json")).unwrap();
        assert_eq!(rows.len(), 6);
        for mut sample in rows {
            let g = Galaxy::new(sample.seed, crate::career::SYSTEMS);
            assert!(matches(&g, &sample), "seed {} index {}", sample.seed, sample.index);
            sample.id ^= 1;
            assert!(!matches(&g, &sample));
        }
    }
}

#[cfg(test)]
mod catalogue_compatibility {
    use super::*;

    #[test]
    fn world_and_trade_numbers_are_explicit() {
        use World::*;
        let historical = [Temperate, Desert, Ice, Ember, Giant, Jungle, Sulphur, Basin, Orchid];
        assert_eq!(World::ALL.len(), historical.len());
        for (code, world) in historical.into_iter().enumerate() {
            assert_eq!(world.shader() as usize, code, "{world:?}");
        }
        assert_eq!(Trade::ALL.map(Trade::column), [0, 1, 2, 3, 4, 5]);
    }
}
