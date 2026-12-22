use crate::calc::{self, pct, ttk_class, ttk_text, MAX_SHOTS, SWEEP_STEPS};
use crate::chart::{self, Metric};
use crate::state::{Gun, Setup, View, MAX_PINS};
use crate::{snap, Ctx};
use gamma_ballistics::browse::{self, Tab};
use gamma_ballistics::catalog::{
    self, ttk_sort_key, ZoneDetail, ZoneKey, ZoneResult, DIFFICULTIES,
};
use gamma_ballistics::realistic::{self, Realistic};
use gamma_ballistics::{Factor, HitKind, Op, Ttk};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

fn ttk_cell(t: &Ttk) -> impl IntoView {
    let class = ttk_class(t);
    let text = ttk_text(t);
    view! { <td class=format!("ttk {class}")>{text}</td> }
}

fn head(title: AnyView, st: &Setup) -> impl IntoView {
    let difficulty = DIFFICULTIES
        .iter()
        .find(|(d, _)| *d == st.difficulty)
        .map(|(_, l)| l.to_string())
        .unwrap_or_default();
    let mut sub = vec![format!("{:.0} m", st.distance), difficulty];
    if st.gun.barrel < 1.0 {
        sub.push(format!("barrel {:.0}%", st.gun.barrel * 100.0));
    }
    if st.gun.silencer.is_some() {
        sub.push("silenced".into());
    }
    view! {
        <div class="head">
            <h2>{title}</h2>
            <div class="sub">{sub.join(" · ")}</div>
        </div>
    }
}

fn shots_big(t: &Ttk) -> String {
    match (t.min(), t.max()) {
        (Some(a), Some(b)) if a == b => a.to_string(),
        (Some(a), Some(b)) => format!("{a}–{b}"),
        (Some(a), None) => format!("{a}+"),
        (None, _) => "—".into(),
    }
}

fn hero_zones(zs: &[ZoneResult]) -> Vec<(usize, &'static str)> {
    let stalker = zs
        .iter()
        .all(|z| matches!(z.detail, ZoneDetail::Stalker(_)));
    if stalker {
        let picks = [
            ("Head", "Head"),
            ("Chest", "Chest"),
            ("Upper arm", "Arm"),
            ("Thigh", "Leg"),
        ];
        let found: Vec<(usize, &'static str)> = picks
            .iter()
            .filter_map(|(l, short)| zs.iter().position(|z| z.label == *l).map(|i| (i, *short)))
            .collect();
        if found.len() == picks.len() {
            return found;
        }
    }
    (0..zs.len().min(4))
        .map(|i| {
            let z = &zs[i];
            let short = if z.label.contains("(crit)") || z.bones.len() <= 1 && z.label.len() <= 16 {
                ""
            } else if z.bones.len() > 1 {
                "Body"
            } else {
                "Anywhere else"
            };
            (i, short)
        })
        .collect()
}

fn hero(zs: &[ZoneResult], zone: RwSignal<usize>, more: RwSignal<bool>) -> impl IntoView {
    let sel = zone.get_untracked();
    hero_zones(zs)
        .into_iter()
        .map(|(i, short)| {
            let z = &zs[i];
            let label = if short.is_empty() { z.label.clone() } else { short.to_string() };
            let unit = match z.ttk.min() {
                Some(1) if z.ttk.max() == Some(1) => "shot",
                _ => "shots",
            };
            view! {
                <button
                    class="hero-tile"
                    class:sel=i == sel
                    on:click=move |_| {
                        zone.set(i);
                        more.set(true);
                    }
                >
                    <span class="hero-k">{label}</span>
                    <span class=format!("hero-v {}", ttk_class(&z.ttk))>{shots_big(&z.ttk)}</span>
                    <span class="hero-u">{unit} " to kill" {(!z.ttk.exact).then_some(" (estimate)")}</span>
                    <span class="hero-c">{pct(z.per_hit)} " of health per hit"</span>
                </button>
            }
        })
        .collect_view()
}

fn notes(n: &[String]) -> impl IntoView {
    n.iter()
        .map(|t| view! { <div class="note warn">{t.clone()}</div> })
        .collect_view()
}

fn kind_label(k: HitKind) -> (&'static str, &'static str) {
    match k {
        HitKind::Penetrated => ("pierce", "k1"),
        HitKind::BrokeThrough => ("break", "k3"),
        HitKind::Concussion => ("blocked", "k5"),
    }
}

fn factors(
    title: &'static str,
    list: &[Factor],
    result: String,
    verdict: Option<String>,
) -> impl IntoView {
    let rows = list
        .iter()
        .map(|f| {
            let (op, dim) = match f.op {
                Op::Base => ("", false),
                Op::Add => ("+", false),
                Op::Mul => ("×", (f.value - 1.0).abs() < 1e-9),
            };
            view! {
                <tr class:dim=dim>
                    <td class="op">{op}</td>
                    <td class="num">{format!("{:.4}", f.value)}</td>
                    <td>{f.label}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <div class="factors">
            <h3>{title}</h3>
            <table>
                <tbody>
                    {rows}
                    <tr class="result">
                        <td class="op">"="</td>
                        <td class="num">{result}</td>
                        <td>{verdict}</td>
                    </tr>
                </tbody>
            </table>
        </div>
    }
}

fn explain(z: &ZoneResult) -> AnyView {
    match &z.detail {
        ZoneDetail::Stalker(e) => {
            let h = &e.first_hit;
            let (kind, after) = h.resolve(h.bone_armor);
            let verdict = if h.out_of_range {
                "beyond max range: the bullet is gone before it arrives".to_string()
            } else {
                match kind {
                    HitKind::Penetrated => {
                        format!("≥ armor {:.3}: pierces, armor is unchanged", h.bone_armor)
                    }
                    HitKind::BrokeThrough => format!(
                        "< armor {:.3}, armor drops to {after:.3}: breaks through for ×{} damage",
                        h.bone_armor, h.hit_fraction
                    ),
                    HitKind::Concussion => format!(
                        "< armor {:.3}, armor drops to {after:.3}: blocked, concussion {}–{}",
                        h.bone_armor,
                        pct(h.concussion_per_roll() * 25.0),
                        pct(h.concussion_per_roll() * 100.0)
                    ),
                }
            };
            view! {
                <div class="explain">
                    {factors("Armor penetration", &h.ap_factors, format!("{:.4}", h.ap), Some(verdict))}
                    {factors(
                        "Damage when it pierces",
                        &h.damage_factors,
                        format!("{:.4}", h.damage),
                        Some(format!("{} of health", pct(h.damage))),
                    )}
                </div>
            }
            .into_any()
        }
        ZoneDetail::Mutant(h) => {
            let verdict = if h.out_of_range {
                "beyond max range: the bullet is gone".to_string()
            } else {
                format!(
                    "{} of health{}",
                    pct(h.damage),
                    if h.critical { ", critical bone" } else { "" }
                )
            };
            view! {
                <div class="explain one">
                    {factors("Damage", &h.factors, format!("{:.4}", h.damage), Some(verdict))}
                </div>
            }
            .into_any()
        }
    }
}

fn engagement(z: &ZoneResult, pellets: u32) -> impl IntoView {
    let shot = move |n: u32, p: u32| {
        if pellets > 1 {
            format!("{n}.{p}")
        } else {
            n.to_string()
        }
    };
    let mut rows = Vec::new();
    let mut health = 1.0f64;
    match &z.detail {
        ZoneDetail::Stalker(e) => {
            for h in &e.hits {
                if health <= 0.0 || rows.len() >= 200 {
                    break;
                }
                health -= h.damage_avg;
                let dmg = if (h.damage_max - h.damage_min).abs() < 1e-12 {
                    pct(h.damage_avg)
                } else {
                    format!("{}–{}", pct(h.damage_min), pct(h.damage_max))
                };
                let (k, c) = kind_label(h.kind);
                rows.push(
                    view! {
                    <tr>
                        <td>{shot(h.shot, h.pellet)}</td>
                        <td class=c>{k}</td>
                        <td class="num">{format!("{:.3} → {:.3}", h.armor_before, h.armor_after)}</td>
                        <td class="num">{dmg}</td>
                        <td class="num">{pct(health.max(0.0))}</td>
                    </tr>
                    }
                    .into_any(),
                );
            }
        }
        ZoneDetail::Mutant(h) => {
            let mut n = 0u32;
            while health > 0.0 && h.damage > 0.0 && rows.len() < 200 && n < MAX_SHOTS * pellets {
                health -= h.damage;
                n += 1;
                rows.push(
                    view! {
                    <tr>
                        <td>{shot((n - 1) / pellets + 1, (n - 1) % pellets + 1)}</td>
                        <td class="k1">"hit"</td>
                        <td class="num dim">"–"</td>
                        <td class="num">{pct(h.damage)}</td>
                        <td class="num">{pct(health.max(0.0))}</td>
                    </tr>
                    }
                    .into_any(),
                );
            }
        }
    }
    let peak = z
        .ttk
        .distribution
        .iter()
        .map(|(_, p)| *p)
        .fold(0.0, f64::max)
        .max(1e-9);
    let dist = z
        .ttk
        .distribution
        .iter()
        .map(|(n, p)| {
            let w = format!("width: {:.1}%", p / peak * 100.0);
            view! {
                <div class="bar">
                    <span class="n">{*n}</span>
                    <span class="track">
                        <span class="fill" style=w></span>
                    </span>
                    <span class="p">{format!("{:.1}%", p * 100.0)}</span>
                </div>
            }
        })
        .collect_view();
    let survive = (z.ttk.kill_probability < 1.0 - 1e-9).then(|| {
        view! {
            <div class="dim small">
                {format!("Still alive after {MAX_SHOTS} shots: {:.1}%", (1.0 - z.ttk.kill_probability) * 100.0)}
            </div>
        }
    });
    let note = if matches!(z.detail, ZoneDetail::Mutant(_)) {
        "Mutant damage has no random part."
    } else if z.ttk.exact {
        "Exact odds. The only random part is the concussion roll (25–100) on blocked hits."
    } else {
        "Estimated from 20,000 simulated fights: GBO moves hits on this bone to a random arm bone."
    };
    view! {
        <div class="engagement">
            <div>
                <h3>"Shot by shot"</h3>
                <table class="grid">
                    <thead>
                        <tr>
                            <th>"Hit"</th>
                            <th>"Result"</th>
                            <th class="num">"Armor"</th>
                            <th class="num">"Damage"</th>
                            <th class="num">"Health (avg)"</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
            <div>
                <h3>"Shots to kill: " {ttk_text(&z.ttk)}</h3>
                <div class="dist">{dist}</div>
                {survive}
                <p class="dim small">{note}</p>
            </div>
        </div>
    }
}

fn typical(t: &Ttk) -> (String, String) {
    match (t.quantile(0.5), t.quantile(0.9)) {
        (Some(m), Some(hi)) => {
            let lo = t.quantile(0.1).unwrap_or(m);
            let range = if lo == hi {
                format!("9 in 10 fights: {lo}")
            } else {
                format!("9 in 10 fights: {lo}–{hi}")
            };
            (m.to_string(), range)
        }
        (Some(m), None) => (
            m.to_string(),
            format!("1 in 10 fights still alive after {MAX_SHOTS} shots"),
        ),
        _ => (
            "—".into(),
            format!(
                "Usually alive after {MAX_SHOTS} shots ({:.0}% kill)",
                t.kill_probability * 100.0
            ),
        ),
    }
}

fn typical_class(t: &Ttk) -> &'static str {
    match t.quantile(0.5) {
        Some(1) => "k1",
        Some(n) if n <= 3 => "k2",
        Some(n) if n <= 8 => "k3",
        Some(_) => "k4",
        None => "k5",
    }
}

fn spread_text(rl: &Realistic, distance: f64) -> String {
    let cm = rl.spread * 100.0;
    if distance < 1.0 {
        format!("cone {:.2}°", rl.dispersion.to_degrees())
    } else if cm >= 100.0 {
        format!("spread up to {:.1} m at {distance:.0} m", rl.spread)
    } else {
        format!("spread up to {cm:.0} cm at {distance:.0} m")
    }
}

fn realistic_zones(
    rl: &Realistic,
    zs: &[ZoneResult],
    st: &Setup,
    go_best: Callback<usize>,
) -> AnyView {
    let (big, range) = typical(&rl.ttk);
    let bullets = if rl.pellets > 1 { "pellets" } else { "bullets" };
    let best = rl
        .top_bone
        .as_ref()
        .and_then(|t| realistic::best_zone(zs, t))
        .map(|i| {
            let z = &zs[i];
            view! {
                <button
                    class="hero-tile ghost"
                    title="Switch to best case on this zone"
                    on:click=move |_| go_best.run(i)
                >
                    <span class="hero-k">"Best case · " {z.label.clone()}</span>
                    <span class=format!("hero-v {}", ttk_class(&z.ttk))>{shots_big(&z.ttk)}</span>
                    <span class="hero-u">"if every shot hit it"</span>
                    <span class="hero-c">{pct(z.per_hit)} " of health per hit"</span>
                </button>
            }
        });
    let peak = rl
        .parts
        .iter()
        .map(|p| p.chance)
        .fold(0.0, f64::max)
        .max(1e-9);
    let rows = rl
        .parts
        .iter()
        .filter(|p| p.chance >= 0.0005)
        .map(|p| {
            view! {
                <tr>
                    <td>{p.label.clone()}</td>
                    <td class="num">
                        <span class="dmg">
                            <span class="mini">
                                <span style=format!("width: {:.1}%", p.chance / peak * 100.0)></span>
                            </span>
                            {format!("{:.1}%", p.chance * 100.0)}
                        </span>
                    </td>
                    <td class="num">{pct(p.damage)}</td>
                </tr>
            }
        })
        .collect_view();
    let miss = 1.0 - rl.hit_chance;
    let mut cum = 0.0;
    let mut bars = Vec::new();
    let dpeak = rl
        .ttk
        .distribution
        .iter()
        .map(|(_, p)| *p)
        .fold(0.0, f64::max)
        .max(1e-9);
    let mut rest = 0.0;
    for (n, p) in &rl.ttk.distribution {
        if cum >= 0.995 || bars.len() >= 30 {
            rest += p;
            continue;
        }
        cum += p;
        let w = format!("width: {:.1}%", p / dpeak * 100.0);
        bars.push(view! {
            <div class="bar">
                <span class="n">{*n}</span>
                <span class="track">
                    <span class="fill" style=w></span>
                </span>
                <span class="p">{format!("{:.1}%", p * 100.0)}</span>
                <span class="p faint">{format!("{:.0}%", (cum * 100.0).floor().min(100.0))}</span>
            </div>
        });
    }
    let rest = (rest > 0.0).then(|| {
        view! { <div class="dim small">{format!("Later: {:.1}%", rest * 100.0)}</div> }
    });
    let alive = (rl.ttk.kill_probability < 1.0 - 1e-9).then(|| {
        view! {
            <div class="dim small">
                {format!("Still alive after {MAX_SHOTS} shots: {:.1}%", (1.0 - rl.ttk.kill_probability) * 100.0)}
            </div>
        }
    });
    view! {
        <div class="hero">
            <div class="hero-tile">
                <span class="hero-k">"Aiming at " {rl.aim.to_lowercase()}</span>
                <span class=format!("hero-v {}", typical_class(&rl.ttk))>{big}</span>
                <span class="hero-u">"shots to kill, typically"</span>
                <span class="hero-c">{range}</span>
            </div>
            <div class="hero-tile">
                <span class="hero-k">"Hit chance"</span>
                <span class="hero-v">{format!("{:.0}%", rl.hit_chance * 100.0)}</span>
                <span class="hero-u">"of " {bullets} " hit the body"</span>
                <span class="hero-c">{spread_text(rl, st.distance)}</span>
            </div>
            {best}
        </div>
        <div class="split">
            <section class="card">
                <table class="grid zones">
                    <thead>
                        <tr>
                            <th>"Where " {bullets} " land"</th>
                            <th class="num">"Chance"</th>
                            <th class="num">"Damage per hit"</th>
                        </tr>
                    </thead>
                    <tbody>
                        {rows}
                        <tr class="dim">
                            <td>"Miss"</td>
                            <td class="num">{format!("{:.1}%", miss * 100.0)}</td>
                            <td class="num">"–"</td>
                        </tr>
                    </tbody>
                </table>
                <p class="foot-note">
                    {format!("{} · {:.2}° cone. ", rl.stance.label(), rl.dispersion.to_degrees())}
                    "Damage per hit is before armor wear. The shots-to-kill simulation wears armor down hit by hit."
                </p>
            </section>
            <section class="card">
                <h3>"Shots to kill"</h3>
                <div class="dist">{bars}</div>
                {rest}
                {alive}
                <p class="foot-note">
                    "Chance to need exactly this many shots, then the running total. From 10,000 simulated fights."
                </p>
            </section>
        </div>
    }
    .into_any()
}

#[component]
pub fn Zones() -> impl IntoView {
    let Ctx {
        setup,
        zone,
        current,
        real,
        ..
    } = expect_context::<Ctx>();
    let more = RwSignal::new(false);
    let go_best = Callback::new(move |i: usize| {
        zone.set(i);
        more.set(true);
        setup.update(|st| st.realistic = false);
    });
    move || {
        let ev = current.get();
        let target = setup.with(|s| s.target_label());
        let head = view! {
            {setup.with(|st| {
                head(view! { {ev.title.clone()} <span class="vs">" vs "</span> {target} }.into_any(), st)
            })}
            {notes(&ev.notes)}
        };
        let zs = match &ev.zones {
            Ok(z) => z.clone(),
            Err(e) => return view! { {head} <div class="note err">{e.clone()}</div> }.into_any(),
        };
        if let Some(rl) = real.get() {
            return match rl {
                Ok(rl) => {
                    let st = setup.get();
                    view! { {head} {realistic_zones(&rl, &zs, &st, go_best)} }.into_any()
                }
                Err(e) => view! { {head} <div class="note err">{e}</div> }.into_any(),
            };
        }
        let sel = zone.get().min(zs.len().saturating_sub(1));
        let rows = zs
            .iter()
            .enumerate()
            .map(|(i, z)| {
                view! {
                    <tr
                        class="click"
                        class:sel=i == sel
                        on:click=move |_| {
                            zone.set(i);
                            more.set(true);
                        }
                    >
                        <td>{z.label.clone()}</td>
                        {ttk_cell(&z.ttk)}
                        <td class="num">
                            <span class="dmg">
                                <span class="mini">
                                    <span style=format!("width: {:.1}%", z.per_hit.min(1.0) * 100.0)></span>
                                </span>
                                {pct(z.per_hit)}
                            </span>
                        </td>
                    </tr>
                }
            })
            .collect_view();
        let detail = zs.get(sel).map(|z| {
            view! {
                <details
                    class="card more"
                    prop:open=move || more.get()
                    on:toggle=move |ev| {
                        let open = ev
                            .target()
                            .and_then(|t| t.dyn_into::<web_sys::HtmlDetailsElement>().ok())
                            .map(|d| d.open())
                            .unwrap_or(false);
                        if open != more.get_untracked() {
                            more.set(open);
                        }
                    }
                >
                    <summary>
                        "How " <b>{z.label.clone()}</b> " is calculated"
                        <span class="mono faint">" " {z.bone.clone()}</span>
                    </summary>
                    {explain(z)}
                    {engagement(z, ev.pellets)}
                </details>
            }
        });
        view! {
            {head}
            <div class="hero">{hero(&zs, zone, more)}</div>
            <section class="card">
                <table class="grid zones">
                    <thead>
                        <tr>
                            <th>"Zone"</th>
                            <th class="num">"Shots to kill"</th>
                            <th class="num">"Damage per hit"</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
                <p class="foot-note">
                    "Damage is the share of full health one hit takes. 3–4 (3.4) means 3 to 4 shots, 3.4 on average. ~ marks an estimate."
                </p>
            </section>
            {detail}
        }
        .into_any()
    }
}

#[component]
pub fn Compare() -> impl IntoView {
    let s = snap();
    let Ctx {
        setup,
        pins,
        current,
        real,
        view: v,
        ..
    } = expect_context::<Ctx>();
    move || {
        let p = pins.get();
        if p.is_empty() {
            return view! {
                <div class="empty-state">
                    <h2>"Nothing pinned yet"</h2>
                    <p>
                        "Set up a weapon and press " <b>"Pin for compare"</b>
                        ". Pin up to " {MAX_PINS}
                        " loadouts, then change the setup: every pinned loadout is compared with the current one against the same target, distance and difficulty."
                    </p>
                </div>
            }
            .into_any();
        }
        let st = setup.get();
        let ev = current.get();
        let Ok(zs) = ev.zones.clone() else {
            return view! { <div class="note err">"The current setup has no result."</div> }
                .into_any();
        };
        let mut guns: Vec<(Gun, bool)> = vec![(st.gun.clone(), true)];
        guns.extend(
            p.iter()
                .filter(|g| **g != st.gun)
                .cloned()
                .map(|g| (g, false)),
        );
        let heads = guns
            .iter()
            .enumerate()
            .map(|(i, (g, cur))| {
                let title = g.title(s);
                let g2 = g.clone();
                let g3 = g.clone();
                let tag = if *cur { "current" } else { "pinned" };
                let actions = (!*cur).then(|| {
                    view! {
                        <span class="acts">
                            <button class="link" on:click=move |_| {
                                let g = g2.clone();
                                setup.update(|st| {
                                    st.gun = g;
                                    st.fix(s);
                                });
                                v.set(View::Zones);
                            }>"use"</button>
                            <button class="link" on:click=move |_| {
                                let g = g3.clone();
                                pins.update(|p| p.retain(|x| *x != g))
                            }>"remove"</button>
                        </span>
                    }
                });
                view! {
                    <th class=format!("c{i}")>
                        <div class="gun">{title}</div>
                        <div class="dim small">
                            {tag} {format!(" · barrel {:.0}%", g.barrel * 100.0)}
                            {g.silencer.as_ref().map(|_| " · silenced")}
                        </div>
                        {actions}
                    </th>
                }
            })
            .collect_view();
        if st.realistic {
            let results: Vec<Option<Realistic>> = guns
                .iter()
                .map(|(g, cur)| {
                    if *cur {
                        real.get().and_then(Result::ok)
                    } else {
                        calc::realistic_for(s, &st, g).ok()
                    }
                })
                .collect();
            let row = |label: &'static str, f: &dyn Fn(&Realistic) -> (String, &'static str)| {
                let cells = results
                    .iter()
                    .map(|r| match r {
                        Some(r) => {
                            let (t, c) = f(r);
                            view! { <td class=c>{t}</td> }.into_any()
                        }
                        None => view! { <td class="dim">"–"</td> }.into_any(),
                    })
                    .collect_view();
                view! {
                    <tr>
                        <td>{label}</td>
                        {cells}
                    </tr>
                }
            };
            let d = st.distance;
            let rows = view! {
                {row("Shots to kill, typically", &|r| {
                    let (big, _) = typical(&r.ttk);
                    (big, typical_class(&r.ttk))
                })}
                {row("9 in 10 fights", &|r| (typical(&r.ttk).1.replace("9 in 10 fights: ", ""), ""))}
                {row("Hit chance", &|r| (format!("{:.0}%", r.hit_chance * 100.0), ""))}
                {row("Spread", &|r| {
                    let m = r.spread;
                    let t = if d < 1.0 {
                        format!("{:.2}°", r.dispersion.to_degrees())
                    } else if m >= 1.0 {
                        format!("{m:.1} m")
                    } else {
                        format!("{:.0} cm", m * 100.0)
                    };
                    (t, "dim")
                })}
            };
            return view! {
                {head(view! { "Compare" <span class="vs">" vs "</span> {st.target_label()} }.into_any(),
                    &st,
                )}
                <div class="scroll-x">
                    <table class="grid compare">
                        <thead>
                            <tr>
                                <th>{format!("Aiming at {}", st.aim.to_lowercase())}</th>
                                {heads}
                            </tr>
                        </thead>
                        <tbody>{rows}</tbody>
                    </table>
                </div>
                <p class="dim small">{format!("Realistic: {}, misses count.", st.stance.label().to_lowercase())}</p>
            }
            .into_any();
        }
        let rows = zs
            .iter()
            .map(|z| {
                let key = match &z.key {
                    ZoneKey::Mutant(_) => ZoneKey::Mutant(z.bone.clone()),
                    k => k.clone(),
                };
                let cells = guns
                    .iter()
                    .map(|(g, cur)| {
                        let r = if *cur {
                            Some((z.per_hit, z.ttk.clone()))
                        } else {
                            calc::zone_for(s, &st, g, &key)
                        };
                        match r {
                            Some((d, t)) => {
                                let class = format!("ttk {}", ttk_class(&t));
                                view! {
                                    <td class=class>
                                        {ttk_text(&t)} <span class="dim small">" · " {pct(d)}</span>
                                    </td>
                                }
                                .into_any()
                            }
                            None => view! { <td class="dim">"–"</td> }.into_any(),
                        }
                    })
                    .collect_view();
                view! {
                    <tr>
                        <td>{z.label.clone()}</td>
                        {cells}
                    </tr>
                }
            })
            .collect_view();
        view! {
            {head(view! { "Compare" <span class="vs">" vs "</span> {st.target_label()} }.into_any(),
                &st,
            )}
            <div class="scroll-x">
                <table class="grid compare">
                    <thead>
                        <tr>
                            <th>"Zone"</th>
                            {heads}
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
            <p class="dim small">"Each cell: shots to kill · damage per hit."</p>
        }
        .into_any()
    }
}

#[component]
pub fn Range() -> impl IntoView {
    let s = snap();
    let Ctx {
        setup,
        pins,
        zone,
        current,
        ..
    } = expect_context::<Ctx>();
    let metric = RwSignal::new(Metric::Shots);
    let hover = RwSignal::new(None::<usize>);
    let zone_key = Memo::new(move |_| {
        current.with(|ev| {
            ev.zones.as_ref().ok().and_then(|z| {
                let sel = zone.get().min(z.len().saturating_sub(1));
                z.get(sel).map(|z| match &z.key {
                    ZoneKey::Mutant(_) => (ZoneKey::Mutant(z.bone.clone()), z.label.clone()),
                    k => (k.clone(), z.label.clone()),
                })
            })
        })
    });
    let data = Memo::new(move |_| {
        let st = setup.get();
        let mut guns = vec![st.gun.clone()];
        guns.extend(pins.get().into_iter().filter(|g| *g != st.gun));
        zone_key.get().map(|(k, _)| calc::sweep(s, &st, &guns, &k))
    });
    let zone_opts = move || {
        let sel = zone.get();
        current.with(|ev| {
            ev.zones
                .as_ref()
                .map(|z| {
                    z.iter()
                        .enumerate()
                        .map(|(i, z)| view! { <option value=i.to_string() prop:selected=i == sel>{z.label.clone()}</option> })
                        .collect_view()
                })
                .ok()
        })
    };
    let on_move = move |ev: leptos::ev::MouseEvent| {
        let Some(el) = ev
            .current_target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let rect = el.get_bounding_client_rect();
        if rect.width() <= 0.0 {
            return;
        }
        let x = (ev.client_x() as f64 - rect.left()) / rect.width() * chart::W;
        let f = ((x - chart::LEFT) / (chart::W - chart::LEFT - chart::RIGHT)).clamp(0.0, 1.0);
        hover.set(Some((f * SWEEP_STEPS as f64).round() as usize));
    };
    let svg = move || {
        data.with(|d| match d {
            Some((top, series)) => chart::render(
                *top,
                series,
                metric.get(),
                setup.with(|s| s.distance),
                hover.get(),
            ),
            None => String::new(),
        })
    };
    let legend = move || {
        let h = hover.get();
        data.with(|d| {
            d.as_ref().map(|(_, series)| {
                series
                    .iter()
                    .enumerate()
                    .map(|(i, sr)| {
                        let color =
                            format!("background: {}", chart::COLORS[i % chart::COLORS.len()]);
                        let at = h.and_then(|h| sr.points.get(h)).map(|p| {
                            let v = match metric.get() {
                                Metric::Shots => ttk_text(&p.ttk),
                                Metric::Damage => pct(p.per_hit),
                            };
                            format!("{v} at {:.0} m", p.distance)
                        });
                        view! {
                            <div class="leg">
                                <span class="sw" style=color></span>
                                <span>{sr.name.clone()}</span>
                                <span class="dim">{at.map(|a| format!(" · {a}"))}</span>
                            </div>
                        }
                    })
                    .collect_view()
            })
        })
    };
    view! {
        {move || {
            setup.with(|st| {
                head(
                    view! { "Over distance" <span class="vs">" vs "</span> {st.target_label()} }.into_any(),
                    st,
                )
            })
        }}
        <div class="controls">
            <label>
                "Zone "
                <select on:change=move |ev| zone.set(event_target_value(&ev).parse().unwrap_or(0))>{zone_opts}</select>
            </label>
            <div class="seg">
                <button class:active=move || metric.get() == Metric::Shots on:click=move |_| metric.set(Metric::Shots)>
                    "Shots to kill"
                </button>
                <button class:active=move || metric.get() == Metric::Damage on:click=move |_| metric.set(Metric::Damage)>
                    "Damage per hit"
                </button>
            </div>
        </div>
        <div class="chart" inner_html=svg on:mousemove=on_move on:mouseleave=move |_| hover.set(None)></div>
        <div class="legend">{legend}</div>
        <p class="dim small">
            {move || match metric.get() {
                Metric::Shots => format!("Average shots to kill, capped at {:.0}. Gaps mean the target may survive {MAX_SHOTS} shots. The dashed line is your distance. Pinned loadouts are drawn too.", chart::SHOT_CAP),
                Metric::Damage => "Damage of the first hit, as a share of full health. The dashed line is your distance. Pinned loadouts are drawn too.".to_string(),
            }}
        </p>
    }
}

#[component]
pub fn Matrix() -> impl IntoView {
    let s = snap();
    let Ctx {
        setup,
        view: v,
        zone,
        ..
    } = expect_context::<Ctx>();
    let sort = RwSignal::new(None::<usize>);
    let rows = Memo::new(move |_| setup.with(|st| calc::matrix(s, st)));
    move || {
        let mutant = setup.with(|st| st.mutant);
        let cols = catalog::matrix_columns(mutant);
        let mut list = match rows.get() {
            Ok(r) => r,
            Err(e) => return view! { <div class="note err">{e}</div> }.into_any(),
        };
        if let Some(c) = sort.get() {
            list.sort_by(|a, b| {
                let k = |r: &catalog::MatrixRow| {
                    r.cells
                        .get(c)
                        .map(|x| ttk_sort_key(&x.ttk))
                        .unwrap_or(f64::MAX)
                };
                k(a).total_cmp(&k(b))
            });
        }
        let heads = cols
            .iter()
            .enumerate()
            .map(|(i, c)| {
                view! {
                    <th class="num click" class:sorted=move || sort.get() == Some(i) on:click=move |_| {
                        sort.update(|x| *x = if *x == Some(i) { None } else { Some(i) })
                    }>{*c}</th>
                }
            })
            .collect_view();
        let body = list
            .into_iter()
            .map(|r| {
                let t = r.target.clone();
                let cells = r
                    .cells
                    .iter()
                    .map(|c| {
                        let class = format!("ttk {}", ttk_class(&c.ttk));
                        let tip = format!("{} · {} per hit", c.zone, pct(c.per_hit));
                        view! { <td class=class title=tip>{ttk_text(&c.ttk)}</td> }
                    })
                    .collect_view();
                view! {
                    <tr
                        class="click"
                        title="Open this target"
                        on:click=move |_| {
                            let t = t.clone();
                            setup.update(|st| {
                                st.set_target(&t);
                                st.fix(s);
                            });
                            zone.set(0);
                            v.set(View::Zones);
                        }
                    >
                        <td>{r.label.clone()}</td>
                        {cells}
                    </tr>
                }
            })
            .collect_view();
        let ev_title = setup.with(|st| st.gun.title(s));
        view! {
            {setup.with(|st| {
                head(
                    view! { {ev_title} <span class="vs">" vs every "</span> {if mutant { "mutant" } else { "armor" }} }
                        .into_any(),
                    st,
                )
            })}
            <div class="scroll-x">
                <table class="grid matrix">
                    <thead>
                        <tr>
                            <th class="click" on:click=move |_| sort.set(None)>{if mutant { "Mutant" } else { "Armor" }}</th>
                            {heads}
                        </tr>
                    </thead>
                    <tbody>{body}</tbody>
                </table>
            </div>
            <p class="dim small">
                "Shots to kill. Click a column to sort by it, click a row to open that target. Advanced lists every armor profile or mutant section."
            </p>
        }
        .into_any()
    }
}

#[component]
pub fn Data() -> impl IntoView {
    let s = snap();
    let Ctx {
        setup,
        view: v,
        zone,
        ..
    } = expect_context::<Ctx>();
    let tab = RwSignal::new(Tab::Weapons);
    let query = RwSignal::new(String::new());
    let sel = RwSignal::new(None::<String>);
    let items = Memo::new(move |_| browse::filter(browse::items(s, tab.get()), &query.get()));
    let key = move || {
        sel.get()
            .or_else(|| items.with(|i| i.first().map(|x| x.key.clone())))
    };
    let use_it = move |_| {
        let Some(k) = key() else { return };
        setup.update(|st| {
            match tab.get_untracked() {
                Tab::Weapons => st.gun.weapon = k.clone(),
                Tab::Ammo => {
                    if !browse::usable_ammo(s, &st.gun.weapon).contains(&k) {
                        if let Some((w, _)) = browse::weapon_list(s)
                            .into_iter()
                            .find(|(w, _)| browse::usable_ammo(s, w).contains(&k))
                        {
                            st.gun.weapon = w;
                        }
                    }
                    st.gun.ammo = k.clone();
                }
                Tab::Armor => {
                    st.mutant = false;
                    st.profile = k.clone();
                    match gamma_ballistics::catalog::CURATED_ARMOR
                        .iter()
                        .find(|a| a.profile == k)
                    {
                        Some(a) => st.faction = a.faction,
                        None => st.advanced = true,
                    }
                }
                Tab::Monsters => {
                    st.mutant = true;
                    st.monster = k.clone();
                    if browse::curated_mutant(&k)
                        .is_none_or(|(_, v)| v != gamma_ballistics::catalog::Variant::Normal)
                    {
                        st.advanced = true;
                    }
                }
            }
            st.fix(s);
        });
        zone.set(0);
        v.set(View::Zones);
    };
    view! {
        <div class="controls">
            <div class="seg">
                {Tab::ALL
                    .iter()
                    .map(|&t| {
                        view! {
                            <button
                                class:active=move || tab.get() == t
                                on:click=move |_| {
                                    tab.set(t);
                                    sel.set(None);
                                }
                            >
                                {t.label()}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
            <input
                class="search"
                placeholder="Search…"
                prop:value=move || query.get()
                on:input=move |ev| {
                    query.set(event_target_value(&ev));
                    sel.set(None);
                }
            />
        </div>
        <div class="data">
            <div class="list">
                <div class="dim small count-line">{move || format!("{} items", items.with(|i| i.len()))}</div>
                <ul>
                    {move || {
                        let k = key();
                        items
                            .with(|i| {
                                i.iter()
                                    .take(300)
                                    .map(|it| {
                                        let id = it.key.clone();
                                        let is = Some(&it.key) == k.as_ref();
                                        let detail = if it.detail == it.label { String::new() } else { it.detail.clone() };
                                        view! {
                                            <li class:sel=is on:click=move |_| sel.set(Some(id.clone()))>
                                                <span>{it.label.clone()}</span>
                                                <small>{detail}</small>
                                            </li>
                                        }
                                    })
                                    .collect_view()
                            })
                    }}
                </ul>
            </div>
            <div class="card detail">
                {move || {
                    key()
                        .map(|k| {
                            let secs = browse::details(s, tab.get(), &k);
                            view! {
                                <button class="btn small right" on:click=use_it>"Use in calculator"</button>
                                {secs
                                    .into_iter()
                                    .map(|sec| {
                                        view! {
                                            <h3>{sec.title}</h3>
                                            <table class="kv">
                                                <tbody>
                                                    {sec
                                                        .rows
                                                        .into_iter()
                                                        .map(|(a, b)| view! { <tr><td class="dim">{a}</td><td class="mono">{b}</td></tr> })
                                                        .collect_view()}
                                                </tbody>
                                            </table>
                                        }
                                    })
                                    .collect_view()}
                            }
                        })
                }}
            </div>
        </div>
    }
}

#[component]
pub fn About() -> impl IntoView {
    let m = &snap().meta;
    view! {
        <article class="about">
            <h2>"What this calculates"</h2>
            <p>
                "For a weapon, its ammo and a target, the calculator works out how much health each hit takes and how many hits it takes to kill. Each body zone gets a row. The formulas mirror GAMMA's ballistics script (GBO) and the engine's own hit code. The numbers come straight from the game's configs."
            </p>
            <h3>"Checked against the game"</h3>
            <p>
                "The model was checked against GBO's own hit log from a real play session on GAMMA 0.9.5.1. That covered 115 stalker hits and 22 mutant hits, every number compared, with no mismatches."
            </p>
            <h3>"What's modelled"</h3>
            <ul>
                <li>"Single aimed shots. The target stands and faces you. In best case every shot lands on the chosen zone; realistic mode adds spread and misses (see below)."</li>
                <li>"Distance: GBO's damage falloff and the bullet's maximum range."</li>
                <li>"Armor wear from hit to hit, and all three outcomes: pierce, break through, and blocked (concussion damage)."</li>
                <li>"Buckshot pellets, silencers and their condition, barrel condition (below 75% GBO lowers AP and damage), faction bonuses, gameplay difficulty."</li>
                <li>"GBO's leg AP bonus, which switches off after any sniper hit until you load a save."</li>
            </ul>
            <h3>"Realistic mode"</h3>
            <p>
                "Best case assumes every shot lands where you want. Realistic mode asks where it actually lands. You pick an aim point and a stance, and the calculator fires 30,000 rays the way the engine spreads bullets, at the target's real hitboxes, then plays out 10,000 fights."
            </p>
            <ul>
                <li>"Spread: the weapon's base dispersion, times the ammo's and the silencer's dispersion factors, plus your own accuracy. Aiming down sights adds a flat 0.05°, because GAMMA keeps the engine's PDM factors off while you aim. Hip fire uses the weapon's PDM factors, crouched or standing still."</li>
                <li>"Each bullet or pellet leaves at a random angle inside that cone, picked the same way the engine does."</li>
                <li>"Targets are the game's own collision shapes (spheres, boxes and capsules) for that model, posed as they stand in a fight: stalkers aiming a rifle at you, mutants in their standing idle."</li>
                <li>"Every hit is resolved like in best case, with armor shared by the head, upper body and lower body groups, worn down hit by hit."</li>
                <li>"Shots are re-aimed every time: no recoil, no moving target, no bullet drop (you are assumed to hold over correctly)."</li>
            </ul>
            <h3>"Not modelled"</h3>
            <ul>
                <li>"Weapon upgrades, artefacts, jamming and full-auto fire."</li>
                <li>"Wounded or surrendering NPCs, which GBO kills on the next hit."</li>
                <li>"Recoil between shots, moving or crouching targets, and barrel wear's effect on spread (0.1% at worst in GAMMA)."</li>
            </ul>
            <h3>"Data"</h3>
            <p>
                "Base GAMMA only. The bundled snapshot was extracted from GAMMA " {m.gamma_version.clone()} " on "
                {m.extracted_at.clone()} ". It holds stat values only, no game files. The page never reads anything from your computer."
            </p>
            <h3>"Sharing"</h3>
            <p>"The address bar always holds your current setup, pinned loadouts included. Copy it to share."</p>
        </article>
    }
}
