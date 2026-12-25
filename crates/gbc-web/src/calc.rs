use crate::state::{Gun, Setup};
use gamma_ballistics::catalog::{self, MatrixRow, SweepPoint, TargetSpec, ZoneKey, ZoneResult};
use gamma_ballistics::realistic::{self, Realistic};
use gamma_ballistics::{browse, Resolved, Ttk};
use gamma_data::Snapshot;

pub const MAX_SHOTS: u32 = 500;
pub const SWEEP_STEPS: usize = 60;

#[derive(Debug, Clone, PartialEq)]
pub struct Evaluated {
    pub title: String,
    pub pellets: u32,
    pub max_range: f64,
    pub notes: Vec<String>,
    pub zones: Result<Vec<ZoneResult>, String>,
}

pub fn evaluate(s: &Snapshot, setup: &Setup, gun: &Gun) -> Evaluated {
    let l = gun.loadout();
    let title = gun.title(s);
    let r = match Resolved::new(s, &l) {
        Ok(r) => r,
        Err(e) => {
            return Evaluated {
                title,
                pellets: 1,
                max_range: 0.0,
                notes: Vec::new(),
                zones: Err(e.to_string()),
            }
        }
    };
    let c = setup.conditions();
    let mut notes = Vec::new();
    if !r.ammo_fits() {
        notes.push("This ammo doesn't fit this weapon.".into());
    }
    let range = catalog::max_range(&r);
    if setup.distance > range {
        notes.push(format!(
            "Beyond this weapon's max range ({range:.0} m): bullets vanish before they arrive."
        ));
    }
    let zones = catalog::zones(s, &r, &c, &setup.target(), MAX_SHOTS).map_err(|e| e.to_string());
    Evaluated {
        title,
        pellets: r.pellets(),
        max_range: range,
        notes,
        zones,
    }
}

pub fn zone_for(s: &Snapshot, setup: &Setup, gun: &Gun, key: &ZoneKey) -> Option<(f64, Ttk)> {
    let l = gun.loadout();
    let r = Resolved::new(s, &l).ok()?;
    catalog::zone_eval(s, &r, &setup.conditions(), &setup.target(), key, MAX_SHOTS).ok()
}

pub fn realistic_for(s: &Snapshot, setup: &Setup, gun: &Gun) -> Result<Realistic, String> {
    let l = gun.loadout();
    let r = Resolved::new(s, &l).map_err(|e| e.to_string())?;
    realistic::realistic(
        s,
        &r,
        &setup.conditions(),
        &setup.target(),
        &setup.aim,
        setup.stance,
        MAX_SHOTS,
    )
    .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub name: String,
    pub points: Vec<SweepPoint>,
}

pub fn sweep(s: &Snapshot, setup: &Setup, guns: &[Gun], key: &ZoneKey) -> (f64, Vec<Series>) {
    let ranges: Vec<f64> = guns
        .iter()
        .filter_map(|g| {
            let l = g.loadout();
            Resolved::new(s, &l).ok().map(|r| catalog::max_range(&r))
        })
        .collect();
    let top = ranges
        .iter()
        .copied()
        .fold(0.0, f64::max)
        .clamp(10.0, catalog::MAX_DISTANCE);
    let top = ((top / 10.0).ceil() * 10.0).min(catalog::MAX_DISTANCE);
    let distances: Vec<f64> = (0..=SWEEP_STEPS)
        .map(|i| top * i as f64 / SWEEP_STEPS as f64)
        .collect();
    let c = setup.conditions();
    let t = setup.target();
    let series = guns
        .iter()
        .filter_map(|g| {
            let l = g.loadout();
            let r = Resolved::new(s, &l).ok()?;
            let points = catalog::sweep(s, &r, &c, &t, key, &distances, MAX_SHOTS).ok()?;
            Some(Series {
                name: g.title(s),
                points,
            })
        })
        .collect();
    (top, series)
}

pub fn matrix(s: &Snapshot, setup: &Setup) -> Result<Vec<MatrixRow>, String> {
    let l = setup.gun.loadout();
    let r = Resolved::new(s, &l).map_err(|e| e.to_string())?;
    let faction = if setup.advanced {
        setup.faction
    } else {
        setup.chosen_faction()
    };
    let rows: Vec<(String, TargetSpec)> =
        browse::matrix_targets(s, setup.mutant, setup.advanced, faction);
    catalog::matrix(s, &r, &setup.conditions(), rows, MAX_SHOTS).map_err(|e| e.to_string())
}

pub fn ttk_class(t: &Ttk) -> &'static str {
    match t.min() {
        Some(1) => "k1",
        Some(n) if n <= 3 => "k2",
        Some(n) if n <= 8 => "k3",
        Some(_) => "k4",
        None => "k5",
    }
}

pub fn ttk_text(t: &Ttk) -> String {
    let mark = if t.exact { "" } else { " ~" };
    format!("{}{mark}", catalog::ttk_text(t, MAX_SHOTS))
}

pub fn pct(v: f64) -> String {
    let p = v * 100.0;
    if p == 0.0 {
        "0%".into()
    } else if p < 0.1 {
        format!("{p:.3}%")
    } else if p < 10.0 {
        format!("{p:.2}%")
    } else {
        format!("{p:.1}%")
    }
}
