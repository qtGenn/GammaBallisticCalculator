mod calc;
mod chart;
mod state;
mod views;

use gamma_ballistics::browse::{self, Item, Tab};
use gamma_ballistics::catalog::{TargetSpec, Variant, CURATED_MUTANTS, DIFFICULTIES, MAX_DISTANCE};
use gamma_ballistics::realistic::{aim_labels, Realistic, Stance};
use gamma_ballistics::Faction;
use gamma_data::Snapshot;
use leptos::prelude::*;
use state::{Setup, View, MAX_PINS};
use std::sync::LazyLock;
use wasm_bindgen::JsValue;

static SNAPSHOT: LazyLock<Snapshot> = LazyLock::new(|| {
    serde_json::from_str(include_str!(env!("GBC_SNAPSHOT"))).expect("bundled snapshot")
});

pub fn snap() -> &'static Snapshot {
    &SNAPSHOT
}

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}

#[derive(Clone, Copy)]
pub struct Ctx {
    pub setup: RwSignal<Setup>,
    pub view: RwSignal<View>,
    pub pins: RwSignal<Vec<state::Gun>>,
    pub zone: RwSignal<usize>,
    pub current: Memo<calc::Evaluated>,
    pub real: Memo<Option<Result<Realistic, String>>>,
}

#[component]
fn ModeBox() -> impl IntoView {
    let s = snap();
    let Ctx { setup, view, .. } = expect_context::<Ctx>();
    let upd = move |f: &dyn Fn(&mut Setup)| {
        setup.update(|st| {
            f(st);
            st.fix(s);
        })
    };
    let toggle = move |rl: bool| {
        view! {
            <button
                class:active=move || setup.with(|st| st.realistic == rl)
                on:click=move |_| upd(&|st| st.realistic = rl)
            >
                {if rl { "Realistic" } else { "Best case" }}
            </button>
        }
    };
    let about = move |ev: leptos::ev::MouseEvent| {
        ev.prevent_default();
        view.set(View::About);
    };
    let text = move || {
        let (rl, v) = (setup.with(|st| st.realistic), view.get());
        if !rl {
            "Single aimed shots at a standing target facing you. Every shot lands on the zone you pick. "
        } else if matches!(v, View::Range | View::Matrix) {
            "Range and Matrix always show best case: every shot lands on the zone. "
        } else {
            "Single aimed shots, re-aimed every time, at a standing target facing you. Bullets spread like in the game for this gun, ammo and stance, and misses count. "
        }
    };
    let controls = move || {
        let st = setup.get();
        st.realistic.then(|| {
            let aims = aim_labels(st.mutant)
                .into_iter()
                .map(|a| {
                    let sel = a == st.aim;
                    view! { <option value=a prop:selected=sel>{a}</option> }
                })
                .collect_view();
            let stances = Stance::ALL
                .iter()
                .map(|&x| {
                    view! {
                        <button
                            class:active=move || setup.with(|st| st.stance == x)
                            on:click=move |_| upd(&|st| st.stance = x)
                        >
                            {x.label()}
                        </button>
                    }
                })
                .collect_view();
            view! {
                <div class="mode-ctl">
                    <label>
                        "Aim at "
                        <select on:change=move |ev| {
                            let v = event_target_value(&ev);
                            upd(&|st| st.aim = v.clone())
                        }>{aims}</select>
                    </label>
                    <div class="seg">{stances}</div>
                </div>
            }
        })
    };
    view! {
        <div class="mode" class:rl=move || setup.with(|st| st.realistic)>
            <div class="mode-row">
                <div class="seg mode-seg">{toggle(false)} {toggle(true)}</div>
                <span>{text} <a href="#" on:click=about>"What's modelled"</a></span>
            </div>
            {controls}
        </div>
    }
}

#[component]
fn App() -> impl IntoView {
    let s = snap();
    let hash = window().location().hash().unwrap_or_default();
    let (setup0, view0, pins0) = state::from_hash(s, &hash);
    let setup = RwSignal::new(setup0);
    let view = RwSignal::new(view0);
    let pins = RwSignal::new(pins0);
    let zone = RwSignal::new(0usize);
    let current = Memo::new(move |_| setup.with(|st| calc::evaluate(s, st, &st.gun)));
    let real = Memo::new(move |_| {
        setup.with(|st| st.realistic.then(|| calc::realistic_for(s, st, &st.gun)))
    });
    let ctx = Ctx {
        setup,
        view,
        pins,
        zone,
        current,
        real,
    };
    provide_context(ctx);

    Effect::new(move |_| {
        let h = state::to_hash(&setup.get(), view.get(), &pins.get());
        if let Ok(hist) = window().history() {
            let _ = hist.replace_state_with_url(&JsValue::NULL, "", Some(&h));
        }
    });

    let m = &s.meta;
    view! {
        <header class="top">
            <div class="brand">
                <img class="mark" src="icon.svg" alt=""/>
                <h1>"GAMMA Ballistic Calculator"</h1>
            </div>
            <div class="badge" title="The data snapshot bundled into this page">
                "GAMMA " {m.gamma_version.clone()} <span class="faint">" · data " {m.extracted_at.clone()}</span>
            </div>
        </header>
        <div class="layout">
            <aside class="panel setup">
                <SetupPanel/>
            </aside>
            <main class="content">
                <nav class="tabs">
                    {View::ALL
                        .iter()
                        .map(|&v| {
                            view! {
                                <button class:active=move || view.get() == v on:click=move |_| view.set(v)>
                                    {v.label()}
                                    {(v == View::Compare)
                                        .then(|| {
                                            view! {
                                                <span class="count" class:hidden=move || pins.with(|p| p.is_empty())>
                                                    {move || pins.with(|p| p.len())}
                                                </span>
                                            }
                                        })}
                                </button>
                            }
                        })
                        .collect_view()}
                </nav>
                <ModeBox/>
                {move || {
                    let v = view.get();
                    let missing = setup.with(|st| pins.with(|p| missing(st, v, p)));
                    if missing.is_empty() {
                        return match v {
                    View::Zones => view! { <views::Zones/> }.into_any(),
                    View::Compare => view! { <views::Compare/> }.into_any(),
                    View::Range => view! { <views::Range/> }.into_any(),
                    View::Matrix => view! { <views::Matrix/> }.into_any(),
                    View::Data => view! { <views::Data/> }.into_any(),
                    View::About => view! { <views::About/> }.into_any(),
                        };
                    }
                    let list = match missing.as_slice() {
                        [a] => a.to_string(),
                        [a, b] => format!("{a} and {b}"),
                        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
                        [] => String::new(),
                    };
                    view! {
                        <div class="empty-state">
                            <h2>"Nothing selected yet"</h2>
                            <p>"Pick " {list} " in the setup panel to see results."</p>
                        </div>
                    }
                    .into_any()
                }}
            </main>
        </div>
    }
}

fn missing(st: &Setup, v: View, pins: &[state::Gun]) -> Vec<&'static str> {
    match v {
        View::Zones | View::Range => st.missing(true),
        View::Compare if !pins.is_empty() => st.missing(true),
        View::Matrix => st.missing(false),
        _ => Vec::new(),
    }
}

#[component]
pub fn Picker(
    #[prop(into)] items: Signal<Vec<Item>>,
    #[prop(into)] current: Signal<String>,
    on_pick: Callback<String>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let query = RwSignal::new(String::new());
    let label = move || {
        let c = current.get();
        items.with(|v| {
            v.iter()
                .find(|i| i.key == c)
                .map(|i| i.label.clone())
                .unwrap_or(c)
        })
    };
    let shown = Memo::new(move |_| {
        let q = query.get();
        browse::filter(items.get(), &q)
            .into_iter()
            .take(120)
            .collect::<Vec<_>>()
    });
    let input = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if open.get() {
            if let Some(i) = input.get() {
                let _ = i.focus();
            }
        }
    });
    let pick = move |k: String| {
        on_pick.run(k);
        open.set(false);
    };
    view! {
        <div class="picker">
            <button
                class="picker-btn"
                on:click=move |_| {
                    query.set(String::new());
                    open.update(|o| *o = !*o);
                }
            >
                <span>{label}</span>
                <span class="caret">"▾"</span>
            </button>
            <Show when=move || open.get()>
                <div class="picker-backdrop" on:click=move |_| open.set(false)></div>
                <div class="picker-pop">
                    <input
                        node_ref=input
                        placeholder="Type to search…"
                        prop:value=move || query.get()
                        on:input=move |ev| query.set(event_target_value(&ev))
                        on:keydown=move |ev: leptos::ev::KeyboardEvent| match ev.key().as_str() {
                            "Escape" => open.set(false),
                            "Enter" => {
                                if let Some(k) = shown.with(|v| v.first().map(|i| i.key.clone())) {
                                    pick(k);
                                }
                            }
                            _ => {}
                        }
                    />
                    <ul>
                        {move || {
                            let c = current.get();
                            let list = shown.get();
                            if list.is_empty() {
                                return view! { <li class="empty">"No matches"</li> }.into_any();
                            }
                            list.into_iter()
                                .map(|it| {
                                    let k = it.key.clone();
                                    let sel = it.key == c;
                                    let detail = if it.detail == it.label { String::new() } else { it.detail };
                                    view! {
                                        <li class:sel=sel on:click=move |_| pick(k.clone())>
                                            <span>{it.label}</span>
                                            <small>{detail}</small>
                                        </li>
                                    }
                                })
                                .collect_view()
                                .into_any()
                        }}
                    </ul>
                </div>
            </Show>
        </div>
    }
}

fn field(label: &'static str, hint: Option<&'static str>, body: impl IntoView) -> impl IntoView {
    view! {
        <div class="field">
            <label title=hint.unwrap_or("")>{label}</label>
            {body}
        </div>
    }
}

#[component]
fn SetupPanel() -> impl IntoView {
    let s = snap();
    let Ctx { setup, pins, .. } = expect_context::<Ctx>();
    let upd = move |f: &dyn Fn(&mut Setup)| {
        setup.update(|st| {
            f(st);
            st.fix(s);
        })
    };

    let none = || Item {
        key: String::new(),
        label: "None".into(),
        detail: String::new(),
    };
    let weapons = Signal::derive(move || {
        let mut v = vec![none()];
        v.extend(browse::items(s, Tab::Weapons));
        v
    });
    let weapon = Signal::derive(move || setup.with(|st| st.gun.weapon.clone()));
    let pick_weapon = Callback::new(move |k: String| upd(&|st| st.gun.weapon = k.clone()));

    let targets = Signal::derive(move || {
        let (mutant, advanced, faction) = setup.with(|st| (st.mutant, st.advanced, st.faction));
        let head = (!mutant).then(none);
        head.into_iter()
            .chain(
                browse::matrix_targets(s, mutant, advanced, faction)
                    .into_iter()
                    .map(|(label, t)| match t {
                        TargetSpec::Stalker(st) => Item {
                            key: if advanced {
                                st.profile.clone()
                            } else {
                                state::curated_armor_key(&st.profile, st.faction)
                            },
                            label: if advanced {
                                browse::armor_label(&st.profile)
                            } else {
                                label
                            },
                            detail: st.profile,
                        },
                        TargetSpec::Mutant(m) => Item {
                            detail: s
                                .monsters
                                .get(&m.section)
                                .map(|x| x.species.clone())
                                .unwrap_or_default(),
                            key: m.section,
                            label,
                        },
                    }),
            )
            .collect::<Vec<_>>()
    });
    let target_key = Signal::derive(move || setup.with(|st| st.target_key()));
    let pick_target = Callback::new(move |k: String| upd(&|st| st.pick_target(&k)));

    let ammo = move || {
        let st = setup.get();
        let opts = browse::usable_ammo(s, &st.gun.weapon)
            .into_iter()
            .map(|a| {
                let sel = a == st.gun.ammo;
                let label = browse::ammo_label(s, &a);
                view! { <option value=a prop:selected=sel>{label}</option> }
            })
            .collect_view();
        view! {
            <option value="" prop:selected=st.gun.ammo.is_empty()>"None"</option>
            {opts}
        }
    };

    let silencer = move || {
        let st = setup.get();
        let opts = browse::silencer_options(s, &st.gun.weapon);
        if opts.is_empty() {
            let text = browse::silencer_label(s, &st.gun.weapon, None);
            return view! { <div class="static">{text}</div> }.into_any();
        }
        let attached = st.gun.silencer.clone();
        let options = opts
            .into_iter()
            .map(|o| {
                let sel = attached.as_deref() == Some(o.as_str());
                let label = s
                    .silencers
                    .get(&o)
                    .and_then(|x| x.name.clone())
                    .unwrap_or(o.clone());
                view! { <option value=o prop:selected=sel>{label}</option> }
            })
            .collect_view();
        let cond = attached.is_some().then(|| {
            view! {
                <div class="slider">
                    <input
                        type="range"
                        min="0"
                        max="100"
                        prop:value=move || (setup.with(|st| st.gun.silencer_condition) * 100.0).round().to_string()
                        on:input=move |ev| {
                            let v: f64 = event_target_value(&ev).parse().unwrap_or(100.0);
                            upd(&|st| st.gun.silencer_condition = v / 100.0)
                        }
                    />
                    <span class="val">{move || format!("{:.0}%", setup.with(|st| st.gun.silencer_condition) * 100.0)}</span>
                </div>
            }
        });
        view! {
            <select on:change=move |ev| {
                let v = event_target_value(&ev);
                upd(&|st| st.gun.silencer = (!v.is_empty()).then(|| v.clone()))
            }>
                <option value="" prop:selected=attached.is_none()>"None"</option>
                {options}
            </select>
            {cond}
        }
        .into_any()
    };

    let variant = move || {
        let st = setup.get();
        if !st.mutant || !st.advanced {
            return None;
        }
        let (i, v) = browse::curated_mutant(&st.monster)?;
        let buttons = Variant::ALL
            .iter()
            .zip(CURATED_MUTANTS[i].sections.iter())
            .filter_map(|(var, sec)| sec.map(|sec| (*var, sec)))
            .map(|(var, sec)| {
                view! {
                    <button class:active=var == v on:click=move |_| upd(&|st| st.monster = sec.to_string())>
                        {var.label()}
                    </button>
                }
            })
            .collect_view();
        Some(field(
            "Variant",
            None,
            view! { <div class="seg">{buttons}</div> },
        ))
    };

    let faction = move || {
        let st = setup.get();
        (!st.mutant && st.advanced).then(|| {
            let opts = Faction::ALL
                .iter()
                .map(|f| {
                    let sel = *f == st.faction;
                    view! { <option value=f.key() prop:selected=sel>{f.label()}</option> }
                })
                .collect_view();
            field(
                "Faction",
                Some("GBO gives some factions extra armor or damage resistance"),
                view! {
                    <select on:change=move |ev| {
                        let v = event_target_value(&ev);
                        if let Some(f) = Faction::ALL.iter().copied().find(|f| f.key() == v) {
                            upd(&|st| st.faction = f)
                        }
                    }>{opts}</select>
                },
            )
        })
    };

    let leg = move || {
        setup.with(|st| st.advanced && !st.mutant).then(|| {
            view! {
                <label class="check" title="GBO turns the leg AP bonus off for the rest of the session after any hit with sniper ammo or a sniper rifle, until a save is loaded.">
                    <input
                        type="checkbox"
                        prop:checked=move || setup.with(|st| st.leg_meta)
                        on:change=move |ev| {
                            let v = event_target_checked(&ev);
                            upd(&|st| st.leg_meta = v)
                        }
                    />
                    "Leg AP bonus active"
                    <span class="dim small">" (off after any sniper hit until you load)"</span>
                </label>
            }
        })
    };

    let pinned = move || setup.with(|st| pins.with(|p| p.contains(&st.gun)));
    let full = move || pins.with(|p| p.len() >= MAX_PINS);

    view! {
        {field(
            "Target",
            None,
            view! {
                <div class="seg wide">
                    <button
                        class:active=move || setup.with(|st| !st.mutant)
                        on:click=move |_| upd(&|st| st.mutant = false)
                    >
                        "Stalker"
                    </button>
                    <button
                        class:active=move || setup.with(|st| st.mutant)
                        on:click=move |_| upd(&|st| st.mutant = true)
                    >
                        "Mutant"
                    </button>
                </div>
            },
        )}
        {field("Weapon", None, view! { <Picker items=weapons current=weapon on_pick=pick_weapon/> })}
        {field(
            "Barrel condition",
            Some("Below 75% condition GBO lowers both AP and damage"),
            view! {
                <div class="slider">
                    <input
                        type="range"
                        min="0"
                        max="100"
                        prop:value=move || (setup.with(|st| st.gun.barrel) * 100.0).round().to_string()
                        on:input=move |ev| {
                            let v: f64 = event_target_value(&ev).parse().unwrap_or(100.0);
                            upd(&|st| st.gun.barrel = v / 100.0)
                        }
                    />
                    <span class="val">{move || format!("{:.0}%", setup.with(|st| st.gun.barrel) * 100.0)}</span>
                </div>
            },
        )}
        {field(
            "Ammo",
            None,
            view! {
                <select on:change=move |ev| {
                    let v = event_target_value(&ev);
                    upd(&|st| st.gun.ammo = v.clone())
                }>{ammo}</select>
            },
        )}
        {field("Silencer", None, silencer)}
        <div class="row-btns">
            <button
                class="btn"
                prop:disabled=move || pinned() || full() || setup.with(|st| !st.gun.complete())
                on:click=move |_| {
                    let g = setup.with(|st| st.gun.clone());
                    pins.update(|p| {
                        if p.len() < MAX_PINS && !p.contains(&g) {
                            p.push(g)
                        }
                    })
                }
            >
                {move || {
                    if pinned() {
                        "Pinned".to_string()
                    } else if full() {
                        format!("Compare is full ({MAX_PINS})")
                    } else {
                        "Pin for compare".to_string()
                    }
                }}
            </button>
        </div>
        <hr class="sep"/>
        <div class="field">
            <label>{move || if setup.with(|st| st.mutant) { "Mutant" } else { "Armor" }}</label>
            <Picker items=targets current=target_key on_pick=pick_target/>
        </div>
        {variant}
        {faction}
        {field(
            "Distance",
            None,
            view! {
                <div class="distance">
                    <input
                        class="num"
                        type="number"
                        inputmode="numeric"
                        min="0"
                        max=MAX_DISTANCE.to_string()
                        step="1"
                        prop:value=move || setup.with(|st| st.distance).to_string()
                        on:input=move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                                upd(&|st| st.distance = v)
                            }
                        }
                        on:change=move |ev| {
                            let el = event_target::<web_sys::HtmlInputElement>(&ev);
                            el.set_value(&setup.with(|st| st.distance).to_string());
                        }
                    />
                    <span class="unit">"m"</span>
                </div>
                <div class="hint">{format!("0–{MAX_DISTANCE:.0} m")}</div>
            },
        )}
        <hr class="sep"/>
        {field(
            "Difficulty",
            Some("Gameplay difficulty: GBO scales AP and damage by it"),
            view! {
                <div class="seg">
                    {DIFFICULTIES
                        .iter()
                        .map(|&(d, label)| {
                            view! {
                                <button
                                    class:active=move || setup.with(|st| st.difficulty == d)
                                    on:click=move |_| upd(&|st| st.difficulty = d)
                                >
                                    {label}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            },
        )}
        <label class="check" title="Every armor profile and mutant section, faction choice, mutant variants and the leg bonus switch">
            <input
                type="checkbox"
                prop:checked=move || setup.with(|st| st.advanced)
                on:change=move |ev| {
                    let v = event_target_checked(&ev);
                    upd(&|st| st.advanced = v)
                }
            />
            "Advanced"
        </label>
        {leg}
    }
}
