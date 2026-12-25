use crate::catalog::{TargetSpec, Variant, CURATED_ARMOR, CURATED_MUTANTS};
use crate::{Faction, MutantTarget, Silencer, StalkerTarget};
use gamma_data::{ArmorProfile, Snapshot, Weapon};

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
    latin(s.trim_start_matches(|c: char| !c.is_alphanumeric()))
}

fn latin(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'а' => 'a',
            'в' => 'b',
            'е' => 'e',
            'к' => 'k',
            'м' => 'm',
            'н' => 'h',
            'о' => 'o',
            'р' => 'p',
            'с' => 'c',
            'т' => 't',
            'х' => 'x',
            c => c,
        })
        .collect()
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

pub fn usable_ammo(s: &Snapshot, weapon: &str, converted: bool) -> Vec<String> {
    let Some(w) = s.weapons.get(weapon) else {
        return Vec::new();
    };
    let lists: Vec<&Vec<String>> = if converted {
        w.conversions.iter().map(|c| &c.ammo_class).collect()
    } else {
        vec![&w.ammo_class]
    };
    lists
        .into_iter()
        .flatten()
        .filter(|a| s.ammo.contains_key(*a))
        .cloned()
        .collect()
}

pub fn convertible(s: &Snapshot, weapon: &str, ammo: &str) -> bool {
    if weapon.is_empty() {
        return s.weapons.values().any(|w| w.conversion_for(ammo).is_some());
    }
    s.weapons
        .get(weapon)
        .is_some_and(|w| !w.conversions.is_empty())
}

pub fn silencer_options(s: &Snapshot, weapon: &str, ammo: &str, converted: bool) -> Vec<String> {
    let Some(w) = s.weapons.get(weapon) else {
        return Vec::new();
    };
    let (status, names) = match w.conversion_for(ammo) {
        Some(c) if converted => (c.silencer_status, &c.silencer_names),
        _ => (w.silencer_status, &w.silencer_names),
    };
    if status != 2 {
        return Vec::new();
    }
    names
        .iter()
        .filter(|n| s.silencers.contains_key(*n))
        .cloned()
        .collect()
}

const CALIBERS: &[(&str, &str)] = &[
    ("9x18", "9x18 mm"),
    ("9x19", "9x19 mm"),
    ("9x21", "9x21 mm"),
    ("7.62x25", "7.62x25 mm"),
    ("11.43x23", ".45 ACP"),
    ("357", ".357 Magnum"),
    ("5.7x28", "5.7x28 mm"),
    ("5.45x39", "5.45x39 mm"),
    ("5.56x45", "5.56x45 mm"),
    ("7.62x39", "7.62x39 mm"),
    ("9x39", "9x39 mm"),
    ("7.62x51", "7.62x51 mm"),
    ("7.62x54", "7.62x54 mm"),
    ("7.92x33", "7.92x57 mm"),
    ("338", ".338 Federal"),
    ("magnum_300", ".338 Lapua Magnum"),
    ("12.7x55", "12.7x55 mm"),
    ("12x7", "12 gauge"),
    ("20x70", "20 gauge"),
    ("23x75", "23x75 mm"),
    ("", "Gauss"),
];

fn caliber(ammo: &str) -> usize {
    let a = ammo.strip_prefix("ammo_").unwrap_or(ammo);
    let a = if a.starts_with("pkm_") { "7.62x54" } else { a };
    CALIBERS.iter().position(|(p, _)| a.starts_with(p)).unwrap()
}

const WEAPON_GROUPS: &[&str] = &[
    "Pistols",
    "Submachine guns",
    "Rifles",
    "Machine guns",
    "Shotguns",
    "Sniper and marksman rifles",
    "Other",
];

const MACHINE_GUNS: &[&str] = &[
    "wpn_hk21",
    "wpn_m249",
    "wpn_pkm_siber",
    "wpn_pkm_zenit_siber",
    "wpn_pkp_siber",
    "wpn_rpd",
    "wpn_rpk",
    "wpn_rpk74_16",
];

fn weapon_group(section: &str, w: &Weapon) -> usize {
    if section == "wpn_vintorez_n1" {
        return 5;
    }
    if MACHINE_GUNS.contains(&section) {
        return 3;
    }
    match w.kind.as_deref() {
        Some("w_pistol") => 0,
        Some("w_smg") => 1,
        Some("w_rifle") => 2,
        Some("w_shotgun") => 4,
        Some("w_sniper") => 5,
        _ => 6,
    }
}

pub fn weapon_items(s: &Snapshot, ammo: Option<&str>, converted: bool) -> Vec<Item> {
    let mut v: Vec<(usize, Item)> = weapon_list(s)
        .into_iter()
        .filter_map(|(k, label)| {
            let w = &s.weapons[&k];
            let stock = ammo.is_none_or(|a| w.ammo_class.iter().any(|x| x == a));
            let (rank, group) = if stock {
                let g = weapon_group(&k, w);
                (g, WEAPON_GROUPS[g])
            } else if converted && ammo.is_some_and(|a| w.conversion_for(a).is_some()) {
                (WEAPON_GROUPS.len(), "With caliber conversion")
            } else {
                return None;
            };
            let item = Item {
                detail: k.clone(),
                key: k,
                label,
                group: Some(group),
                also: Vec::new(),
            };
            Some((rank, item))
        })
        .collect();
    v.sort_by_key(|(rank, _)| *rank);
    v.into_iter().map(|(_, i)| i).collect()
}

pub fn ammo_items(s: &Snapshot, weapon: &str, converted: bool) -> Vec<Item> {
    let mut v = items(s, Tab::Ammo);
    if !weapon.is_empty() {
        let fits = usable_ammo(s, weapon, converted);
        v.retain(|i| fits.contains(&i.key));
        v.sort_by_key(|i| fits.iter().position(|a| *a == i.key));
    }
    for i in &mut v {
        i.group = Some(CALIBERS[caliber(&i.key)].1);
    }
    v.sort_by_key(|i| caliber(&i.key));
    v
}

const ARMOR_GROUPS: &[&str] = &["Light", "Medium", "Heavy", "Exoskeletons", "Zombified"];

const LIGHT_SUITS: &[&str] = &[
    "novice",
    "trenchcoat",
    "army_uniform",
    "sunrise",
    "nbc",
    "oon",
    "bandit_1",
    "bandit_3",
    "bandit_4",
    "freedom_1",
    "nebo_1",
    "neutral_1",
    "neutral_2",
    "soldier_1",
];

const HEAVY_SUITS: &[&str] = &[
    "skat",
    "exolight",
    "assault_vest",
    "proto",
    "dolg_3",
    "merc_3",
    "monolith_3",
    "neutral_3",
    "soldier_4",
];

const EXO_SUITS: &[&str] = &[
    "exo_",
    "proto_3",
    "dolg_4",
    "freedom_4",
    "merc_4",
    "monolith_4",
    "neutral_4",
];

fn armor_rank(s: &Snapshot, key: &str, p: &ArmorProfile) -> (usize, [f64; 4]) {
    let armor = |table: &str, bone: &str| {
        s.bone_armor
            .get(table)
            .and_then(|b| b.get(bone))
            .copied()
            .unwrap_or(0.0)
    };
    let chest = armor(&p.bone_profile, "bip01_spine2");
    let suit = key.strip_prefix("stalker_").unwrap_or(key);
    let is = |list: &[&str]| list.iter().any(|x| suit.starts_with(x));
    let group = if is(&["zombied"]) {
        4
    } else if suit == "exo" || is(EXO_SUITS) {
        3
    } else if is(HEAVY_SUITS) {
        2
    } else if is(LIGHT_SUITS) {
        0
    } else {
        1
    };
    let head = armor(&p.head_profile, "bip01_head");
    (group, [chest, -p.hit_fraction_npc, -p.ap_scale, head])
}

pub fn armor_items(s: &Snapshot, all: bool) -> Vec<Item> {
    let mut v: Vec<_> = s
        .armor_profiles
        .iter()
        .filter(|(k, p)| p.npcs > 0 && (all || curated(k)))
        .map(|(k, p)| (armor_rank(s, k, p), k))
        .collect();
    v.sort_by(|((ga, a), _), ((gb, b), _)| {
        ga.cmp(gb)
            .then(a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
    });
    v.into_iter()
        .map(|((g, _), k)| Item {
            key: k.clone(),
            label: armor_label(k),
            detail: k.clone(),
            group: Some(ARMOR_GROUPS[g]),
            also: suit_names(s, k, all),
        })
        .collect()
}

fn curated(key: &str) -> bool {
    CURATED_ARMOR.iter().any(|a| a.profile == key)
}

fn suit_names(s: &Snapshot, key: &str, all: bool) -> Vec<String> {
    let mut names = Vec::new();
    for (k, p) in s.armor_profiles.iter().filter(|(_, p)| p.npcs > 0) {
        if k == key || (!all && !curated(k) && listed_twin(s, p, k) == Some(key)) {
            names.extend(p.suits.iter().cloned());
        }
    }
    names
}

fn listed_twin(s: &Snapshot, p: &ArmorProfile, key: &str) -> Option<&'static str> {
    let shared = |a: &str| {
        a.bytes()
            .zip(key.bytes())
            .take_while(|(x, y)| x == y)
            .count()
    };
    CURATED_ARMOR
        .iter()
        .filter(|a| {
            s.armor_profiles.get(a.profile).is_some_and(|q| {
                q.hit_fraction_npc == p.hit_fraction_npc
                    && q.ap_scale == p.ap_scale
                    && s.bone_armor.get(&q.bone_profile) == s.bone_armor.get(&p.bone_profile)
                    && s.bone_armor.get(&q.head_profile) == s.bone_armor.get(&p.head_profile)
            })
        })
        .map(|a| a.profile)
        .max_by_key(|a| (shared(a), std::cmp::Reverse(a.len())))
}

pub fn armor_faction(profile: &str) -> Faction {
    CURATED_ARMOR
        .iter()
        .find(|a| a.profile == profile)
        .map(|a| a.faction)
        .unwrap_or(Faction::Other)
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
            let mut all: Vec<_> = s
                .armor_profiles
                .iter()
                .filter(|(_, p)| p.npcs > 0)
                .collect();
            all.sort_by_key(|(k, p)| (std::cmp::Reverse(p.npcs), (*k).clone()));
            all.into_iter()
                .map(|(k, _)| (k.clone(), stalker(k, faction)))
                .collect()
        }
        (false, false) => CURATED_ARMOR
            .iter()
            .map(|a| {
                let f = if a.faction == Faction::Other {
                    faction
                } else {
                    a.faction
                };
                (a.label.to_string(), stalker(a.profile, f))
            })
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
    pub group: Option<&'static str>,
    pub also: Vec<String>,
}

pub fn items(s: &Snapshot, tab: Tab) -> Vec<Item> {
    let mut v: Vec<Item> = match tab {
        Tab::Weapons => weapon_list(s)
            .into_iter()
            .map(|(k, l)| Item {
                detail: k.clone(),
                key: k,
                label: l,
                group: None,
                also: Vec::new(),
            })
            .collect(),
        Tab::Ammo => s
            .ammo
            .iter()
            .map(|(k, a)| Item {
                key: k.clone(),
                label: a.name.clone().unwrap_or_else(|| k.clone()),
                detail: k.clone(),
                group: None,
                also: Vec::new(),
            })
            .collect(),
        Tab::Armor => s
            .armor_profiles
            .iter()
            .filter(|(_, p)| p.npcs > 0)
            .map(|(k, p)| Item {
                key: k.clone(),
                label: armor_label(k),
                detail: k.clone(),
                group: None,
                also: p.suits.clone(),
            })
            .collect(),
        Tab::Monsters => s
            .monsters
            .iter()
            .map(|(k, m)| Item {
                key: k.clone(),
                label: k.clone(),
                detail: m.species.clone(),
                group: None,
                also: Vec::new(),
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
    let q = latin(query);
    if q.is_empty() {
        return items;
    }
    let mut scored: Vec<_> = items
        .into_iter()
        .enumerate()
        .filter_map(|(i, mut it)| {
            let own = fuzzy(&q, &latin(&format!("{} {}", it.label, it.detail)));
            if own.is_none_or(|s| s >= 1000) {
                if let Some((p, n)) = it
                    .also
                    .iter()
                    .filter_map(|n| Some((latin(n).find(&q)?, n.clone())))
                    .min()
                {
                    it.detail = n;
                    return Some((p as u32, i, it));
                }
            }
            own.map(|s| (s, i, it))
        })
        .collect();
    scored.sort_by_key(|(s, i, _)| (*s, *i));
    let mut out: Vec<Item> = scored.into_iter().map(|(_, _, it)| it).collect();
    let mut order: Vec<Option<&str>> = Vec::new();
    for i in &out {
        if !order.contains(&i.group) {
            order.push(i.group);
        }
    }
    out.sort_by_key(|i| order.iter().position(|g| *g == i.group));
    out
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
            let mut out = vec![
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
            ];
            for c in &w.conversions {
                let mut rows: Vec<(String, String)> = c
                    .ammo_class
                    .iter()
                    .map(|a| (ammo_label(s, a), a.clone()))
                    .collect();
                if c.hit_power != w.hit_power {
                    let v = c.hit_power.first().copied().unwrap_or(0.0);
                    rows.push(("hit_power".into(), format!("{v} (mutants only)")));
                }
                if c.bullet_speed != w.bullet_speed {
                    rows.push(("bullet_speed".into(), format!("{} m/s", c.bullet_speed)));
                }
                if c.fire_distance != w.fire_distance {
                    rows.push(("fire_distance".into(), format!("{} m", c.fire_distance)));
                }
                if c.fire_dispersion_base != w.fire_dispersion_base {
                    let v = format!("{:.3}", c.fire_dispersion_base);
                    rows.push(("fire_dispersion_base".into(), v));
                }
                if c.silencer_names != w.silencer_names || c.silencer_status != w.silencer_status {
                    let v = format!("attachable: {}", c.silencer_names.join(", "));
                    rows.push(("silencer".into(), v));
                }
                let name = c.ammo_class.first().map(|a| CALIBERS[caliber(a)].1);
                out.push(Section {
                    title: format!("Converted to {}", name.unwrap_or_default()),
                    rows,
                });
            }
            out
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
            let converted = s
                .weapons
                .values()
                .filter(|w| w.conversion_for(key).is_some())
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
                    ("weapons using it when converted", converted.to_string()),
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
            let mut out = vec![
                sec(
                    &armor_label(key),
                    vec![
                        ("profile", key.to_string()),
                        ("hit_fraction_npc", p.hit_fraction_npc.to_string()),
                        ("ap_scale", p.ap_scale.to_string()),
                        ("body armor", p.bone_profile.clone()),
                        ("head armor", p.head_profile.clone()),
                        ("NPCs wearing it", p.npcs.to_string()),
                    ],
                ),
                Section {
                    title: "Armor per bone".into(),
                    rows: bones,
                },
            ];
            if !p.suits.is_empty() {
                out.insert(
                    1,
                    Section {
                        title: "In-game suits".into(),
                        rows: p.suits.iter().map(|n| (n.clone(), String::new())).collect(),
                    },
                );
            }
            out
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
