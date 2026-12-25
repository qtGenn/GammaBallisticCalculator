use crate::catalog::{bone_label, TargetSpec, ZoneKey, ZoneResult};
use crate::stalker::{stalker_hit, StalkerBone};
use crate::ttk::{Rng, Ttk};
use crate::{mutant_hit, Conditions, Error, HitKind, Resolved, StalkerHit};
use gamma_data::{PosedKind, PosedShape, Snapshot};

const RAYS: usize = 30_000;
const RUNS: usize = 10_000;
const MIN_RUNS: usize = 1_000;
const BUDGET: u64 = 12_000_000;
const GRID: f64 = 0.015;
const ROLL_MIN: u64 = 25;
const ROLLS: u64 = 76;
const NRAND_SCALE: f64 = 1.0 / 0.7975;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stance {
    #[default]
    Aimed,
    Hip,
    HipCrouched,
}

impl Stance {
    pub const ALL: [Stance; 3] = [Stance::Aimed, Stance::Hip, Stance::HipCrouched];

    pub fn label(self) -> &'static str {
        match self {
            Stance::Aimed => "Aiming down sights",
            Stance::Hip => "Hip fire",
            Stance::HipCrouched => "Hip fire, crouched",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Stance::Aimed => "ads",
            Stance::Hip => "hip",
            Stance::HipCrouched => "hipc",
        }
    }
}

pub const STALKER_AIMS: &[(&str, &[u16])] = &[
    ("Head", &[15]),
    ("Upper chest", &[13]),
    ("Centre mass", &[12]),
    ("Stomach", &[11]),
    ("Pelvis", &[2]),
    ("Legs", &[3, 7]),
];

pub const MUTANT_AIMS: &[&str] = &["Head", "Centre mass"];

pub fn aim_labels(mutant: bool) -> Vec<&'static str> {
    if mutant {
        MUTANT_AIMS.to_vec()
    } else {
        STALKER_AIMS.iter().map(|(l, _)| *l).collect()
    }
}

pub fn dispersion(s: &Snapshot, r: &Resolved, stance: Stance) -> f64 {
    let a = &s.constants.actor;
    let w = &r.weapon;
    let pdm = |k: &str| w.pdm.get(k).copied().unwrap_or(1.0);
    let sil = r
        .attached_silencer
        .map(|(x, _)| x.fire_dispersion_base_k)
        .unwrap_or(1.0);
    let gun = w.fire_dispersion_base.to_radians() * sil * r.ammo.k_disp;
    let shooter = match stance {
        Stance::Aimed => a.disp_aim.to_radians(),
        Stance::Hip | Stance::HipCrouched => {
            let mut d = a.disp_base.to_radians() * pdm("PDM_disp_base");
            if stance == Stance::Hip {
                d *= 1.0 + a.disp_accel_factor * pdm("PDM_disp_accel_factor");
            } else {
                d *= 1.0 + a.disp_crouch_factor * pdm("PDM_disp_crouch");
                d *= 1.0 + a.disp_crouch_no_acc_factor * pdm("PDM_disp_crouch_no_acc");
            }
            if r.pellets() > 1 {
                d *= pdm("PDM_disp_buckshot");
            }
            d
        }
    };
    gun + shooter
}

pub fn body<'a>(s: &'a Snapshot, t: &TargetSpec) -> Option<&'a [PosedShape]> {
    let visual = match t {
        TargetSpec::Stalker(st) => s
            .armor_profiles
            .get(&st.profile)
            .and_then(|p| p.sample_visual.as_deref())
            .filter(|v| s.poses.visuals.contains_key(*v))
            .or_else(|| {
                s.poses
                    .visuals
                    .keys()
                    .find(|v| v.starts_with("actors/"))
                    .map(String::as_str)
            })?,
        TargetSpec::Mutant(m) => s.monsters.get(&m.section)?.visual.as_deref()?,
    };
    let id = *s.poses.visuals.get(visual)?;
    s.poses.bodies.get(id as usize).map(Vec::as_slice)
}

type V3 = [f64; 3];

fn v(a: [f32; 3]) -> V3 {
    [a[0] as f64, a[1] as f64, a[2] as f64]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 0.0 {
        scale(a, 1.0 / l)
    } else {
        a
    }
}

fn hit_sphere(o: V3, d: V3, c: V3, r: f64) -> Option<f64> {
    let oc = sub(o, c);
    let b = dot(oc, d);
    let q = dot(oc, oc) - r * r;
    let disc = b * b - q;
    if disc < 0.0 {
        return None;
    }
    let s = disc.sqrt();
    [-b - s, -b + s].into_iter().find(|t| *t >= 0.0)
}

fn hit_box(o: V3, d: V3, c: V3, axes: &[[f32; 3]; 3], h: [f32; 3]) -> Option<f64> {
    let oc = sub(o, c);
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for k in 0..3 {
        let a = norm(v(axes[k]));
        let p = dot(oc, a);
        let q = dot(d, a);
        let e = h[k] as f64;
        if q.abs() < 1e-12 {
            if p.abs() > e {
                return None;
            }
            continue;
        }
        let (t1, t2) = ((-e - p) / q, (e - p) / q);
        lo = lo.max(t1.min(t2));
        hi = hi.min(t1.max(t2));
        if lo > hi {
            return None;
        }
    }
    if hi < 0.0 {
        None
    } else {
        Some(lo.max(0.0))
    }
}

fn hit_cylinder(o: V3, d: V3, c: V3, axis: V3, height: f64, r: f64) -> Option<f64> {
    let u = norm(axis);
    let oc = sub(o, c);
    let (ou, du) = (dot(oc, u), dot(d, u));
    let op = sub(oc, scale(u, ou));
    let dp = sub(d, scale(u, du));
    let half = height / 2.0;
    let mut best: Option<f64> = None;
    let mut take = |t: f64| {
        if t >= 0.0 && best.is_none_or(|b| t < b) {
            best = Some(t);
        }
    };
    let a = dot(dp, dp);
    if a > 1e-12 {
        let b = dot(op, dp);
        let q = dot(op, op) - r * r;
        let disc = b * b - a * q;
        if disc >= 0.0 {
            let s = disc.sqrt();
            for t in [(-b - s) / a, (-b + s) / a] {
                if (ou + t * du).abs() <= half {
                    take(t);
                }
            }
        }
    }
    if du.abs() > 1e-12 {
        for cap in [-half, half] {
            let t = (cap - ou) / du;
            let p = [op[0] + t * dp[0], op[1] + t * dp[1], op[2] + t * dp[2]];
            if dot(p, p) <= r * r {
                take(t);
            }
        }
    }
    best
}

fn hit_shape(o: V3, d: V3, s: &PosedShape) -> Option<f64> {
    match &s.kind {
        PosedKind::Sphere { center, radius } => hit_sphere(o, d, v(*center), *radius as f64),
        PosedKind::Box {
            center,
            axes,
            half_size,
        } => hit_box(o, d, v(*center), axes, *half_size),
        PosedKind::Cylinder {
            center,
            direction,
            height,
            radius,
        } => hit_cylinder(
            o,
            d,
            v(*center),
            v(*direction),
            *height as f64,
            *radius as f64,
        ),
    }
}

pub fn cast(body: &[PosedShape], o: V3, d: V3) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for (i, s) in body.iter().enumerate() {
        if let Some(t) = hit_shape(o, d, s) {
            if best.is_none_or(|(b, _)| t < b) {
                best = Some((t, i));
            }
        }
    }
    best.map(|(_, i)| i)
}

fn extent(s: &PosedShape) -> (V3, V3) {
    let (c, e) = match &s.kind {
        PosedKind::Sphere { center, radius } => (v(*center), [*radius as f64; 3]),
        PosedKind::Box {
            center,
            axes,
            half_size,
        } => {
            let mut e = [0.0; 3];
            for k in 0..3 {
                let a = v(axes[k]);
                for (j, ej) in e.iter_mut().enumerate() {
                    *ej += (a[j] * half_size[k] as f64).abs();
                }
            }
            (v(*center), e)
        }
        PosedKind::Cylinder {
            center,
            direction,
            height,
            radius,
        } => {
            let u = norm(v(*direction));
            let h = *height as f64 / 2.0;
            let r = *radius as f64;
            (
                v(*center),
                [u[0].abs() * h + r, u[1].abs() * h + r, u[2].abs() * h + r],
            )
        }
    };
    (sub(c, e), [c[0] + e[0], c[1] + e[1], c[2] + e[2]])
}

pub struct Silhouette {
    pub hits: Vec<(f64, f64, usize)>,
    pub cell: f64,
}

pub fn silhouette(body: &[PosedShape]) -> Silhouette {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for s in body {
        let (a, b) = extent(s);
        for k in 0..3 {
            lo[k] = lo[k].min(a[k]);
            hi[k] = hi[k].max(b[k]);
        }
    }
    let mut hits = Vec::new();
    if !lo[0].is_finite() {
        return Silhouette { hits, cell: GRID };
    }
    let z = hi[2] + 1.0;
    let mut y = lo[1] + GRID / 2.0;
    while y < hi[1] {
        let mut x = lo[0] + GRID / 2.0;
        while x < hi[0] {
            if let Some(i) = cast(body, [x, y, z], [0.0, 0.0, -1.0]) {
                hits.push((x, y, i));
            }
            x += GRID;
        }
        y += GRID;
    }
    Silhouette { hits, cell: GRID }
}

fn centroid<'a>(pts: impl Iterator<Item = &'a (f64, f64, usize)>) -> Option<(f64, f64)> {
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0usize);
    for (x, y, _) in pts {
        sx += x;
        sy += y;
        n += 1;
    }
    (n > 0).then(|| (sx / n as f64, sy / n as f64))
}

fn is_head(name: &str) -> bool {
    name.contains("head")
}

pub fn aim_point(body: &[PosedShape], sil: &Silhouette, mutant: bool, aim: &str) -> (f64, f64) {
    let all = || centroid(sil.hits.iter()).unwrap_or((0.0, 1.0));
    let bones: Vec<u16> = if mutant {
        if aim == "Head" {
            body.iter()
                .filter(|s| is_head(&s.name))
                .map(|s| s.bone)
                .collect()
        } else {
            Vec::new()
        }
    } else {
        STALKER_AIMS
            .iter()
            .find(|(l, _)| *l == aim)
            .map(|(_, b)| b.to_vec())
            .unwrap_or_default()
    };
    if bones.is_empty() {
        return all();
    }
    let best = bones
        .iter()
        .map(|b| {
            let n = sil
                .hits
                .iter()
                .filter(|(_, _, i)| body[*i].bone == *b)
                .count();
            (n, *b)
        })
        .max_by_key(|(n, _)| *n);
    match best {
        Some((n, b)) if n > 0 => {
            centroid(sil.hits.iter().filter(|(_, _, i)| body[*i].bone == b)).unwrap_or_else(all)
        }
        _ => body
            .iter()
            .find(|s| bones.contains(&s.bone))
            .map(|s| {
                let (a, b) = extent(s);
                ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0)
            })
            .unwrap_or_else(all),
    }
}

fn nrand(rng: &mut Rng, sigma: f64) -> f64 {
    if sigma == 0.0 {
        return 0.0;
    }
    let y = loop {
        let y = -rng.unit_open().ln();
        if rng.unit() <= (-(y - 1.0) * (y - 1.0) * 0.5).exp() {
            break y;
        }
    };
    let v = y * sigma * NRAND_SCALE;
    if rng.next() & 1 == 1 {
        v
    } else {
        -v
    }
}

pub fn spread_rays(
    body: &[PosedShape],
    aim: (f64, f64),
    disp: f64,
    distance: f64,
    rays: usize,
) -> Vec<f64> {
    let mut counts = vec![0u32; body.len() + 1];
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    let z = distance.max(1.0);
    let o = [aim.0, aim.1, z];
    for _ in 0..rays {
        let alpha = nrand(&mut rng, disp / 3.0).clamp(-disp, disp);
        let theta = rng.unit() * std::f64::consts::PI;
        let r = alpha.tan();
        let d = norm([r * theta.sin(), r * theta.cos(), -1.0]);
        match cast(body, o, d) {
            Some(i) => counts[i + 1] += 1,
            None => counts[0] += 1,
        }
    }
    counts.iter().map(|c| *c as f64 / rays as f64).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub label: String,
    pub chance: f64,
    pub damage: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Realistic {
    pub aim: String,
    pub stance: Stance,
    pub dispersion: f64,
    pub spread: f64,
    pub hit_chance: f64,
    pub pellets: u32,
    pub parts: Vec<Part>,
    pub top_bone: Option<(u16, String)>,
    pub ttk: Ttk,
}

fn stalker_region(id: u16, name: &str) -> String {
    match id {
        15..=18 => "Head".into(),
        19 => "Jaw".into(),
        14 => "Neck".into(),
        13 => "Upper chest".into(),
        12 => "Chest".into(),
        11 => "Stomach".into(),
        2 => "Pelvis".into(),
        _ => region(name),
    }
}

fn region(name: &str) -> String {
    let n = name.strip_prefix("bip01_").unwrap_or(name);
    let n = n
        .strip_prefix("l_")
        .or_else(|| n.strip_prefix("r_"))
        .unwrap_or(n);
    let base = n.trim_end_matches(|c: char| c.is_ascii_digit());
    match base {
        b if b.starts_with("finger") || b == "hand" => "Hand".into(),
        b if b.starts_with("toe") || b == "foot" => "Foot".into(),
        "clavicle" => "Shoulder".into(),
        "upperarm" => "Upper arm".into(),
        "forearm" => "Forearm".into(),
        b if b.starts_with("eye") => "Head".into(),
        b if b.starts_with("tail") => "Tail".into(),
        _ => {
            let l = bone_label(n);
            if l.is_empty() {
                bone_label(name)
            } else {
                l
            }
        }
    }
}

enum Outcome {
    Stalker(Vec<StalkerHit>),
    Mutant(f32),
}

pub fn realistic(
    s: &Snapshot,
    r: &Resolved,
    c: &Conditions,
    t: &TargetSpec,
    aim: &str,
    stance: Stance,
    max_shots: u32,
) -> Result<Realistic, Error> {
    let body =
        body(s, t).ok_or_else(|| Error::UnknownBone("no hitboxes for this target".into()))?;
    let mutant = matches!(t, TargetSpec::Mutant(_));
    let sil = silhouette(body);
    let point = aim_point(body, &sil, mutant, aim);
    let disp = dispersion(s, r, stance);
    let probs = spread_rays(body, point, disp, c.distance, RAYS);

    let mut outcomes: Vec<Outcome> = Vec::with_capacity(body.len());
    let mut parts: Vec<Part> = Vec::new();
    for (i, shape) in body.iter().enumerate() {
        let p = probs[i + 1];
        let (outcome, label, dmg) = match t {
            TargetSpec::Stalker(st) => {
                let hits: Vec<StalkerHit> = StalkerBone::resolve(s, shape.bone)
                    .iter()
                    .map(|b| stalker_hit(s, r, c, st, b))
                    .collect::<Result<_, _>>()?;
                let dmg = hits.iter().map(|h| h.damage).sum::<f64>() / hits.len() as f64;
                (
                    Outcome::Stalker(hits),
                    stalker_region(shape.bone, &shape.name),
                    dmg,
                )
            }
            TargetSpec::Mutant(m) => {
                let h = mutant_hit(s, r, c, m, &shape.name)?;
                (
                    Outcome::Mutant(h.damage as f32),
                    region(&shape.name),
                    h.damage,
                )
            }
        };
        outcomes.push(outcome);
        if p <= 0.0 {
            continue;
        }
        match parts.iter_mut().find(|x| x.label == label) {
            Some(x) => {
                x.damage = (x.damage * x.chance + dmg * p) / (x.chance + p);
                x.chance += p;
            }
            None => parts.push(Part {
                label,
                chance: p,
                damage: dmg,
            }),
        }
    }
    parts.sort_by(|a, b| b.chance.total_cmp(&a.chance));
    let top_bone = body
        .iter()
        .zip(&probs[1..])
        .filter(|(_, p)| **p > 0.0)
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(sh, _)| (sh.bone, sh.name.clone()));

    let mut cdf_pick = Vec::with_capacity(probs.len());
    let mut acc = 0.0;
    for p in &probs {
        acc += p;
        cdf_pick.push(acc);
    }
    let lethal = outcomes.iter().zip(&probs[1..]).any(|(o, p)| {
        *p > 0.0
            && match o {
                Outcome::Mutant(d) => *d > 0.0,
                Outcome::Stalker(h) => h.iter().any(|h| h.damage > 0.0),
            }
    });
    let ttk = if lethal {
        simulate(
            &outcomes,
            &cdf_pick,
            r.pellets() as usize,
            max_shots as usize,
        )
    } else {
        Ttk::from_cdf(&[], false)
    };

    Ok(Realistic {
        aim: aim.to_string(),
        stance,
        dispersion: disp,
        spread: c.distance * disp.tan(),
        hit_chance: 1.0 - probs[0],
        pellets: r.pellets(),
        parts,
        top_bone,
        ttk,
    })
}

fn simulate(outcomes: &[Outcome], cdf: &[f64], pellets: usize, shots: usize) -> Ttk {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut kills = vec![0u32; shots];
    let total = cdf.last().copied().unwrap_or(1.0);
    let mut armor: Vec<(u16, f64)> = Vec::new();
    let mut used: u64 = 0;
    let mut runs = 0usize;
    while runs < RUNS && (runs < MIN_RUNS || used < BUDGET) {
        runs += 1;
        armor.clear();
        let mut health = 1.0f64;
        let mut mhealth = 1.0f32;
        'run: for kill in kills.iter_mut() {
            for _ in 0..pellets {
                used += 1;
                let u = rng.unit() * total;
                let k = cdf.partition_point(|c| *c <= u).min(cdf.len() - 1);
                if k == 0 {
                    continue;
                }
                match &outcomes[k - 1] {
                    Outcome::Mutant(d) => {
                        mhealth -= d;
                        if mhealth <= 0.0 {
                            *kill += 1;
                            break 'run;
                        }
                    }
                    Outcome::Stalker(opts) => {
                        let h = &opts[rng.below(opts.len() as u64) as usize];
                        let slot = match armor.iter().position(|(g, _)| *g == h.group) {
                            Some(i) => i,
                            None => {
                                armor.push((h.group, h.bone_armor));
                                armor.len() - 1
                            }
                        };
                        let (kind, after) = h.resolve(armor[slot].1);
                        armor[slot].1 = after;
                        health -= match kind {
                            HitKind::Penetrated => h.damage,
                            HitKind::BrokeThrough => h.damage * h.hit_fraction,
                            HitKind::Concussion => {
                                h.concussion_per_roll() * (ROLL_MIN + rng.below(ROLLS)) as f64
                            }
                        };
                        if health <= 1e-12 {
                            *kill += 1;
                            break 'run;
                        }
                    }
                }
            }
        }
    }
    let mut acc = 0.0;
    let cdf: Vec<f64> = kills
        .iter()
        .map(|k| {
            acc += *k as f64 / runs as f64;
            acc
        })
        .collect();
    let end = cdf
        .iter()
        .position(|p| *p >= 1.0 - 1e-15)
        .map(|i| i + 1)
        .unwrap_or_else(|| {
            cdf.iter()
                .rposition(|p| *p > 0.0)
                .map(|i| i + 1)
                .unwrap_or(0)
        });
    Ttk::from_cdf(&cdf[..end], false)
}

pub fn best_zone(zs: &[ZoneResult], top: &(u16, String)) -> Option<usize> {
    zs.iter()
        .position(|z| z.key == ZoneKey::Stalker(top.0))
        .or_else(|| zs.iter().position(|z| z.bones.contains(&top.1)))
        .or_else(|| {
            zs.iter()
                .position(|z| matches!(z.key, ZoneKey::Mutant(_)) && z.label == "Any other bone")
        })
}
