use gamma_ballistics::browse;
use gamma_ballistics::catalog::{
    TargetSpec, Variant, CURATED_ARMOR, CURATED_MUTANTS, DIFFICULTIES,
};
use gamma_ballistics::realistic::{aim_labels, Stance};
use gamma_ballistics::{Conditions, Faction, Loadout, MutantTarget, Silencer, StalkerTarget};
use gamma_data::Snapshot;

pub const MAX_PINS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Zones,
    Compare,
    Range,
    Matrix,
    Data,
    About,
}

impl View {
    pub const ALL: [View; 6] = [
        View::Zones,
        View::Compare,
        View::Range,
        View::Matrix,
        View::Data,
        View::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            View::Zones => "Zones",
            View::Compare => "Compare",
            View::Range => "Range",
            View::Matrix => "Matrix",
            View::Data => "Data",
            View::About => "About",
        }
    }

    fn key(self) -> &'static str {
        match self {
            View::Zones => "zones",
            View::Compare => "compare",
            View::Range => "range",
            View::Matrix => "matrix",
            View::Data => "data",
            View::About => "about",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gun {
    pub weapon: String,
    pub ammo: String,
    pub barrel: f64,
    pub silencer: Option<String>,
    pub silencer_condition: f64,
    pub converted: bool,
}

impl Gun {
    pub fn loadout(&self) -> Loadout {
        let mut l = Loadout::new(&self.weapon, &self.ammo);
        l.barrel = self.barrel;
        l.converted = self.converted;
        l.silencer = self.silencer.as_ref().map(|s| Silencer {
            section: s.clone(),
            condition: self.silencer_condition,
        });
        l
    }

    pub fn title(&self, s: &Snapshot) -> String {
        let weapon = if self.weapon.is_empty() {
            "No weapon".to_string()
        } else {
            browse::weapon_label(s, &self.weapon)
        };
        let ammo = if self.ammo.is_empty() {
            "no ammo".to_string()
        } else {
            browse::ammo_label(s, &self.ammo)
        };
        format!("{weapon} · {ammo}")
    }

    pub fn complete(&self) -> bool {
        !self.weapon.is_empty() && !self.ammo.is_empty()
    }

    pub fn fix(&mut self, s: &Snapshot) {
        if !s.weapons.contains_key(&self.weapon) {
            self.weapon.clear();
        }
        self.converted &= browse::convertible(s, &self.weapon, &self.ammo);
        let fits = if self.weapon.is_empty() {
            s.ammo.contains_key(&self.ammo)
        } else {
            self.takes(s, self.converted)
        };
        if !fits {
            self.ammo.clear();
        }
        if let Some(sil) = &self.silencer {
            let opts = browse::silencer_options(s, &self.weapon, &self.ammo, self.converted);
            if !opts.contains(sil) {
                self.silencer = None;
            }
        }
        self.barrel = clamp(self.barrel, 0.0, 1.0);
        self.silencer_condition = clamp(self.silencer_condition, 0.0, 1.0);
    }

    fn takes(&self, s: &Snapshot, converted: bool) -> bool {
        browse::usable_ammo(s, &self.weapon, converted).contains(&self.ammo)
    }

    fn match_conversion(&mut self, s: &Snapshot) {
        self.converted = !self.takes(s, false) && self.takes(s, true);
    }

    pub fn pick_weapon(&mut self, s: &Snapshot, weapon: &str) {
        self.weapon = weapon.into();
        if self.converted && !weapon.is_empty() {
            self.match_conversion(s);
        }
    }

    pub fn pick_ammo(&mut self, s: &Snapshot, ammo: &str) {
        self.ammo = ammo.into();
        if ammo.is_empty() || self.weapon.is_empty() || self.takes(s, self.converted) {
            return;
        }
        self.match_conversion(s);
        if !self.takes(s, self.converted) {
            self.weapon.clear();
        }
    }

    pub fn set_converted(&mut self, s: &Snapshot, on: bool) {
        self.converted = on;
        if !self.weapon.is_empty() && !self.ammo.is_empty() && !self.takes(s, on) {
            self.ammo = browse::usable_ammo(s, &self.weapon, on)
                .into_iter()
                .next()
                .unwrap_or_default();
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    pub gun: Gun,
    pub distance: f64,
    pub mutant: bool,
    pub profile: String,
    pub faction: Faction,
    pub monster: String,
    pub difficulty: u8,
    pub advanced: bool,
    pub leg_meta: bool,
    pub realistic: bool,
    pub aim: String,
    pub stance: Stance,
}

pub const DEFAULT_AIM: &str = "Centre mass";

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        hi
    }
}

impl Setup {
    pub fn new(s: &Snapshot) -> Setup {
        let c = Conditions::default();
        let mut setup = Setup {
            gun: Gun {
                weapon: String::new(),
                ammo: String::new(),
                barrel: 1.0,
                silencer: None,
                silencer_condition: 1.0,
                converted: false,
            },
            distance: 15.0,
            mutant: false,
            profile: String::new(),
            faction: Faction::Other,
            monster: String::new(),
            difficulty: c.difficulty,
            advanced: false,
            leg_meta: c.leg_meta,
            realistic: false,
            aim: DEFAULT_AIM.into(),
            stance: Stance::default(),
        };
        setup.fix(s);
        setup
    }

    pub fn fix(&mut self, s: &Snapshot) {
        self.gun.fix(s);
        self.distance = clamp(self.distance, 0.0, gamma_ballistics::catalog::MAX_DISTANCE);
        if !s.armor_profiles.contains_key(&self.profile) {
            self.profile.clear();
        }
        if !s.monsters.contains_key(&self.monster) {
            self.monster.clear();
        }
        if !aim_labels(self.mutant).contains(&self.aim.as_str()) {
            self.aim = DEFAULT_AIM.into();
        }
        if !DIFFICULTIES.iter().any(|(d, _)| *d == self.difficulty) {
            self.difficulty = Conditions::default().difficulty;
        }
        if !self.advanced {
            self.leg_meta = Conditions::default().leg_meta;
            if let Some((i, v)) = browse::curated_mutant(&self.monster) {
                if v != Variant::Normal {
                    if let Some(n) = CURATED_MUTANTS[i].section(Variant::Normal) {
                        self.monster = n.into();
                    }
                }
            }
            if !self.profile.is_empty() && !CURATED_ARMOR.iter().any(|a| a.profile == self.profile)
            {
                self.advanced = true;
            }
        }
    }

    pub fn missing(&self, need_target: bool) -> Vec<&'static str> {
        let mut m = Vec::new();
        if self.gun.weapon.is_empty() {
            m.push("a weapon");
        }
        if self.gun.ammo.is_empty() {
            m.push("ammo");
        }
        if need_target && !self.mutant && self.profile.is_empty() {
            m.push("an armor");
        }
        if need_target && self.mutant && self.monster.is_empty() {
            m.push("a mutant");
        }
        m
    }

    pub fn conditions(&self) -> Conditions {
        Conditions {
            distance: self.distance,
            difficulty: self.difficulty,
            leg_meta: self.leg_meta,
            ..Default::default()
        }
    }

    pub fn target(&self) -> TargetSpec {
        if self.mutant {
            TargetSpec::Mutant(MutantTarget {
                section: self.monster.clone(),
                name: None,
            })
        } else {
            TargetSpec::Stalker(StalkerTarget {
                profile: self.profile.clone(),
                faction: self.faction,
                invincible: false,
            })
        }
    }

    pub fn target_key(&self) -> String {
        if self.mutant {
            self.monster.clone()
        } else {
            self.profile.clone()
        }
    }

    pub fn target_label(&self) -> String {
        if self.mutant && self.monster.is_empty() {
            "no mutant".to_string()
        } else if self.mutant {
            match browse::curated_mutant(&self.monster) {
                Some((i, v)) if v != Variant::Normal => {
                    format!("{} ({})", CURATED_MUTANTS[i].label, v.label())
                }
                Some((i, _)) => CURATED_MUTANTS[i].label.to_string(),
                None => self.monster.clone(),
            }
        } else if self.profile.is_empty() {
            "no armor".to_string()
        } else {
            let label = CURATED_ARMOR
                .iter()
                .find(|a| a.profile == self.profile)
                .map(|a| a.label.to_string())
                .unwrap_or_else(|| self.profile.clone());
            if self.faction == Faction::Other {
                label
            } else {
                format!("{label} · {}", self.faction.label())
            }
        }
    }

    pub fn pick_target(&mut self, key: &str) {
        if self.mutant {
            self.monster = key.into();
        } else {
            let own = browse::armor_faction(key);
            if own != Faction::Other {
                self.faction = own;
            } else {
                self.faction = self.chosen_faction();
            }
            self.profile = key.into();
        }
    }

    pub fn chosen_faction(&self) -> Faction {
        if self.faction == browse::armor_faction(&self.profile) {
            Faction::Other
        } else {
            self.faction
        }
    }

    pub fn set_target(&mut self, t: &TargetSpec) {
        match t {
            TargetSpec::Stalker(st) => {
                self.mutant = false;
                self.profile = st.profile.clone();
                self.faction = st.faction;
            }
            TargetSpec::Mutant(m) => {
                self.mutant = true;
                self.monster = m.section.clone();
            }
        }
    }
}

fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-' | b'.' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn pct(v: f64) -> String {
    format!("{}", (v * 100.0).round() as i64)
}

fn gun_parts(g: &Gun) -> String {
    let mut p = vec![enc(&g.weapon), enc(&g.ammo), pct(g.barrel)];
    if let Some(sil) = &g.silencer {
        p.push(enc(sil));
        p.push(pct(g.silencer_condition));
    }
    p.join("~")
}

fn parse_gun(v: &str) -> Option<Gun> {
    let p: Vec<String> = v.split('~').map(dec).collect();
    let num = |i: usize| {
        p.get(i)
            .and_then(|x| x.parse::<f64>().ok())
            .map(|x| x / 100.0)
    };
    Some(Gun {
        weapon: p.first()?.clone(),
        ammo: p.get(1).cloned().unwrap_or_default(),
        barrel: num(2).unwrap_or(1.0),
        silencer: p.get(3).cloned().filter(|x| !x.is_empty()),
        silencer_condition: num(4).unwrap_or(1.0),
        converted: false,
    })
}

pub fn to_hash(s: &Setup, view: View, pins: &[Gun]) -> String {
    let mut q = vec![
        format!("g={}", gun_parts(&s.gun)),
        format!("d={}", (s.distance * 10.0).round() / 10.0),
        if s.mutant {
            format!("m={}", enc(&s.monster))
        } else {
            format!("t={}", enc(&s.profile))
        },
    ];
    if s.gun.converted && !s.gun.complete() {
        q.push("cc=1".into());
    }
    if !s.mutant && s.faction != browse::armor_faction(&s.profile) {
        q.push(format!("f={}", s.faction.key()));
    }
    if s.difficulty != Conditions::default().difficulty {
        q.push(format!("diff={}", s.difficulty));
    }
    if s.advanced {
        q.push("adv=1".into());
    }
    if !s.leg_meta {
        q.push("leg=0".into());
    }
    if s.realistic {
        q.push("rl=1".into());
        q.push(format!("aim={}", enc(&s.aim)));
        if s.stance != Stance::default() {
            q.push(format!("st={}", s.stance.key()));
        }
    }
    for p in pins {
        q.push(format!("pin={}", gun_parts(p)));
    }
    if view != View::Zones {
        q.push(format!("v={}", view.key()));
    }
    format!("#{}", q.join("&"))
}

pub fn from_hash(snap: &Snapshot, hash: &str) -> (Setup, View, Vec<Gun>) {
    let mut s = Setup::new(snap);
    let mut view = View::Zones;
    let mut pins = Vec::new();
    let h = hash.trim_start_matches('#');
    if h.is_empty() {
        return (s, view, pins);
    }
    let mut faction = None;
    for kv in h.split('&') {
        let Some((k, v)) = kv.split_once('=') else {
            continue;
        };
        match k {
            "g" => {
                if let Some(mut g) = parse_gun(v) {
                    g.match_conversion(snap);
                    s.gun = g;
                }
            }
            "cc" => s.gun.converted = v == "1",
            "d" => s.distance = v.parse().unwrap_or(s.distance),
            "t" => {
                s.mutant = false;
                s.profile = dec(v);
            }
            "m" => {
                s.mutant = true;
                s.monster = dec(v);
            }
            "f" => faction = Faction::ALL.iter().copied().find(|f| f.key() == v),
            "diff" => s.difficulty = v.parse().unwrap_or(s.difficulty),
            "adv" => s.advanced = v == "1",
            "leg" => s.leg_meta = v != "0",
            "rl" => s.realistic = v == "1",
            "aim" => s.aim = dec(v),
            "st" => {
                s.stance = Stance::ALL
                    .iter()
                    .copied()
                    .find(|x| x.key() == v)
                    .unwrap_or_default()
            }
            "pin" => {
                if let Some(mut g) = parse_gun(v) {
                    g.match_conversion(snap);
                    g.fix(snap);
                    if g.complete() && pins.len() < MAX_PINS && !pins.contains(&g) {
                        pins.push(g);
                    }
                }
            }
            "v" => {
                view = View::ALL
                    .iter()
                    .copied()
                    .find(|x| x.key() == v)
                    .unwrap_or(View::Zones)
            }
            _ => {}
        }
    }
    if !s.mutant {
        s.faction = faction.unwrap_or_else(|| browse::armor_faction(&s.profile));
    }
    s.fix(snap);
    (s, view, pins)
}
