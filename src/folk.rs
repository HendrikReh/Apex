//! Who else is out here: the people of the Drift, and the visitors, who are not people.
//! Pure data and rules, so that who fights whom can be tested without flying.

use crate::galaxy::{Galaxy, HOME, Rng};
use bevy::prelude::Component;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Player,
    /// Pirates.
    Raider,
    /// Police.
    Warden,
    /// Traders.
    Hauler,
    /// Headhunters, with a writ on somebody.
    Hunter,
    Smuggler,
    /// The military.
    Muster,
    Reeds,
    Coil,
    Shard,
}

/// What the others hold against the player right now.
#[derive(Clone, Copy, Default, Debug)]
pub struct Quarrel {
    /// Shot at lawful ships in this system.
    pub wanted: bool,
    /// A headhunter has come for the price on the player's head.
    pub writ: bool,
    /// Warm enough for the Shard to feel.
    pub warm: bool,
    /// Wanted so badly that raiders take the player for one of their own.
    pub kin: bool,
}

/// From this price on, a headhunter thinks the trip is worth it.
pub const WORTH_IT: i64 = 400;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiscoveryId { Reeds = 0, Coil = 1, Shard = 2 }

impl DiscoveryId {
    pub const ALL: [Self; 3] = [Self::Reeds, Self::Coil, Self::Shard];
    pub fn slot(self) -> usize { self as usize }
}

impl Side {
    pub fn design(self) -> crate::ships::ShipId {
        use crate::ships::ShipId;
        match self {
            Self::Player => ShipId::Saltwing,
            Self::Raider => ShipId::Burr,
            Self::Warden => ShipId::Lantern,
            Self::Hauler => ShipId::Drayman,
            Self::Hunter => ShipId::Snare,
            Self::Smuggler => ShipId::Moth,
            Self::Muster => ShipId::Rampart,
            Self::Reeds => ShipId::Reeds,
            Self::Coil => ShipId::Coil,
            Self::Shard => ShipId::Shard,
        }
    }

    #[cfg(test)]
    pub const ALL: [Self; 10] = [Self::Player, Self::Raider, Self::Warden, Self::Hauler, Self::Hunter, Self::Smuggler, Self::Muster, Self::Reeds, Self::Coil, Self::Shard];

    /// Which of the three kinds of visitor this is, if it is one.
    pub fn visitor(self) -> Option<DiscoveryId> {
        match self {
            Self::Reeds => Some(DiscoveryId::Reeds),
            Self::Coil => Some(DiscoveryId::Coil),
            Self::Shard => Some(DiscoveryId::Shard),
            _ => None,
        }
    }
    /// Firing on these makes the player wanted.
    pub fn lawful(self) -> bool {
        matches!(self, Self::Hauler | Self::Warden | Self::Muster)
    }
    /// Has a trade to follow and no wish to fight.
    pub fn meek(self) -> bool {
        matches!(self, Self::Hauler | Self::Reeds | Self::Coil)
    }
    pub fn name(self, known: &[u8; 3]) -> &'static str {
        match self {
            Self::Player => "",
            Self::Raider => "Burr, raider",
            Self::Warden => "Lantern, warden",
            Self::Hauler => "Drayman, hauler",
            Self::Hunter => "Snare, headhunter",
            Self::Smuggler => "Moth, unregistered",
            Self::Muster => "Rampart, Muster",
            _ => self.visitor().filter(|k| known[k.slot()] > 0).map_or("Unknown contact", |k| VISITORS[k.slot()].name),
        }
    }
}

/// Would `a` shoot at `b`?
pub fn enemies(a: Side, b: Side, q: Quarrel) -> bool {
    use Side::*;
    let one_way = |a: Side, b: Side| match (a, b) {
        (Raider, Player) => !q.kin,
        (Raider, Warden | Hauler | Hunter | Smuggler | Muster) => true,
        (Warden | Muster, Smuggler) => true,
        (Warden | Muster, Player) => q.wanted,
        (Hunter, Player) => q.writ,
        (Shard, Player) => q.warm,
        (Shard, Raider | Warden | Hauler | Hunter | Smuggler | Muster) => true,
        _ => false,
    };
    one_way(a, b) || one_way(b, a)
}

/// What there is to learn about one kind of visitor. Nobody knows any of it when a career starts.
pub struct Visitor {
    pub name: &'static str,
    pub learned: [&'static str; 3],
}

pub const VISITORS: [Visitor; 3] = [
    Visitor {
        name: "Reeds",
        learned: [
            "Rods in formation, with nothing between them and no crew that anyone has found. Pilots call them the Reeds.",
            "They mean no harm and want none. One shot anywhere near them, and they are gone.",
            "Come close, lie still, and they hum. Whatever the hum is, it fills fuel tanks.",
        ],
    },
    Visitor {
        name: "Coil",
        learned: [
            "A shell that somebody grew, or that grew itself. It trails threads and wanders. Pilots call it the Coil.",
            "It smells water. A crate of cistern ice in your hold brings it over from far away.",
            "It takes one crate of ice and leaves one of memory glass. Where it gets the glass, nobody knows.",
        ],
    },
    Visitor {
        name: "Shard",
        learned: [
            "Black blades around a line of light. The Muster has lost ships to them and will not say how many. Pilots call them the Shard.",
            "They are blind. What they feel is warmth: boost, hot lances, an open throttle.",
            "Throttle down, hold your fire and drift. A few seconds later you are one more cold rock.",
        ],
    },
];

/// Which visitors, if any, frequent a system. Never close to home, and always the same ones.
pub fn haunt(galaxy: &Galaxy, system: usize) -> Option<DiscoveryId> {
    if galaxy.distance(HOME, system) < 9.0 {
        return None;
    }
    let mut rng = Rng::new(galaxy.systems[system].seed ^ 0x5eed_0f_a_517a);
    (rng.unit() < 0.24).then(|| rng.pick(&DiscoveryId::ALL))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarrels_go_both_ways_and_never_inwards() {
        for q in [Quarrel::default(), Quarrel { wanted: true, writ: true, warm: true, kin: true }] {
            for a in Side::ALL {
                assert!(!enemies(a, a, q), "{a:?} fights itself");
                for b in Side::ALL {
                    assert_eq!(enemies(a, b, q), enemies(b, a, q), "{a:?} and {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_quiet_pilot_only_has_raiders_to_fear() {
        for s in Side::ALL {
            assert_eq!(enemies(s, Side::Player, Quarrel::default()), s == Side::Raider, "{s:?}");
        }
    }

    #[test]
    fn raiders_leave_an_outlaw_alone_and_wardens_do_not() {
        let q = Quarrel { wanted: true, kin: true, ..Default::default() };
        assert!(!enemies(Side::Raider, Side::Player, q) && enemies(Side::Raider, Side::Hauler, q));
        assert!(enemies(Side::Warden, Side::Player, q) && enemies(Side::Muster, Side::Player, q));
    }

    #[test]
    fn nobody_ever_fights_the_reeds_or_the_coil() {
        let q = Quarrel { wanted: true, writ: true, warm: true, kin: false };
        for s in Side::ALL {
            assert!(!enemies(s, Side::Reeds, q) && !enemies(s, Side::Coil, q), "{s:?}");
        }
    }

    #[test]
    fn visitors_are_strangers_until_met() {
        for s in [Side::Reeds, Side::Coil, Side::Shard] {
            assert_eq!(s.name(&[0; 3]), "Unknown contact");
            assert_eq!(s.name(&[1; 3]), VISITORS[s.visitor().unwrap().slot()].name);
        }
    }

    #[test]
    fn every_drift_has_all_three_visitors_and_none_near_home() {
        for seed in [1984].into_iter().chain(1..30) {
            let g = Galaxy::new(seed, crate::career::SYSTEMS);
            let mut seen = [0; 3];
            for i in 0..g.systems.len() {
                if let Some(k) = haunt(&g, i) {
                    if seed == 1984 {
                        println!("{i}: {k:?}, order {:.2}", g.systems[i].order);
                    }
                    assert!(g.distance(HOME, i) >= 9.0);
                    seen[k.slot()] += 1;
                }
            }
            assert!(seen.iter().all(|n| *n >= 3), "seed {seed}: {seen:?}");
        }
    }
}
