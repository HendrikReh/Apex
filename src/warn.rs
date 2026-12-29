//! What is wrong with the ship right now, in plain words. One list for everyone who has to say it, so that nobody contradicts the gauges.

/// Below this share of its hull a ship is in trouble. Bars and lamps turn red here as well.
pub const FAILING: f32 = 0.35;
/// Lances that shut down work again below this heat.
pub const COOLED: f32 = 0.33;
/// Without a course, this much of a full tank counts as low.
const LOW: f32 = 0.25;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Warning {
    HullFailing,
    ShieldDown,
    /// Seconds until the lances fire again.
    Hot(f32),
    LowFuel,
    /// Not a worry, but good to know when to turn back into a fight.
    ShieldCharging,
}

/// What the gauges say. Shares run from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Gauges {
    pub hull: f32,
    pub shield: f32,
    /// Seconds until the shield starts to come back.
    pub rest: f32,
    pub heat: f32,
    pub jammed: bool,
    /// Heat lost in a second.
    pub cooling: f32,
    /// Fuel and a full tank, in light years.
    pub fuel: f32,
    pub tank: f32,
    /// How far the next jump on the course goes, if there is a course.
    pub leg: Option<f32>,
}

/// Everything that is true at this moment, the worst first.
pub fn warnings(g: &Gauges) -> Vec<Warning> {
    let charging = g.rest <= 0.0 && g.shield < 0.999;
    // Same measure as `Career::can_jump`.
    let low = g.leg.map_or(g.fuel < g.tank * LOW, |leg| leg > g.fuel + 1e-3);
    [
        (g.hull < FAILING, Warning::HullFailing),
        (g.shield <= 0.0 && !charging, Warning::ShieldDown),
        (g.jammed, Warning::Hot(((g.heat - COOLED) / g.cooling).max(0.0))),
        (low, Warning::LowFuel),
        (charging, Warning::ShieldCharging),
    ]
    .into_iter()
    .filter_map(|(so, what)| so.then_some(what))
    .collect()
}

impl Warning {
    /// As many as can be true at once. A shield cannot be down and charging.
    pub const MOST: usize = 4;

    pub fn text(self) -> String {
        match self {
            Self::HullFailing => "Hull failing".into(),
            Self::ShieldDown => "Shield down".into(),
            Self::Hot(left) => format!("Lances too hot. {:.0}", left.ceil().max(1.0)),
            Self::LowFuel => "Low on fuel".into(),
            Self::ShieldCharging => "Shield charging".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FINE: Gauges = Gauges { hull: 1.0, shield: 1.0, rest: 0.0, heat: 0.0, jammed: false, cooling: 0.22, fuel: 7.0, tank: 7.0, leg: None };

    #[test]
    fn a_ship_in_order_has_nothing_to_say() {
        assert_eq!(warnings(&FINE), []);
        // Warm is not too hot, scratched is not failing, and a shield under fire is neither down nor charging.
        assert_eq!(warnings(&Gauges { heat: 0.95, hull: FAILING, shield: 0.4, rest: 2.0, ..FINE }), []);
    }

    #[test]
    fn lances_count_down_to_the_moment_they_fire_again() {
        let mut g = Gauges { heat: 1.0, jammed: true, ..FINE };
        let Some(Warning::Hot(left)) = warnings(&g).first().copied() else { panic!("no warning") };
        assert!((left - 0.67 / 0.22).abs() < 1e-3);
        assert_eq!(Warning::Hot(left).text(), "Lances too hot. 4");
        // A better radiator is worth its money.
        g.cooling *= 1.9;
        assert!(matches!(warnings(&g)[..], [Warning::Hot(sooner)] if sooner < left * 0.6));
        // Never says zero while they are still shut down.
        assert_eq!(Warning::Hot(0.0).text(), "Lances too hot. 1");
    }

    #[test]
    fn a_shield_goes_down_comes_back_and_falls_silent() {
        let at = |shield: f32, rest: f32| warnings(&Gauges { shield, rest, ..FINE });
        assert_eq!(at(0.0, 4.0), [Warning::ShieldDown]);
        assert_eq!(at(0.0, 0.0), [Warning::ShieldCharging]);
        assert_eq!(at(0.6, -3.0), [Warning::ShieldCharging]);
        assert_eq!(at(1.0, -8.0), []);
        // Hit again on the way up.
        assert_eq!(at(0.0, 3.9), [Warning::ShieldDown]);
    }

    #[test]
    fn fuel_is_low_when_the_next_jump_is_too_far() {
        let at = |fuel: f32, leg: Option<f32>| warnings(&Gauges { fuel, leg, ..FINE });
        assert_eq!(at(3.0, Some(3.2)), [Warning::LowFuel]);
        assert_eq!(at(3.2, Some(3.2)), []);
        // Little is enough for a short hop.
        assert_eq!(at(1.0, Some(0.8)), []);
        assert_eq!(at(1.0, None), [Warning::LowFuel]);
        assert_eq!(at(1.8, None), []);
    }

    #[test]
    fn the_worst_comes_first_and_there_is_room_for_all() {
        let mut most = 0;
        for rest in [-1.0, 3.0] {
            let all = warnings(&Gauges { hull: 0.1, shield: 0.0, rest, heat: 0.9, jammed: true, fuel: 0.0, ..FINE });
            assert_eq!(all[0], Warning::HullFailing);
            most = most.max(all.len());
        }
        assert_eq!(most, Warning::MOST);
    }
}
