use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub schema_version: u32,
    pub meta: Meta,
    pub constants: Constants,
    pub gbo: GboTables,
    pub ammo: BTreeMap<String, Ammo>,
    pub weapons: BTreeMap<String, Weapon>,
    pub silencers: BTreeMap<String, Silencer>,
    pub armor_profiles: BTreeMap<String, ArmorProfile>,
    pub bone_armor: BTreeMap<String, BTreeMap<String, f64>>,
    pub monsters: BTreeMap<String, Monster>,
    pub weapon_aliases: BTreeMap<String, String>,
    pub bone_lists: Vec<Vec<String>>,
    #[serde(default)]
    pub poses: Poses,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Poses {
    pub visuals: BTreeMap<String, u32>,
    pub bodies: Vec<Vec<PosedShape>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PosedShape {
    pub bone: u16,
    pub name: String,
    #[serde(flatten)]
    pub kind: PosedKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PosedKind {
    Sphere {
        center: [f32; 3],
        radius: f32,
    },
    Box {
        center: [f32; 3],
        axes: [[f32; 3]; 3],
        half_size: [f32; 3],
    },
    Cylinder {
        center: [f32; 3],
        direction: [f32; 3],
        height: f32,
        radius: f32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meta {
    pub gamma_version: String,
    pub extracted_at: String,
    pub profile: String,
    pub enabled_mods: u32,
    pub modlist_sha256: String,
    pub script_sha256: BTreeMap<String, String>,
    pub generator: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Constants {
    pub air_resistance_k: f64,
    pub gravity_const: f64,
    pub min_bullet_speed: f64,
    pub actor: ActorDispersion,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActorDispersion {
    pub disp_base: f64,
    pub disp_aim: f64,
    pub disp_vel_factor: f64,
    pub disp_accel_factor: f64,
    pub disp_crouch_factor: f64,
    pub disp_crouch_no_acc_factor: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GboTables {
    pub difficulty_multiplier: BTreeMap<u8, f64>,
    pub bone_ids: BTreeMap<u16, String>,
    pub head_bones: Vec<u16>,
    pub upper_body_group: Vec<u16>,
    pub lower_body_group: Vec<u16>,
    pub stalker_damage: BTreeMap<String, f64>,
    pub hp_rounds: BTreeMap<String, f64>,
    pub snipers: Vec<String>,
    pub integrated_silencer: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ammo {
    pub name: Option<String>,
    pub k_hit: f64,
    pub k_ap: f64,
    pub k_air_resistance: Option<f64>,
    pub k_bullet_speed: f64,
    pub k_disp: f64,
    pub buck_shot: u32,
    pub k_dist: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Weapon {
    pub name: Option<String>,
    pub class: String,
    pub parent_section: Option<String>,
    pub hit_power: Vec<f64>,
    pub bullet_speed: f64,
    pub fire_distance: f64,
    pub fire_dispersion_base: f64,
    pub ap_modifier: f64,
    pub ammo_class: Vec<String>,
    pub silencer_status: i32,
    pub silencer_names: Vec<String>,
    pub pdm: BTreeMap<String, f64>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conversions: Vec<Conversion>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conversion {
    pub ammo_class: Vec<String>,
    pub hit_power: Vec<f64>,
    pub bullet_speed: f64,
    pub fire_distance: f64,
    pub fire_dispersion_base: f64,
    pub silencer_status: i32,
    pub silencer_names: Vec<String>,
}

impl Weapon {
    pub fn conversion_for(&self, ammo: &str) -> Option<&Conversion> {
        self.conversions
            .iter()
            .find(|c| c.ammo_class.iter().any(|a| a == ammo))
    }

    pub fn converted(&self, c: &Conversion) -> Weapon {
        Weapon {
            ammo_class: c.ammo_class.clone(),
            hit_power: c.hit_power.clone(),
            bullet_speed: c.bullet_speed,
            fire_distance: c.fire_distance,
            fire_dispersion_base: c.fire_dispersion_base,
            silencer_status: c.silencer_status,
            silencer_names: c.silencer_names.clone(),
            ..self.clone()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Silencer {
    pub name: Option<String>,
    pub bullet_hit_power_k: f64,
    pub bullet_speed_k: f64,
    pub fire_dispersion_base_k: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArmorProfile {
    pub hit_fraction_npc: f64,
    pub ap_scale: f64,
    pub bone_profile: String,
    pub head_profile: String,
    pub npc_visuals: u32,
    pub sample_visual: Option<String>,
    #[serde(default)]
    pub npcs: u32,
    #[serde(default)]
    pub suits: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Monster {
    pub class: String,
    pub species: String,
    pub visual: Option<String>,
    pub bone_list: Option<u32>,
    pub skin_armor: f64,
    pub hit_fraction: f64,
    pub has_protections: bool,
    pub fire_wound_immunity: f64,
    pub health_hit_part: f64,
    pub default_hit_scale: f64,
    pub bone_hit_scale: BTreeMap<String, f64>,
    pub damage_section_found: bool,
}
