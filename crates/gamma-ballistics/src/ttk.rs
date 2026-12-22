use crate::{
    mutant_hit, stalker_hit, Conditions, Error, HitKind, MutantHit, MutantTarget, Resolved,
    StalkerBone, StalkerHit, StalkerTarget,
};
use gamma_data::Snapshot;

const ROLL_MIN: usize = 25;
const ROLL_MAX: usize = 100;
const ROLLS: f64 = (ROLL_MAX - ROLL_MIN + 1) as f64;
const EPS: f64 = 1e-12;
pub const MAX_HITS: usize = 5000;
const MC_RUNS: usize = 20_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Ttk {
    pub distribution: Vec<(u32, f64)>,
    pub kill_probability: f64,
    pub exact: bool,
}

impl Ttk {
    pub fn min(&self) -> Option<u32> {
        self.distribution
            .iter()
            .find(|(_, p)| *p > 0.0)
            .map(|(n, _)| *n)
    }

    pub fn max(&self) -> Option<u32> {
        if self.kill_probability < 1.0 - 1e-9 {
            return None;
        }
        self.distribution
            .iter()
            .rev()
            .find(|(_, p)| *p > 0.0)
            .map(|(n, _)| *n)
    }

    pub fn quantile(&self, q: f64) -> Option<u32> {
        let mut acc = 0.0;
        for (n, p) in &self.distribution {
            acc += p;
            if acc >= q - 1e-9 {
                return Some(*n);
            }
        }
        None
    }

    pub fn expected(&self) -> Option<f64> {
        if self.kill_probability < 1.0 - 1e-9 {
            return None;
        }
        Some(self.distribution.iter().map(|(n, p)| *n as f64 * p).sum())
    }

    pub(crate) fn from_cdf(cdf: &[f64], exact: bool) -> Ttk {
        let mut distribution = Vec::new();
        let mut prev = 0.0;
        for (i, &f) in cdf.iter().enumerate() {
            let p = (f - prev).max(0.0);
            if p > 1e-15 {
                distribution.push((i as u32 + 1, p));
            }
            prev = prev.max(f);
        }
        Ttk {
            distribution,
            kill_probability: prev.min(1.0),
            exact,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngagementHit {
    pub shot: u32,
    pub pellet: u32,
    pub bone: String,
    pub kind: HitKind,
    pub armor_before: f64,
    pub armor_after: f64,
    pub damage_min: f64,
    pub damage_avg: f64,
    pub damage_max: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Engagement {
    pub first_hit: StalkerHit,
    pub hits: Vec<EngagementHit>,
    pub ttk: Ttk,
}

pub fn stalker_engagement(
    s: &Snapshot,
    r: &Resolved,
    c: &Conditions,
    t: &StalkerTarget,
    bone_id: u16,
    max_shots: u32,
) -> Result<Engagement, Error> {
    let options = StalkerBone::resolve(s, bone_id);
    let hits: Vec<StalkerHit> = options
        .iter()
        .map(|b| stalker_hit(s, r, c, t, b))
        .collect::<Result<_, _>>()?;
    let pellets = r.pellets() as usize;
    let max_hits = (max_shots as usize * pellets).min(MAX_HITS);
    let shots = max_hits / pellets;

    let log = sequence_log(&hits[0], pellets, max_hits.min(200));
    let ttk = if hits.len() == 1 {
        exact_single_bone(&hits[0], pellets, shots)
    } else {
        monte_carlo(&hits, pellets, shots)
    };
    Ok(Engagement {
        first_hit: hits[0].clone(),
        hits: log,
        ttk,
    })
}

fn sequence_log(h: &StalkerHit, pellets: usize, n: usize) -> Vec<EngagementHit> {
    let mut armor = h.bone_armor;
    let mut out = Vec::with_capacity(n);
    for j in 0..n {
        let (kind, after) = h.resolve(armor);
        let (lo, avg, hi) = match kind {
            HitKind::Penetrated => (h.damage, h.damage, h.damage),
            HitKind::BrokeThrough => {
                let d = h.damage * h.hit_fraction;
                (d, d, d)
            }
            HitKind::Concussion => {
                let c = h.concussion_per_roll();
                (c * ROLL_MIN as f64, c * 62.5, c * ROLL_MAX as f64)
            }
        };
        out.push(EngagementHit {
            shot: (j / pellets) as u32 + 1,
            pellet: (j % pellets) as u32 + 1,
            bone: h.bone.clone(),
            kind,
            armor_before: armor,
            armor_after: after,
            damage_min: lo,
            damage_avg: avg,
            damage_max: hi,
        });
        armor = after;
    }
    out
}

fn exact_single_bone(h: &StalkerHit, pellets: usize, shots: usize) -> Ttk {
    let c = h.concussion_per_roll();
    let mut armor = h.bone_armor;
    let mut det = 0.0;
    let mut k = 0usize;
    let mut dist: Vec<f64> = vec![1.0];
    let mut cdf = Vec::with_capacity(shots);
    for _shot in 0..shots {
        for _ in 0..pellets {
            let (kind, after) = h.resolve(armor);
            armor = after;
            match kind {
                HitKind::Penetrated => det += h.damage,
                HitKind::BrokeThrough => det += h.damage * h.hit_fraction,
                HitKind::Concussion => {
                    if c > 0.0 {
                        dist = convolve_roll(&dist);
                        k += 1;
                    }
                }
            }
        }
        let need = 1.0 - det;
        let p = if need <= EPS {
            1.0
        } else if c <= 0.0 || k == 0 {
            0.0
        } else {
            let base = ROLL_MIN * k;
            dist.iter()
                .enumerate()
                .filter(|(i, _)| c * (base + i) as f64 >= need - EPS)
                .map(|(_, p)| p)
                .sum()
        };
        cdf.push(p);
        if p >= 1.0 - 1e-15 {
            break;
        }
    }
    Ttk::from_cdf(&cdf, true)
}

fn convolve_roll(prev: &[f64]) -> Vec<f64> {
    let width = ROLL_MAX - ROLL_MIN;
    let mut out = vec![0.0; prev.len() + width];
    let mut prefix = vec![0.0; prev.len() + 1];
    for (i, p) in prev.iter().enumerate() {
        prefix[i + 1] = prefix[i] + p;
    }
    for (j, o) in out.iter_mut().enumerate() {
        let hi = (j + 1).min(prev.len());
        let lo = j.saturating_sub(width);
        if hi > lo {
            *o = (prefix[hi] - prefix[lo]) / ROLLS;
        }
    }
    out
}

pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub(crate) fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    pub(crate) fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub(crate) fn unit_open(&mut self) -> f64 {
        ((self.next() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
}

fn monte_carlo(options: &[StalkerHit], pellets: usize, shots: usize) -> Ttk {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut kills = vec![0u32; shots];
    for _ in 0..MC_RUNS {
        let mut armor: Option<f64> = None;
        let mut health = 1.0;
        'run: for kill in kills.iter_mut() {
            for _ in 0..pellets {
                let h = &options[rng.below(options.len() as u64) as usize];
                let a = *armor.get_or_insert(h.bone_armor);
                let (kind, after) = h.resolve(a);
                armor = Some(after);
                health -= match kind {
                    HitKind::Penetrated => h.damage,
                    HitKind::BrokeThrough => h.damage * h.hit_fraction,
                    HitKind::Concussion => {
                        h.concussion_per_roll() * (ROLL_MIN as u64 + rng.below(ROLLS as u64)) as f64
                    }
                };
                if health <= EPS {
                    *kill += 1;
                    break 'run;
                }
            }
        }
    }
    let mut acc = 0.0;
    let cdf: Vec<f64> = kills
        .iter()
        .map(|k| {
            acc += *k as f64 / MC_RUNS as f64;
            acc
        })
        .collect();
    let end = cdf
        .iter()
        .position(|p| *p >= 1.0 - 1e-15)
        .map(|i| i + 1)
        .unwrap_or(cdf.len());
    Ttk::from_cdf(&cdf[..end], false)
}

pub fn mutant_ttk(
    s: &Snapshot,
    r: &Resolved,
    c: &Conditions,
    t: &MutantTarget,
    bone: &str,
    max_shots: u32,
) -> Result<(MutantHit, Ttk), Error> {
    let hit = mutant_hit(s, r, c, t, bone)?;
    let d = hit.damage as f32;
    let mut health: f32 = 1.0;
    let mut cdf = Vec::new();
    for _ in 0..max_shots {
        for _ in 0..r.pellets() {
            health -= d;
        }
        let dead = health <= 0.0;
        cdf.push(if dead { 1.0 } else { 0.0 });
        if dead || d <= 0.0 {
            break;
        }
    }
    Ok((hit, Ttk::from_cdf(&cdf, true)))
}
