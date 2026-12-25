use crate::Error;
use gamma_data::{Ammo, Snapshot, Weapon};
use std::borrow::Cow;

#[derive(Debug, Clone, PartialEq)]
pub struct Silencer {
    pub section: String,
    pub condition: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Loadout {
    pub weapon: String,
    pub ammo: String,
    pub barrel: f64,
    pub silencer: Option<Silencer>,
    pub converted: bool,
}

impl Loadout {
    pub fn new(weapon: &str, ammo: &str) -> Self {
        Loadout {
            weapon: weapon.into(),
            ammo: ammo.into(),
            barrel: 1.0,
            silencer: None,
            converted: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Resolved<'a> {
    pub section: &'a str,
    pub parent: &'a str,
    pub weapon: Cow<'a, Weapon>,
    pub ammo: &'a Ammo,
    pub ammo_section: &'a str,
    pub hit_power_base: f64,
    pub hit_power_engine: f64,
    pub bullet_speed: f64,
    pub ap_modifier: f64,
    pub ammo_class: Vec<String>,
    pub attached_silencer: Option<(&'a gamma_data::Silencer, f64)>,
    pub integrated_silencer: bool,
    pub sniper: bool,
    pub barrel: f64,
}

impl<'a> Resolved<'a> {
    pub fn new(s: &'a Snapshot, l: &'a Loadout) -> Result<Resolved<'a>, Error> {
        let (stats_key, stock) = match s.weapons.get_key_value(&l.weapon) {
            Some((k, w)) => (k.as_str(), w),
            None => {
                let p = s
                    .weapon_aliases
                    .get(&l.weapon)
                    .ok_or_else(|| Error::UnknownWeapon(l.weapon.clone()))?;
                let (k, w) = s
                    .weapons
                    .get_key_value(p)
                    .ok_or_else(|| Error::UnknownWeapon(p.clone()))?;
                (k.as_str(), w)
            }
        };
        let parent = if stats_key != l.weapon {
            stats_key
        } else {
            stock.parent_section.as_deref().unwrap_or(stats_key)
        };
        let (ammo_section, ammo) = s
            .ammo
            .get_key_value(&l.ammo)
            .ok_or_else(|| Error::UnknownAmmo(l.ammo.clone()))?;

        let weapon = match stock.conversion_for(&l.ammo) {
            Some(c) if l.converted => Cow::Owned(stock.converted(c)),
            _ => Cow::Borrowed(stock),
        };

        let mut hit_power_base = stock.hit_power.first().copied().unwrap_or(0.0);
        if l.weapon.contains("wpn_toz106") {
            hit_power_base = 0.8;
        }

        let attached_silencer = match &l.silencer {
            Some(sil) if weapon.silencer_status == 2 => {
                let data = s
                    .silencers
                    .get(&sil.section)
                    .ok_or_else(|| Error::UnknownSilencer(sil.section.clone()))?;
                Some((data, sil.condition.clamp(0.0, 1.0)))
            }
            _ => None,
        };

        Ok(Resolved {
            section: l.weapon.as_str(),
            parent,
            ammo,
            ammo_section,
            hit_power_base,
            hit_power_engine: weapon.hit_power.first().copied().unwrap_or(0.0),
            bullet_speed: weapon.bullet_speed,
            ap_modifier: weapon.ap_modifier,
            ammo_class: weapon.ammo_class.clone(),
            integrated_silencer: s.gbo.integrated_silencer.iter().any(|w| w == parent),
            sniper: s.gbo.snipers.iter().any(|w| w == parent),
            attached_silencer,
            barrel: l.barrel.clamp(0.0, 1.0),
            weapon,
        })
    }

    pub fn permanent_silencer(&self) -> bool {
        self.weapon.silencer_status == 1
    }

    pub fn gbo_silenced(&self) -> bool {
        self.attached_silencer.is_some() || self.permanent_silencer() || self.integrated_silencer
    }

    pub fn ammo_fits(&self) -> bool {
        self.ammo_class.iter().any(|a| a == self.ammo_section)
    }

    pub fn pellets(&self) -> u32 {
        self.ammo.buck_shot.max(1)
    }

    pub fn latches_leg_meta(&self) -> bool {
        const AMMO: &[&str] = &[
            "ammo_7.92x33_ap",
            "ammo_7.92x33_ap_bad",
            "ammo_7.92x33_fmj",
            "ammo_7.92x33_fmj_bad",
            "ammo_7.62x54_7h1",
            "ammo_7.62x54_7h1_bad",
            "ammo_7.62x54_ap",
            "ammo_7.62x54_ap_bad",
            "ammo_7.62x54_7h14",
            "ammo_7.62x54_7h14_bad",
            "ammo_magnum_300",
            "ammo_magnum_300_bad",
            "ammo_50_bmg",
            "ammo_50_bmg_bad",
            "ammo_gauss",
            "ammo_gauss_bad",
        ];
        const WPN: &[&str] = &[
            "wpn_l96a1",
            "wpn_mk14",
            "wpn_remington700",
            "wpn_m40_cw",
            "wpn_wa2000",
        ];
        AMMO.contains(&self.ammo_section) || WPN.contains(&self.section)
    }
}
