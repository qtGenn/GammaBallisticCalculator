use crate::{
    barrel_corr, bullet_arrives, difficulty_mult, f32r, gbo_falloff, Conditions, Error, Factor,
    Resolved,
};
use gamma_data::Snapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Faction {
    #[default]
    Other,
    Bandit,
    Monolith,
    Greh,
    Isg,
    Zombied,
}

impl Faction {
    pub const ALL: [Faction; 6] = [
        Faction::Other,
        Faction::Bandit,
        Faction::Monolith,
        Faction::Greh,
        Faction::Isg,
        Faction::Zombied,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Faction::Other => "Other",
            Faction::Bandit => "Bandit",
            Faction::Monolith => "Monolith",
            Faction::Greh => "Sin",
            Faction::Isg => "ISG",
            Faction::Zombied => "Zombified",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Faction::Other => "other",
            Faction::Bandit => "bandit",
            Faction::Monolith => "monolith",
            Faction::Greh => "greh",
            Faction::Isg => "isg",
            Faction::Zombied => "zombied",
        }
    }

    pub fn from_community(c: &str) -> Faction {
        match c {
            "bandit" => Faction::Bandit,
            "monolith" => Faction::Monolith,
            "greh" => Faction::Greh,
            "isg" => Faction::Isg,
            "zombied" => Faction::Zombied,
            _ => Faction::Other,
        }
    }

    pub fn ap_mult(self) -> f64 {
        match self {
            Faction::Greh | Faction::Monolith => 0.90,
            Faction::Isg => 0.65,
            Faction::Bandit => 1.10,
            _ => 1.0,
        }
    }

    pub fn damage_mult(self) -> f64 {
        match self {
            Faction::Zombied => 0.6,
            Faction::Greh => 0.30,
            Faction::Isg => 0.70,
            Faction::Monolith => 0.80,
            _ => 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StalkerTarget {
    pub profile: String,
    pub faction: Faction,
    pub invincible: bool,
}

pub const ARM_REROLL: [(u16, &str); 4] = [
    (22, "bip01_l_forearm"),
    (35, "bip01_r_forearm"),
    (21, "bip01_l_upperarm"),
    (34, "bip01_r_upperarm"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct StalkerBone {
    pub id: u16,
    pub name: String,
    pub probability: f64,
}

impl StalkerBone {
    pub fn resolve(s: &Snapshot, id: u16) -> Vec<StalkerBone> {
        match s.gbo.bone_ids.get(&id) {
            Some(n) => vec![StalkerBone {
                id,
                name: n.clone(),
                probability: 1.0,
            }],
            None => ARM_REROLL
                .iter()
                .map(|(i, n)| StalkerBone {
                    id: *i,
                    name: n.to_string(),
                    probability: 0.25,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    Penetrated,
    BrokeThrough,
    Concussion,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StalkerHit {
    pub bone: String,
    pub group: u16,
    pub bone_armor: f64,
    pub ap: f64,
    pub damage: f64,
    pub hit_fraction: f64,
    pub hp_pen: f64,
    pub out_of_range: bool,
    pub ap_factors: Vec<Factor>,
    pub damage_factors: Vec<Factor>,
}

impl StalkerHit {
    pub fn concussion_per_roll(&self) -> f64 {
        0.0025 * self.damage * self.hit_fraction / self.hp_pen
    }

    pub fn resolve(&self, armor: f64) -> (HitKind, f64) {
        if self.ap < armor {
            let after = armor - self.ap * 0.60;
            if self.ap > after {
                (HitKind::BrokeThrough, after)
            } else {
                (HitKind::Concussion, after)
            }
        } else {
            (HitKind::Penetrated, armor)
        }
    }
}

const BUCK: &[&str] = &[
    "ammo_12x70_buck",
    "ammo_12x70_buck_bad",
    "ammo_20x70_buck",
    "ammo_23x75_shrapnel",
];

pub fn stalker_hit(
    s: &Snapshot,
    r: &Resolved,
    c: &Conditions,
    t: &StalkerTarget,
    bone: &StalkerBone,
) -> Result<StalkerHit, Error> {
    let prof = s
        .armor_profiles
        .get(&t.profile)
        .ok_or_else(|| Error::UnknownProfile(t.profile.clone()))?;
    let id = bone.id;
    let group = if s.gbo.upper_body_group.contains(&id) {
        11
    } else if s.gbo.lower_body_group.contains(&id) {
        2
    } else if s.gbo.head_bones.contains(&id) {
        15
    } else {
        id
    };
    let table = if (14..=19).contains(&group) {
        &prof.head_profile
    } else {
        &prof.bone_profile
    };
    let bone_armor = *s
        .bone_armor
        .get(table)
        .and_then(|b| b.get(&bone.name))
        .ok_or_else(|| Error::MissingArmor {
            profile: table.clone(),
            bone: bone.name.clone(),
        })?;
    let bone_mult = *s
        .gbo
        .stalker_damage
        .get(&bone.name)
        .ok_or_else(|| Error::UnknownBone(bone.name.clone()))?;

    let ratio = match r.attached_silencer {
        Some((_, cond)) => (1.0 + 0.07 * cond.sqrt()) / 1.07,
        None => 1.0,
    };
    let k_ap_raw = f32r(r.ammo.k_ap) * ratio;
    let k_hit = f32r(r.ammo.k_hit);
    let air = r.ammo.k_air_resistance.map(f32r).unwrap_or(0.05);
    let dist = f32r(c.distance);
    let falloff = gbo_falloff(dist, air);
    let gone = !bullet_arrives(s, r, c.distance);
    let arrives = if gone { 0.0 } else { 1.0 };
    let barrel = barrel_corr(r.barrel);
    let diff = difficulty_mult(s, c.difficulty)?;
    let sil = if r.gbo_silenced() { 1.07 } else { 1.0 };
    let inv = if t.invincible { 0.0 } else { 1.0 };
    let buck = BUCK.contains(&r.ammo_section);
    let leg_meta = if c.leg_meta && !r.latches_leg_meta() {
        1.0
    } else {
        0.0
    };
    let ammo_mult = if matches!(r.ammo_section, "ammo_7.62x25_p" | "ammo_7.62x25_p_bad") {
        1.75
    } else {
        1.0
    };
    let hp_pen = s
        .gbo
        .hp_rounds
        .get(r.ammo_section)
        .copied()
        .filter(|v| *v > 0.0)
        .unwrap_or(1.0);

    let mut k_ap = k_ap_raw * 10.0;
    let mut ap_factors = vec![Factor::base("ammo k_ap ×10", k_ap)];
    if id >= 3 && group <= 9 {
        let b = if buck { 0.013 } else { 0.075 * leg_meta };
        k_ap += b;
        ap_factors.push(Factor::add("leg bonus", b));
    }
    if (16..=19).contains(&id) || id == 14 {
        let b = if buck { 0.019 } else { 0.040 };
        k_ap += b;
        ap_factors.push(Factor::add("neck/face bonus", b));
    }
    if r.sniper {
        k_ap += 0.05;
        ap_factors.push(Factor::add("sniper bonus", 0.05));
    }
    k_ap = k_ap * prof.ap_scale * barrel;
    k_ap = k_ap / falloff * t.faction.ap_mult() * sil * diff * inv * 0.80;
    ap_factors.extend([
        Factor::mul("ap_scale", prof.ap_scale),
        Factor::mul("barrel", barrel),
        Factor::mul("distance falloff", 1.0 / falloff),
        Factor::mul("faction", t.faction.ap_mult()),
        Factor::mul("silencer", sil),
        Factor::mul("difficulty", diff),
        Factor::mul("invincible", inv),
        Factor::mul("GBO 0.8", 0.80),
    ]);

    let damage = r.hit_power_base / falloff
        * k_hit
        * bone_mult
        * prof.ap_scale
        * 1.1
        * barrel
        * t.faction.damage_mult()
        * diff
        * ammo_mult
        * sil;
    let damage_factors = vec![
        Factor::base("hit_power", r.hit_power_base),
        Factor::mul("distance falloff", 1.0 / falloff),
        Factor::mul("k_hit", k_hit),
        Factor::mul("bone", bone_mult),
        Factor::mul("ap_scale", prof.ap_scale),
        Factor::mul("GBO 1.1", 1.1),
        Factor::mul("barrel", barrel),
        Factor::mul("faction", t.faction.damage_mult()),
        Factor::mul("difficulty", diff),
        Factor::mul("ammo", ammo_mult),
        Factor::mul("silencer", sil),
    ];

    Ok(StalkerHit {
        bone: bone.name.clone(),
        group,
        bone_armor,
        ap: k_ap * arrives,
        damage: damage * inv * arrives,
        out_of_range: gone,
        hit_fraction: prof.hit_fraction_npc,
        hp_pen,
        ap_factors,
        damage_factors,
    })
}
