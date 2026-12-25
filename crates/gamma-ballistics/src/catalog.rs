use crate::{
    mutant_bones, mutant_ttk, stalker_engagement, Conditions, Engagement, Error, Faction,
    MutantHit, MutantTarget, Resolved, StalkerTarget, Ttk,
};
use gamma_data::Snapshot;

pub struct ArmorChoice {
    pub label: &'static str,
    pub profile: &'static str,
    pub faction: Faction,
}

pub const CURATED_ARMOR: &[ArmorChoice] = &[
    ArmorChoice {
        label: "Rookie jacket",
        profile: "stalker_novice",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Trenchcoat",
        profile: "stalker_trenchcoat",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Military uniform",
        profile: "stalker_army_uniform",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Military uniform + hardhat",
        profile: "stalker_army_uniform_2",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Military uniform + helmet",
        profile: "stalker_army_uniform_3",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Sunrise",
        profile: "stalker_sunrise",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Sunrise + hardhat",
        profile: "stalker_sunrise_2",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Sunrise + helmet",
        profile: "stalker_sunrise_3",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Trenchcoat, armored",
        profile: "stalker_trenchcoat_armor",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "SSP-99",
        profile: "stalker_ssp",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "LCS",
        profile: "stalker_lcs",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "LCS + hardhat",
        profile: "stalker_lcs_2",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "LCS + helmet",
        profile: "stalker_lcs_3",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "PS5",
        profile: "stalker_ps5",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "PS5 + hardhat",
        profile: "stalker_ps5_2",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "PS5 + helmet",
        profile: "stalker_ps5_3",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "STS",
        profile: "stalker_sts_1",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "STS + hardhat",
        profile: "stalker_sts_2",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "STS + helmet",
        profile: "stalker_sts_3",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "SEVA",
        profile: "stalker_seva",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Berill",
        profile: "stalker_berill",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Berill + hardhat",
        profile: "stalker_berill_2",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Berill + helmet",
        profile: "stalker_berill_3",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "IBAz suit",
        profile: "stalker_assault_vest",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "IBAz suit + helmet",
        profile: "stalker_assault_vest_3",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Skat-9",
        profile: "stalker_skat",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Skat-9 + hardhat",
        profile: "stalker_skat_2",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Skat-9 + helmet",
        profile: "stalker_skat_3",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Exolight",
        profile: "stalker_exolight",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Exoskeleton",
        profile: "stalker_exo",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Nosorog",
        profile: "stalker_exo_n",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Overcoat",
        profile: "stalker_bandit_3",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "CS-1 Body Armor",
        profile: "stalker_nebo_1",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Load-bearing 'Sunset' Tactical Suit",
        profile: "stalker_nbc",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Wind of Freedom",
        profile: "stalker_sts",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Looted SEVA Suit",
        profile: "stalker_neutral_nauchniy",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "\"Sunrise\" Exoskeleton",
        profile: "stalker_proto_1",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Skat-9 Exoskeleton",
        profile: "stalker_proto_3",
        faction: Faction::Other,
    },
    ArmorChoice {
        label: "Zombified, light",
        profile: "stalker_zombied_1",
        faction: Faction::Zombied,
    },
    ArmorChoice {
        label: "Zombified, medium",
        profile: "stalker_zombied_2",
        faction: Faction::Zombied,
    },
    ArmorChoice {
        label: "Zombified, heavy",
        profile: "stalker_zombied_3",
        faction: Faction::Zombied,
    },
    ArmorChoice {
        label: "Zombified, exo",
        profile: "stalker_zombied_4",
        faction: Faction::Zombied,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Weak,
    Normal,
    Strong,
}

impl Variant {
    pub const ALL: [Variant; 3] = [Variant::Weak, Variant::Normal, Variant::Strong];

    pub fn label(self) -> &'static str {
        match self {
            Variant::Weak => "weak",
            Variant::Normal => "normal",
            Variant::Strong => "strong",
        }
    }
}

pub struct MutantChoice {
    pub label: &'static str,
    pub sections: [Option<&'static str>; 3],
}

impl MutantChoice {
    pub fn section(&self, v: Variant) -> Option<&'static str> {
        let i = Variant::ALL.iter().position(|x| *x == v).unwrap();
        self.sections[i]
            .or(self.sections[1])
            .or(self.sections.iter().flatten().next().copied())
    }
}

const fn wns(w: &'static str, n: &'static str, s: &'static str) -> [Option<&'static str>; 3] {
    [Some(w), Some(n), Some(s)]
}

pub const CURATED_MUTANTS: &[MutantChoice] = &[
    MutantChoice {
        label: "Tushkano",
        sections: wns("tushkano_weak", "tushkano_normal", "tushkano_strong"),
    },
    MutantChoice {
        label: "Rat",
        sections: wns("rat_weak", "rat_normal", "rat_strong"),
    },
    MutantChoice {
        label: "Flesh",
        sections: wns("flesh_weak", "flesh_normal", "flesh_strong"),
    },
    MutantChoice {
        label: "Boar",
        sections: [
            Some("boar_01a_weak"),
            Some("boar_normal"),
            Some("boar_strong"),
        ],
    },
    MutantChoice {
        label: "Blind dog",
        sections: wns("dog_weak", "dog_normal", "dog_strong"),
    },
    MutantChoice {
        label: "Pseudodog",
        sections: wns("pseudodog_weak", "pseudodog_normal", "pseudodog_strong"),
    },
    MutantChoice {
        label: "Psy-dog",
        sections: [None, Some("psy_dog_normal"), None],
    },
    MutantChoice {
        label: "Cat",
        sections: wns("cat_weak_a", "cat_normal_a", "cat_strong_a"),
    },
    MutantChoice {
        label: "Zombie",
        sections: wns("zombie_weak", "zombie_normal", "zombie_strong"),
    },
    MutantChoice {
        label: "Snork",
        sections: wns("snork_weak", "snork_normal", "snork_strong"),
    },
    MutantChoice {
        label: "Bloodsucker",
        sections: wns(
            "bloodsucker_weak",
            "bloodsucker_normal",
            "bloodsucker_strong",
        ),
    },
    MutantChoice {
        label: "Psysucker",
        sections: wns("psysucker_weak", "psysucker_normal", "psysucker_strong"),
    },
    MutantChoice {
        label: "Lurker",
        sections: wns("lurker_1_weak", "lurker_1_normal", "lurker_1_strong"),
    },
    MutantChoice {
        label: "Fracture",
        sections: wns("fracture_weak", "fracture_normal", "fracture_strong"),
    },
    MutantChoice {
        label: "Burer",
        sections: [Some("burer_weak"), Some("burer_normal"), None],
    },
    MutantChoice {
        label: "Karlik",
        sections: [None, Some("karlik"), None],
    },
    MutantChoice {
        label: "Poltergeist",
        sections: [None, Some("m_poltergeist_normal_flame"), None],
    },
    MutantChoice {
        label: "Controller",
        sections: [None, Some("m_controller_normal"), None],
    },
    MutantChoice {
        label: "Chimera",
        sections: wns("chimera_weak", "chimera_normal", "chimera_strong"),
    },
    MutantChoice {
        label: "Pseudogiant",
        sections: wns("gigant_weak", "gigant_normal", "gigant_strong"),
    },
];

pub const STALKER_ZONES: &[(&str, u16)] = &[
    ("Head", 15),
    ("Jaw", 19),
    ("Neck", 14),
    ("Upper chest", 13),
    ("Chest", 12),
    ("Stomach", 11),
    ("Pelvis", 2),
    ("Upper arm", 21),
    ("Forearm", 22),
    ("Thigh", 3),
    ("Calf", 4),
    ("Foot", 5),
];

pub const DIFFICULTIES: &[(u8, &str)] = &[(1, "Easy"), (2, "Medium"), (3, "Hard")];

pub fn bone_label(bone: &str) -> String {
    let b = bone.strip_prefix("bip01_").unwrap_or(bone);
    let mut out = String::with_capacity(b.len());
    for (i, part) in b.split('_').filter(|p| !p.is_empty()).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let p = match part {
            "l" => "left",
            "r" => "right",
            p => p,
        };
        out.push_str(p);
    }
    let mut c = out.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => out,
    }
}

pub fn ttk_text(t: &Ttk, max_shots: u32) -> String {
    match (t.min(), t.max(), t.expected()) {
        (Some(a), Some(b), _) if a == b => a.to_string(),
        (Some(a), Some(b), Some(e)) => format!("{a}-{b} ({e:.1})"),
        (Some(a), None, _) => format!("{a}+ ({:.0}% by {max_shots})", t.kill_probability * 100.0),
        _ => format!(">{max_shots}"),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ZoneKey {
    Stalker(u16),
    Mutant(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TargetSpec {
    Stalker(StalkerTarget),
    Mutant(MutantTarget),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZoneResult {
    pub key: ZoneKey,
    pub label: String,
    pub bone: String,
    pub bones: Vec<String>,
    pub ttk: Ttk,
    pub per_hit: f64,
    pub detail: ZoneDetail,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ZoneDetail {
    Stalker(Box<Engagement>),
    Mutant(MutantHit),
}

pub fn stalker_zones(
    s: &Snapshot,
    r: &Resolved,
    c: &Conditions,
    t: &StalkerTarget,
    max_shots: u32,
) -> Result<Vec<ZoneResult>, Error> {
    STALKER_ZONES
        .iter()
        .map(|(label, id)| {
            let e = stalker_engagement(s, r, c, t, *id, max_shots)?;
            Ok(ZoneResult {
                key: ZoneKey::Stalker(*id),
                label: label.to_string(),
                bone: e.first_hit.bone.clone(),
                bones: vec![e.first_hit.bone.clone()],
                ttk: e.ttk.clone(),
                per_hit: e.first_hit.damage,
                detail: ZoneDetail::Stalker(Box::new(e)),
            })
        })
        .collect()
}

pub fn mutant_zones(
    s: &Snapshot,
    r: &Resolved,
    c: &Conditions,
    t: &MutantTarget,
    max_shots: u32,
) -> Result<Vec<ZoneResult>, Error> {
    let m = s
        .monsters
        .get(&t.section)
        .ok_or_else(|| Error::UnknownMonster(t.section.clone()))?;
    let bones = mutant_bones(s, t)?;
    let mut out: Vec<ZoneResult> = Vec::new();
    let mut other: Option<ZoneResult> = None;
    for b in bones {
        let (hit, ttk) = mutant_ttk(s, r, c, t, b, max_shots)?;
        let pickable = m.bone_hit_scale.contains_key(b) || hit.critical;
        if !pickable {
            if other.is_none() {
                other = Some(ZoneResult {
                    key: ZoneKey::Mutant(b.clone()),
                    label: "Any other bone".into(),
                    bone: b.clone(),
                    bones: vec![b.clone()],
                    ttk,
                    per_hit: hit.damage,
                    detail: ZoneDetail::Mutant(hit),
                });
            }
            continue;
        }
        let mut label = bone_label(b);
        if hit.critical {
            label.push_str(" (crit)");
        }
        out.push(ZoneResult {
            key: ZoneKey::Mutant(b.clone()),
            label,
            bone: b.clone(),
            bones: vec![b.clone()],
            ttk,
            per_hit: hit.damage,
            detail: ZoneDetail::Mutant(hit),
        });
    }
    out.sort_by(|a, b| b.per_hit.total_cmp(&a.per_hit));
    let mut merged: Vec<ZoneResult> = Vec::new();
    for z in out {
        match merged.last_mut() {
            Some(last)
                if last.per_hit == z.per_hit
                    && last.label.ends_with("(crit)") == z.label.ends_with("(crit)") =>
            {
                last.label = format!("{}, {}", last.label, z.label);
                last.bones.extend(z.bones);
            }
            _ => merged.push(z),
        }
    }
    merged.extend(other);
    Ok(merged)
}

pub fn zones(
    s: &Snapshot,
    r: &Resolved,
    c: &Conditions,
    t: &TargetSpec,
    max_shots: u32,
) -> Result<Vec<ZoneResult>, Error> {
    match t {
        TargetSpec::Stalker(t) => stalker_zones(s, r, c, t, max_shots),
        TargetSpec::Mutant(t) => mutant_zones(s, r, c, t, max_shots),
    }
}

pub fn zone_eval(
    s: &Snapshot,
    r: &Resolved,
    c: &Conditions,
    t: &TargetSpec,
    z: &ZoneKey,
    max_shots: u32,
) -> Result<(f64, Ttk), Error> {
    match (t, z) {
        (TargetSpec::Stalker(t), ZoneKey::Stalker(id)) => {
            let e = stalker_engagement(s, r, c, t, *id, max_shots)?;
            Ok((e.first_hit.damage, e.ttk))
        }
        (TargetSpec::Mutant(t), ZoneKey::Mutant(b)) => {
            let (h, ttk) = mutant_ttk(s, r, c, t, b, max_shots)?;
            Ok((h.damage, ttk))
        }
        (_, z) => Err(Error::UnknownBone(format!("{z:?}"))),
    }
}

pub const MAX_DISTANCE: f64 = 200.0;

pub fn max_range(r: &Resolved) -> f64 {
    r.weapon.fire_distance * r.ammo.k_dist.unwrap_or(1.0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SweepPoint {
    pub distance: f64,
    pub per_hit: f64,
    pub ttk: Ttk,
}

pub fn sweep(
    s: &Snapshot,
    r: &Resolved,
    c: &Conditions,
    t: &TargetSpec,
    z: &ZoneKey,
    distances: &[f64],
    max_shots: u32,
) -> Result<Vec<SweepPoint>, Error> {
    distances
        .iter()
        .map(|&distance| {
            let c = Conditions {
                distance,
                ..c.clone()
            };
            let (per_hit, ttk) = zone_eval(s, r, &c, t, z, max_shots)?;
            Ok(SweepPoint {
                distance,
                per_hit,
                ttk,
            })
        })
        .collect()
}

pub const MATRIX_STALKER_ZONES: &[(&str, u16)] = &[
    ("Head", 15),
    ("Neck", 14),
    ("Chest", 13),
    ("Stomach", 11),
    ("Arm", 21),
    ("Thigh", 3),
    ("Calf", 4),
];

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixCell {
    pub zone: String,
    pub per_hit: f64,
    pub ttk: Ttk,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixRow {
    pub label: String,
    pub target: TargetSpec,
    pub cells: Vec<MatrixCell>,
}

pub fn matrix_columns(mutants: bool) -> Vec<&'static str> {
    if mutants {
        vec!["Best zone", "Any other bone"]
    } else {
        MATRIX_STALKER_ZONES.iter().map(|(l, _)| *l).collect()
    }
}

pub fn matrix(
    s: &Snapshot,
    r: &Resolved,
    c: &Conditions,
    rows: Vec<(String, TargetSpec)>,
    max_shots: u32,
) -> Result<Vec<MatrixRow>, Error> {
    rows.into_iter()
        .map(|(label, target)| {
            let cells = match &target {
                TargetSpec::Stalker(t) => MATRIX_STALKER_ZONES
                    .iter()
                    .map(|(zone, id)| {
                        let e = stalker_engagement(s, r, c, t, *id, max_shots)?;
                        Ok(MatrixCell {
                            zone: zone.to_string(),
                            per_hit: e.first_hit.damage,
                            ttk: e.ttk,
                        })
                    })
                    .collect::<Result<Vec<_>, Error>>()?,
                TargetSpec::Mutant(t) => {
                    let mut z = mutant_zones(s, r, c, t, max_shots)?;
                    let other = z
                        .iter()
                        .position(|z| z.label == "Any other bone")
                        .map(|i| z.remove(i));
                    let best = z.into_iter().next();
                    [best, other]
                        .into_iter()
                        .map(|z| match z {
                            Some(z) => MatrixCell {
                                zone: z.label,
                                per_hit: z.per_hit,
                                ttk: z.ttk,
                            },
                            None => MatrixCell {
                                zone: "-".into(),
                                per_hit: 0.0,
                                ttk: Ttk {
                                    distribution: Vec::new(),
                                    kill_probability: 0.0,
                                    exact: true,
                                },
                            },
                        })
                        .collect()
                }
            };
            Ok(MatrixRow {
                label,
                target,
                cells,
            })
        })
        .collect()
}

pub fn ttk_sort_key(t: &Ttk) -> f64 {
    t.expected().unwrap_or(f64::INFINITY)
}
