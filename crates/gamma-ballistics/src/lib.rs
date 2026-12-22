pub mod browse;
pub mod catalog;
mod loadout;
mod mutant;
pub mod realistic;
mod stalker;
mod ttk;

pub use loadout::{Loadout, Resolved, Silencer};
pub use mutant::{mutant_bones, mutant_hit, speed_factor, MutantHit, MutantTarget};
pub use stalker::{
    stalker_hit, Faction, HitKind, StalkerBone, StalkerHit, StalkerTarget, ARM_REROLL,
};
pub use ttk::{mutant_ttk, stalker_engagement, Engagement, EngagementHit, Ttk, MAX_HITS};

use gamma_data::Snapshot;

#[derive(Debug, Clone, PartialEq)]
pub struct Conditions {
    pub distance: f64,
    pub difficulty: u8,
    pub hit_pwr_modif: f64,
    pub leg_meta: bool,
}

impl Default for Conditions {
    fn default() -> Self {
        Conditions {
            distance: 50.0,
            difficulty: 3,
            hit_pwr_modif: 1.0,
            leg_meta: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Base,
    Add,
    Mul,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Factor {
    pub label: &'static str,
    pub value: f64,
    pub op: Op,
}

impl Factor {
    pub fn base(label: &'static str, value: f64) -> Self {
        Factor {
            label,
            value,
            op: Op::Base,
        }
    }
    pub fn add(label: &'static str, value: f64) -> Self {
        Factor {
            label,
            value,
            op: Op::Add,
        }
    }
    pub fn mul(label: &'static str, value: f64) -> Self {
        Factor {
            label,
            value,
            op: Op::Mul,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    UnknownWeapon(String),
    UnknownAmmo(String),
    UnknownSilencer(String),
    UnknownProfile(String),
    UnknownMonster(String),
    UnknownBone(String),
    MissingArmor { profile: String, bone: String },
    BadDifficulty(u8),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::UnknownWeapon(s) => write!(f, "unknown weapon {s}"),
            Error::UnknownAmmo(s) => write!(f, "unknown ammo {s}"),
            Error::UnknownSilencer(s) => write!(f, "unknown silencer {s}"),
            Error::UnknownProfile(s) => write!(f, "unknown armor profile {s}"),
            Error::UnknownMonster(s) => write!(f, "unknown monster {s}"),
            Error::UnknownBone(s) => write!(f, "unknown bone {s}"),
            Error::MissingArmor { profile, bone } => write!(f, "no armor for {bone} in {profile}"),
            Error::BadDifficulty(d) => write!(f, "difficulty must be 1-4, got {d}"),
        }
    }
}

impl std::error::Error for Error {}

pub fn muzzle_velocity(r: &Resolved) -> f64 {
    let sil_v = r
        .attached_silencer
        .map(|(sl, _)| sl.bullet_speed_k)
        .unwrap_or(1.0);
    r.bullet_speed * r.ammo.k_bullet_speed * sil_v
}

pub fn bullet_arrives(s: &Snapshot, r: &Resolved, distance: f64) -> bool {
    distance <= r.weapon.fire_distance * r.ammo.k_dist.unwrap_or(1.0)
        && speed_factor(s, muzzle_velocity(r), distance) > 0.0
}

pub(crate) fn f32r(x: f64) -> f64 {
    x as f32 as f64
}

pub(crate) fn gbo_falloff(distance: f64, air: f64) -> f64 {
    1.0 + distance / 200.0 * (air * 0.5 / (1.0 - air + 0.1))
}

pub(crate) fn barrel_corr(b: f64) -> f64 {
    ((130.0 - 1.12 * b) * (b * 1.12) / 100.0).min(1.0)
}

pub(crate) fn difficulty_mult(s: &Snapshot, d: u8) -> Result<f64, Error> {
    s.gbo
        .difficulty_multiplier
        .get(&d)
        .copied()
        .ok_or(Error::BadDifficulty(d))
}
