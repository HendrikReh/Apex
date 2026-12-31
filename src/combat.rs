//! Live ship condition and weapon timing. Pilots supply commands and read the results.

use bevy::{math::Vec3, prelude::Component};
use crate::{career::{OwnedShip, Fitting}, ships::ShipId, folk::Side, warn::COOLED};

#[derive(Clone, Copy)]
pub enum Loadout<'a> {
    Stock(ShipId),
    Owned(&'a OwnedShip),
}

impl Loadout<'_> {
    pub fn id(self) -> ShipId {
        match self { Self::Stock(id) => id, Self::Owned(ship) => ship.design_id() }
    }
}

#[derive(Component)]
pub struct Ship {
    hull: f32,
    hull_max: f32,
    shield: f32,
    shield_max: f32,
    radius: f32,
    /// 0 to 1. At 1 the lances shut down until they cool to a third.
    heat: f32,
    jammed: bool,
    cooling: f32,
    damage: f32,
    muzzles: &'static [Vec3],
    next: usize,
    reload: f32,
    cooldown: f32,
    /// Seconds until the shield starts to come back.
    rest: f32,
    skill: f32,
    struck_by: Option<Side>,
}

impl Ship {
    pub fn new(loadout: Loadout, skill: f32) -> Self {
        let design = loadout.id().design();
        let owned = match loadout { Loadout::Stock(_) => None, Loadout::Owned(ship) => Some(ship) };
        let fitted = |f| owned.map_or(0, |ship| ship.fitted(f)) as f32;
        let shield_max = (design.shield + design.shield_skill * skill) * (1.0 + 0.5 * fitted(Fitting::Shield));
        Self {
            hull: design.hull * owned.map_or(1.0, OwnedShip::stored_hull),
            hull_max: design.hull,
            shield: shield_max,
            shield_max,
            radius: design.radius,
            heat: 0.0,
            jammed: false,
            cooling: 0.22 * (1.0 + 0.45 * fitted(Fitting::Radiator)),
            damage: (design.damage + design.damage_skill * skill) * (1.0 + 0.33 * fitted(Fitting::Lance)),
            muzzles: design.muzzles,
            next: 0,
            reload: design.reload,
            cooldown: 0.0,
            rest: 0.0,
            skill,
            struck_by: None,
        }
    }

    pub fn hull_share(&self) -> f32 { (self.hull / self.hull_max).clamp(0.0, 1.0) }
    pub fn shield_share(&self) -> f32 { if self.shield_max > 0.0 { self.shield / self.shield_max } else { 0.0 } }
    pub fn destroyed(&self) -> bool { self.hull <= 0.0 }
    pub fn heat(&self) -> f32 { self.heat }
    pub fn jammed(&self) -> bool { self.jammed }
    pub fn cooling(&self) -> f32 { self.cooling }
    pub fn rest(&self) -> f32 { self.rest }
    pub fn radius(&self) -> f32 { self.radius }
    pub fn damage(&self) -> f32 { self.damage }
    pub fn skill(&self) -> f32 { self.skill }
    pub fn struck_by(&self) -> Option<Side> { self.struck_by }

    pub fn toughen(&mut self) {
        self.hull_max *= 1.9;
        self.shield_max *= 1.6;
        (self.hull, self.shield) = (self.hull_max, self.shield_max);
    }

    pub fn reinforce_shield(&mut self, capacity: f32) {
        self.shield_max = capacity;
        self.shield = capacity;
    }

    pub fn drain_shield(&mut self) { self.shield = 0.0; self.rest = 4.0; }
    pub fn damage_hull(&mut self, amount: f32) { self.hull -= amount; }
    pub fn overheat(&mut self) { self.heat = 1.0; self.jammed = true; }

    /// Return the local muzzle for one shot. Only continuous fire carries a fractional cooldown forward.
    pub fn fire(&mut self, trigger: bool, dt: f32) -> Option<Vec3> {
        if self.cooldown > 0.0 { self.cooldown -= dt; }
        if !trigger || self.jammed || self.muzzles.is_empty() {
            self.cooldown = self.cooldown.max(0.0);
            return None;
        }
        if self.cooldown > 0.0 { return None; }
        self.cooldown += self.reload;
        let muzzle = self.muzzles[self.next % self.muzzles.len()];
        self.next += 1;
        self.heat += 0.032;
        self.jammed = self.heat >= 1.0;
        Some(muzzle)
    }

    /// The shield takes a hit first. Return whether it stopped all the damage.
    pub fn hurt(&mut self, damage: f32, by: Option<Side>) -> bool {
        let soaked = damage.min(self.shield);
        self.shield -= soaked;
        self.hull -= damage - soaked;
        self.rest = 4.0;
        self.struck_by = by.or(self.struck_by);
        soaked >= damage
    }

    /// A hard crash goes through the bones of the ship. The shield stops half of it at best.
    pub fn crash(&mut self, damage: f32) {
        self.hurt(damage * 0.5, None);
        self.hull -= damage * 0.5;
    }

    pub fn recover(&mut self, dt: f32) {
        self.rest = (self.rest - dt).max(0.0);
        if self.rest == 0.0 {
            self.shield = (self.shield + self.shield_max * 0.10 * dt).min(self.shield_max);
        }
        self.heat = (self.heat - self.cooling * dt).max(0.0);
        if self.heat < COOLED { self.jammed = false; }
    }
}

#[cfg(test)]
impl Ship {
    pub fn hull(&self) -> f32 { self.hull }
    pub fn shield(&self) -> f32 { self.shield }
    pub fn fired(&self) -> usize { self.next }
    pub fn cooldown(&self) -> f32 { self.cooldown }
    pub fn ready_lance(&mut self, heat: f32) {
        self.reload = 0.11;
        self.heat = heat;
        self.cooldown = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damage_and_recovery_need_no_world() {
        let mut ship = Ship::new(Loadout::Stock(ShipId::Saltwing), 1.0);
        assert!(ship.hurt(20.0, Some(Side::Hunter)));
        assert!(!ship.hurt(70.0, None));
        assert_eq!((ship.shield_share(), ship.hull_share()), (0.0, 0.9));
        assert_eq!(ship.struck_by(), Some(Side::Hunter));
        ship.recover(3.0);
        assert_eq!(ship.shield_share(), 0.0);
        ship.recover(1.0);
        assert_eq!(ship.shield_share(), 0.1);
        assert_eq!(Ship::new(Loadout::Stock(ShipId::Reeds), 0.0).shield_share(), 0.0);
    }

    #[test]
    fn a_shield_stops_no_more_than_half_a_crash() {
        let mut ship = Ship::new(Loadout::Stock(ShipId::Saltwing), 1.0);
        ship.crash(56.0);
        assert_eq!((ship.shield(), ship.hull(), ship.rest()), (52.0, 72.0, 4.0));
        ship.drain_shield();
        ship.crash(40.0);
        assert_eq!((ship.shield(), ship.hull()), (0.0, 32.0));
    }

    #[test]
    fn a_hot_lance_cannot_bank_fire() {
        let mut ship = Ship::new(Loadout::Stock(ShipId::Burr), 0.5);
        ship.overheat();
        assert_eq!(ship.fire(true, 5.0), None);
        ship.recover(5.0);
        assert!(ship.fire(true, 0.01).is_some());
        assert!(ship.fire(true, 0.01).is_none());
    }
}
