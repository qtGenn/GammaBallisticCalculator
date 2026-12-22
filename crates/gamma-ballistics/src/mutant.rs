use crate::{barrel_corr, difficulty_mult, f32r, gbo_falloff, Conditions, Error, Factor, Resolved};
use gamma_data::Snapshot;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MutantTarget {
    pub section: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MutantHit {
    pub bone: String,
    pub bone_id: u16,
    pub damage: f64,
    pub out_of_range: bool,
    pub critical: bool,
    pub factors: Vec<Factor>,
}

pub fn speed_factor(s: &Snapshot, v0: f64, distance: f64) -> f64 {
    let k = s.constants.air_resistance_k;
    let g = s.constants.gravity_const;
    if v0 <= 0.0 {
        return 0.0;
    }
    let tp = (1.0 / k - 0.1).max(0.0);
    let x1 = v0 * (tp - k * tp * tp / 2.0);
    let (t, vx) = if distance <= x1 {
        let t = (1.0 - (1.0 - 2.0 * k * distance / v0).max(0.0).sqrt()) / k;
        (t, v0 * (1.0 - k * t).max(0.0))
    } else {
        let vx = v0 * (1.0 - k * tp);
        (tp + (distance - x1) / vx, vx)
    };
    let speed = (vx * vx + (g * t) * (g * t)).sqrt();
    if speed < s.constants.min_bullet_speed {
        return 0.0;
    }
    speed / v0
}

const SUBSTRINGS: [(&str, f64, &[u16], f64); 10] = [
    ("gigant", 0.85, &[1], 2.00),
    ("chimera", 0.75, &[33, 24, 25, 23, 28], 2.00),
    ("boar", 0.95, &[], 1.0),
    ("bloodsucker", 0.85, &[14], 1.40),
    ("psysucker", 0.85, &[14], 1.60),
    ("flesh", 0.95, &[13], 1.30),
    ("zombi", 0.80, &[12], 2.00),
    ("snork", 1.10, &[4, 5], 2.00),
    ("lurker", 0.85, &[25, 26, 28, 23], 1.50),
    ("fracture", 0.60, &[12, 13], 2.20),
];

fn ammo_mult(ammo: &str, giant: bool) -> f64 {
    let mut m = 0.85;
    let is = |list: &[&str]| list.contains(&ammo);
    if is(&["ammo_12x70_buck", "ammo_12x70_buck_bad", "ammo_20x70_buck"]) {
        m = 0.90;
    }
    if is(&[
        "ammo_23x75_shrapnel",
        "ammo_12x76_zhekan",
        "ammo_12x76_zhekan_bad",
        "ammo_23x75_barrikada",
        "ammo_9x19_pbp",
        "ammo_9x19_pbp_bad",
        "ammo_9x18_pmm",
        "ammo_9x18_pmm_bad",
        "ammo_5.45x39_ep",
        "ammo_5.45x39_ep_bad",
        "ammo_5.56x45_ss190",
        "ammo_5.56x45_ss190_bad",
        "ammo_7.62x25_ps",
        "ammo_7.62x25_ps_bad",
        "ammo_357_hp_mag",
        "ammo_357_hp_mag_bad",
        "ammo_11.43x23_hydro",
        "ammo_11.43x23_hydro_bad",
        "ammo_11.43x23_fmj",
        "ammo_11.43x23_fmj_bad",
    ]) {
        m = 1.00;
    }
    if is(&["ammo_7.62x25_p", "ammo_7.62x25_p_bad"]) {
        m = 1.75;
    }
    if giant {
        if is(&["ammo_12x70_buck", "ammo_12x70_buck_bad", "ammo_20x70_buck"]) {
            m = 1.4;
        }
        if is(&["ammo_23x75_shrapnel"]) {
            m = 2.2;
        }
        if is(&["ammo_23x75_barrikada"]) {
            m = 2.3;
        }
        if is(&[
            "ammo_357_hp_mag",
            "ammo_357_hp_mag_bad",
            "ammo_11.43x23_hydro",
            "ammo_11.43x23_hydro_bad",
        ]) {
            m = 1.3;
        }
        if is(&["ammo_7.62x25_p", "ammo_7.62x25_p_bad"]) {
            m = 2.00;
        }
    }
    m
}

pub fn mutant_bones<'a>(s: &'a Snapshot, t: &MutantTarget) -> Result<&'a [String], Error> {
    let m = s
        .monsters
        .get(&t.section)
        .ok_or_else(|| Error::UnknownMonster(t.section.clone()))?;
    Ok(m.bone_list
        .and_then(|i| s.bone_lists.get(i as usize))
        .map(|v| v.as_slice())
        .unwrap_or(&[]))
}

pub fn mutant_hit(
    s: &Snapshot,
    r: &Resolved,
    c: &Conditions,
    t: &MutantTarget,
    bone: &str,
) -> Result<MutantHit, Error> {
    let m = s
        .monsters
        .get(&t.section)
        .ok_or_else(|| Error::UnknownMonster(t.section.clone()))?;
    let bones = mutant_bones(s, t)?;
    let bone_id = bones
        .iter()
        .position(|b| b == bone)
        .ok_or_else(|| Error::UnknownBone(bone.to_string()))? as u16;

    let dist = f32r(c.distance);
    let k_hit = f32r(r.ammo.k_hit) as f32;
    let sil_k = r
        .attached_silencer
        .map(|(sl, _)| sl.bullet_hit_power_k as f32)
        .unwrap_or(1.0);
    let out_of_range = !crate::bullet_arrives(s, r, c.distance);
    let sf = if out_of_range {
        0.0
    } else {
        speed_factor(s, crate::muzzle_velocity(r), dist) as f32
    };

    let mut power: f32 = r.hit_power_engine as f32 * sil_k * k_hit;
    power *= sf * c.hit_pwr_modif as f32;
    let ap = (r.ammo.k_ap as f32) * (r.ap_modifier as f32);
    let skin = m.skin_armor as f32;
    let hf = m.hit_fraction as f32;
    let skin_factor = if skin.abs() > 1e-7 && ap > skin {
        ((ap - skin) / ap).max(hf)
    } else {
        hf
    };
    power *= skin_factor;

    let name = t.name.as_deref().unwrap_or(&t.section);
    let mut spec = 1.0;
    let mut crit = 1.0;
    for (sub, sp, ids, cm) in SUBSTRINGS {
        if name.contains(sub) {
            spec = sp;
            if ids.contains(&bone_id) {
                crit = cm;
            }
        }
    }
    let giant = name.contains("gigant");
    let am = ammo_mult(r.ammo_section, giant);
    let air = r.ammo.k_air_resistance.map(f32r).unwrap_or(0.05);
    let falloff = gbo_falloff(dist, air);
    let barrel = barrel_corr(r.barrel);
    let diff = difficulty_mult(s, c.difficulty)?;
    let gbo = 1.0 / falloff * 0.85 * am * spec * crit * barrel * diff;
    let mut p = (power as f64 * gbo) as f32;

    let scale = m
        .bone_hit_scale
        .get(bone)
        .copied()
        .unwrap_or(m.default_hit_scale) as f32;
    p *= m.fire_wound_immunity as f32;
    let damage = p * m.health_hit_part as f32 * scale;

    let factors = vec![
        Factor::base("hit_power", r.hit_power_engine),
        Factor::mul("silencer", sil_k as f64),
        Factor::mul("k_hit", k_hit as f64),
        Factor::mul("bullet speed falloff", sf as f64),
        Factor::mul("hit power modifier", c.hit_pwr_modif),
        Factor::mul("skin armor", skin_factor as f64),
        Factor::mul("GBO distance falloff", 1.0 / falloff),
        Factor::mul("GBO mutant 0.85", 0.85),
        Factor::mul("GBO ammo", am),
        Factor::mul("GBO species", spec),
        Factor::mul("GBO critical bone", crit),
        Factor::mul("barrel", barrel),
        Factor::mul("difficulty", diff),
        Factor::mul("fire wound immunity", m.fire_wound_immunity),
        Factor::mul("health_hit_part", m.health_hit_part),
        Factor::mul("bone hit scale", scale as f64),
    ];
    Ok(MutantHit {
        bone: bone.to_string(),
        bone_id,
        damage: damage as f64,
        out_of_range,
        critical: crit > 1.0,
        factors,
    })
}
