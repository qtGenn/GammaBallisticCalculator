use crate::catalog::{TargetSpec, Variant, CURATED_ARMOR, CURATED_MUTANTS};
use crate::{Faction, MutantTarget, Silencer, StalkerTarget};
use gamma_data::Snapshot;

pub fn weapon_list(s: &Snapshot) -> Vec<(String, String)> {
    let mut w: Vec<(String, String)> = s
        .weapons
        .iter()
        .filter(|(_, w)| w.ammo_class.iter().any(|a| s.ammo.contains_key(a)))
        .map(|(k, w)| (k.clone(), w.name.clone().unwrap_or_else(|| k.clone())))
        .collect();
    w.sort_by(|a, b| sort_name(&a.1).cmp(&sort_name(&b.1)).then(a.0.cmp(&b.0)));
    w
}

fn sort_name(s: &str) -> String {
    s.trim_start_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

pub fn weapon_label(s: &Snapshot, section: &str) -> String {
    s.weapons
        .get(section)
        .and_then(|w| w.name.clone())
        .unwrap_or_else(|| section.to_string())
}

pub fn ammo_label(s: &Snapshot, section: &str) -> String {
    s.ammo
        .get(section)
        .and_then(|a| a.name.clone())
        .unwrap_or_else(|| section.to_string())
}

pub fn usable_ammo(s: &Snapshot, weapon: &str) -> Vec<String> {
    s.weapons
        .get(weapon)
        .map(|w| {
            w.ammo_class
                .iter()
                .filter(|a| s.ammo.contains_key(*a))
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

pub fn silencer_options(s: &Snapshot, weapon: &str) -> Vec<String> {
    match s.weapons.get(weapon) {
        Some(w) if w.silencer_status == 2 => w
            .silencer_names
            .iter()
            .filter(|n| s.silencers.contains_key(*n))
            .cloned()
            .collect(),
        _ => Vec::new(),
    }
}

pub fn silencer_label(s: &Snapshot, weapon: &str, attached: Option<&Silencer>) -> String {
    let Some(w) = s.weapons.get(weapon) else {
        return String::new();
    };
    let parent = w.parent_section.as_deref().unwrap_or(weapon);
    let integrated = s
        .gbo
        .integrated_silencer
        .iter()
        .any(|x| x == weapon || x == parent);
    match (attached, w.silencer_status) {
        (Some(a), _) => s
            .silencers
            .get(&a.section)
            .and_then(|x| x.name.clone())
            .unwrap_or(a.section.clone()),
        (None, 1) => "built in".into(),
        _ if integrated => "integrated".into(),
        (None, 2) => "none".into(),
        _ => "n/a".into(),
    }
}

pub fn curated_mutant(section: &str) -> Option<(usize, Variant)> {
    CURATED_MUTANTS.iter().enumerate().find_map(|(i, m)| {
        Variant::ALL
            .iter()
            .zip(m.sections.iter())
            .find(|(_, s)| **s == Some(section))
            .map(|(v, _)| (i, *v))
    })
}

pub fn armor_label(profile: &str) -> String {
    CURATED_ARMOR
        .iter()
        .find(|a| a.profile == profile)
        .map(|a| a.label.to_string())
        .unwrap_or_else(|| profile.to_string())
}

pub fn matrix_targets(
    s: &Snapshot,
    mutants: bool,
    advanced: bool,
    faction: Faction,
) -> Vec<(String, TargetSpec)> {
    let mutant = |k: &str| {
        TargetSpec::Mutant(MutantTarget {
            section: k.to_string(),
            name: None,
        })
    };
    let stalker = |p: &str, f: Faction| {
        TargetSpec::Stalker(StalkerTarget {
            profile: p.to_string(),
            faction: f,
            invincible: false,
        })
    };
    match (mutants, advanced) {
        (true, true) => s.monsters.keys().map(|k| (k.clone(), mutant(k))).collect(),
        (true, false) => CURATED_MUTANTS
            .iter()
            .filter_map(|m| Some((m.label.to_string(), mutant(m.section(Variant::Normal)?))))
            .collect(),
        (false, true) => {
            let mut all: Vec<_> = s.armor_profiles.iter().collect();
            all.sort_by_key(|(k, p)| (std::cmp::Reverse(p.npc_visuals), (*k).clone()));
            all.into_iter()
                .map(|(k, _)| (k.clone(), stalker(k, faction)))
                .collect()
        }
        (false, false) => CURATED_ARMOR
            .iter()
            .map(|a| (a.label.to_string(), stalker(a.profile, a.faction)))
            .collect(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Weapons,
    Ammo,
    Armor,
    Monsters,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Weapons, Tab::Ammo, Tab::Armor, Tab::Monsters];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Weapons => "Weapons",
            Tab::Ammo => "Ammo",
            Tab::Armor => "Armor",
            Tab::Monsters => "Monsters",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub key: String,
    pub label: String,
    pub detail: String,
}

pub fn items(s: &Snapshot, tab: Tab) -> Vec<Item> {
    let mut v: Vec<Item> = match tab {
        Tab::Weapons => weapon_list(s)
            .into_iter()
            .map(|(k, l)| Item {
                detail: k.clone(),
                key: k,
                label: l,
            })
            .collect(),
        Tab::Ammo => s
            .ammo
            .iter()
            .map(|(k, a)| Item {
                key: k.clone(),
                label: a.name.clone().unwrap_or_else(|| k.clone()),
                detail: k.clone(),
            })
            .collect(),
        Tab::Armor => s
            .armor_profiles
            .keys()
            .map(|k| Item {
                key: k.clone(),
                label: armor_label(k),
                detail: k.clone(),
            })
            .collect(),
        Tab::Monsters => s
            .monsters
            .iter()
            .map(|(k, m)| Item {
                key: k.clone(),
                label: k.clone(),
                detail: m.species.clone(),
            })
            .collect(),
    };
    if tab == Tab::Ammo {
        v.sort_by_key(|i| sort_name(&i.label));
    }
    v
}

pub fn fuzzy(q: &str, text: &str) -> Option<u32> {
    if q.is_empty() {
        return Some(0);
    }
    if let Some(p) = text.find(q) {
        return Some(p as u32);
    }
    let mut score = 1000;
    let mut chars = text.chars().enumerate();
    let mut last = 0;
    for qc in q.chars().filter(|c| !c.is_whitespace()) {
        let (i, _) = chars.find(|(_, c)| *c == qc)?;
        score += (i - last) as u32;
        last = i;
    }
    Some(score)
}

pub fn filter(items: Vec<Item>, query: &str) -> Vec<Item> {
    let q = query.to_lowercase();
    if q.is_empty() {
        return items;
    }
    let mut scored: Vec<_> = items
        .into_iter()
        .enumerate()
        .filter_map(|(i, it)| {
            fuzzy(&q, &format!("{} {}", it.label, it.detail).to_lowercase()).map(|s| (s, i, it))
        })
        .collect();
    scored.sort_by_key(|(s, i, _)| (*s, *i));
    scored.into_iter().map(|(_, _, it)| it).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub title: String,
    pub rows: Vec<(String, String)>,
}

fn sec(title: &str, rows: Vec<(&str, String)>) -> Section {
    Section {
        title: title.into(),
        rows: rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
    }
}

pub fn details(s: &Snapshot, tab: Tab, key: &str) -> Vec<Section> {
    match tab {
        Tab::Weapons => {
            let Some(w) = s.weapons.get(key) else {
                return Vec::new();
            };
            let parent = w.parent_section.as_deref().unwrap_or(key);
            let sniper = s.gbo.snipers.iter().any(|x| x == parent || x == key);
            let sil = match w.silencer_status {
                1 => "built in".to_string(),
                2 => format!("attachable: {}", w.silencer_names.join(", ")),
                _ => silencer_label(s, key, None),
            };
            let hp: Vec<String> = w.hit_power.iter().map(|v| v.to_string()).collect();
            vec![
                sec(
                    &w.name.clone().unwrap_or_else(|| key.into()),
                    vec![
                        ("section", key.to_string()),
                        ("class", w.class.clone()),
                        ("hit_power", hp.join(", ")),
                        ("bullet_speed", format!("{} m/s", w.bullet_speed)),
                        ("fire_distance", format!("{} m", w.fire_distance)),
                        ("fire_dispersion_base", w.fire_dispersion_base.to_string()),
                        ("ap_modifier", format!("{} (mutants only)", w.ap_modifier)),
                        ("silencer", sil),
                        (
                            "GBO sniper bonus",
                            if sniper {
                                "yes, +0.05 AP".into()
                            } else {
                                "no".into()
                            },
                        ),
                        (
                            "identical variants",
                            s.weapon_aliases
                                .values()
                                .filter(|p| *p == key)
                                .count()
                                .to_string(),
                        ),
                    ],
                ),
                Section {
                    title: "Ammo".into(),
                    rows: w
                        .ammo_class
                        .iter()
                        .map(|a| (ammo_label(s, a), a.clone()))
                        .collect(),
                },
            ]
        }
        Tab::Ammo => {
            let Some(a) = s.ammo.get(key) else {
                return Vec::new();
            };
            let users = s
                .weapons
                .values()
                .filter(|w| w.ammo_class.iter().any(|x| x == key))
                .count();
            vec![sec(
                &a.name.clone().unwrap_or_else(|| key.into()),
                vec![
                    ("section", key.to_string()),
                    ("k_hit", a.k_hit.to_string()),
                    (
                        "k_ap",
                        format!("{}  (GBO uses ×10 = {:.3})", a.k_ap, a.k_ap * 10.0),
                    ),
                    (
                        "k_air_resistance",
                        a.k_air_resistance
                            .map(|v| v.to_string())
                            .unwrap_or("default".into()),
                    ),
                    ("k_bullet_speed", a.k_bullet_speed.to_string()),
                    ("k_disp", a.k_disp.to_string()),
                    (
                        "k_dist",
                        a.k_dist.map(|v| v.to_string()).unwrap_or("1".into()),
                    ),
                    ("pellets", a.buck_shot.max(1).to_string()),
                    (
                        "GBO concussion divisor",
                        s.gbo
                            .hp_rounds
                            .get(key)
                            .map(|v| v.to_string())
                            .unwrap_or("1".into()),
                    ),
                    ("weapons using it", users.to_string()),
                ],
            )]
        }
        Tab::Armor => {
            let Some(p) = s.armor_profiles.get(key) else {
                return Vec::new();
            };
            let mut seen: Vec<&String> = Vec::new();
            let mut bones = Vec::new();
            for (id, bone) in &s.gbo.bone_ids {
                if seen.contains(&bone) {
                    continue;
                }
                seen.push(bone);
                let table = if s.gbo.head_bones.contains(id) {
                    &p.head_profile
                } else {
                    &p.bone_profile
                };
                let v = s.bone_armor.get(table).and_then(|b| b.get(bone)).copied();
                bones.push((
                    bone.clone(),
                    v.map(|v| format!("{v:.3}")).unwrap_or("-".into()),
                ));
            }
            vec![
                sec(
                    &armor_label(key),
                    vec![
                        ("profile", key.to_string()),
                        ("hit_fraction_npc", p.hit_fraction_npc.to_string()),
                        ("ap_scale", p.ap_scale.to_string()),
                        ("body armor", p.bone_profile.clone()),
                        ("head armor", p.head_profile.clone()),
                        ("NPC models using it", p.npc_visuals.to_string()),
                    ],
                ),
                Section {
                    title: "Armor per bone".into(),
                    rows: bones,
                },
            ]
        }
        Tab::Monsters => {
            let Some(m) = s.monsters.get(key) else {
                return Vec::new();
            };
            vec![
                sec(
                    key,
                    vec![
                        ("class", m.class.clone()),
                        ("species", m.species.clone()),
                        ("skin armor", m.skin_armor.to_string()),
                        ("hit fraction", m.hit_fraction.to_string()),
                        ("fire_wound_immunity", m.fire_wound_immunity.to_string()),
                        ("health_hit_part", m.health_hit_part.to_string()),
                        ("default hit scale", m.default_hit_scale.to_string()),
                    ],
                ),
                Section {
                    title: "Bone hit scales".into(),
                    rows: m
                        .bone_hit_scale
                        .iter()
                        .map(|(b, v)| (b.clone(), v.to_string()))
                        .collect(),
                },
            ]
        }
    }
}
