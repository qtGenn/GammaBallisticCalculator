use crate::calc::Series;

pub const W: f64 = 800.0;
pub const H: f64 = 340.0;
pub const LEFT: f64 = 56.0;
pub const RIGHT: f64 = 16.0;
const TOP: f64 = 14.0;
const BOTTOM: f64 = 38.0;
pub const SHOT_CAP: f64 = 40.0;
pub const COLORS: [&str; 4] = ["#338ced", "#e76624", "#00a888", "#c565c9"];

#[derive(Clone, Copy, PartialEq)]
pub enum Metric {
    Shots,
    Damage,
}

pub fn value(m: Metric, p: &gamma_ballistics::catalog::SweepPoint) -> Option<f64> {
    match m {
        Metric::Shots => p
            .ttk
            .expected()
            .filter(|_| p.ttk.kill_probability > 0.999)
            .map(|v| v.min(SHOT_CAP)),
        Metric::Damage => Some(p.per_hit * 100.0),
    }
}

fn nice_step(range: f64, ticks: f64) -> f64 {
    let raw = (range / ticks).max(1e-9);
    let mag = 10f64.powf(raw.log10().floor());
    let n = raw / mag;
    let f = if n <= 1.0 {
        1.0
    } else if n <= 2.0 {
        2.0
    } else if n <= 5.0 {
        5.0
    } else {
        10.0
    };
    f * mag
}

fn fmt(v: f64) -> String {
    if v.fract().abs() < 1e-9 {
        format!("{v:.0}")
    } else if v >= 1.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

pub fn render(
    top: f64,
    series: &[Series],
    metric: Metric,
    current: f64,
    hover: Option<usize>,
) -> String {
    let pw = W - LEFT - RIGHT;
    let ph = H - TOP - BOTTOM;
    let vals: Vec<f64> = series
        .iter()
        .flat_map(|s| s.points.iter().filter_map(|p| value(metric, p)))
        .collect();
    let peak = vals.iter().copied().fold(0.0, f64::max);
    let ystep = nice_step(
        peak.max(if metric == Metric::Shots { 2.0 } else { 1.0 }),
        5.0,
    );
    let ystep = if metric == Metric::Shots {
        ystep.max(1.0)
    } else {
        ystep
    };
    let ymax = ((peak * 1.1 / ystep).ceil() * ystep).max(ystep);
    let x = |d: f64| LEFT + d / top * pw;
    let y = |v: f64| TOP + ph - v / ymax * ph;

    let mut o = format!(
        r#"<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="range chart" preserveAspectRatio="none">"#
    );
    let mut v = 0.0;
    while v <= ymax + 1e-9 {
        o += &format!(
            r#"<line class="grid" x1="{LEFT}" x2="{}" y1="{y:.1}" y2="{y:.1}"/><text class="tick" x="{}" y="{:.1}" text-anchor="end">{}</text>"#,
            W - RIGHT,
            LEFT - 8.0,
            y(v) + 4.0,
            fmt(v) + if metric == Metric::Damage { "%" } else { "" },
            y = y(v)
        );
        v += ystep;
    }
    let xstep = nice_step(top, 8.0);
    let mut d = 0.0;
    while d <= top + 1e-9 {
        o += &format!(
            r#"<line class="grid" x1="{x:.1}" x2="{x:.1}" y1="{TOP}" y2="{}"/><text class="tick" x="{x:.1}" y="{}" text-anchor="middle">{}</text>"#,
            TOP + ph,
            H - BOTTOM + 18.0,
            fmt(d),
            x = x(d)
        );
        d += xstep;
    }
    o += &format!(
        r#"<text class="axis" x="{}" y="{}" text-anchor="middle">distance (m)</text>"#,
        LEFT + pw / 2.0,
        H - 4.0
    );
    if current <= top {
        o += &format!(
            r#"<line class="now" x1="{x:.1}" x2="{x:.1}" y1="{TOP}" y2="{}"/>"#,
            TOP + ph,
            x = x(current)
        );
    }
    for (i, s) in series.iter().enumerate() {
        let color = COLORS[i % COLORS.len()];
        let mut seg: Vec<String> = Vec::new();
        let flush = |seg: &mut Vec<String>, o: &mut String| {
            if seg.len() > 1 {
                *o += &format!(
                    r#"<polyline fill="none" stroke="{color}" stroke-width="2.25" stroke-linejoin="round" points="{}"/>"#,
                    seg.join(" ")
                );
            } else if let Some(p) = seg.first() {
                let (a, b) = p.split_once(',').unwrap_or(("0", "0"));
                *o += &format!(r#"<circle cx="{a}" cy="{b}" r="2.5" fill="{color}"/>"#);
            }
            seg.clear();
        };
        for p in &s.points {
            match value(metric, p) {
                Some(v) => seg.push(format!("{:.1},{:.1}", x(p.distance), y(v))),
                None => flush(&mut seg, &mut o),
            }
        }
        flush(&mut seg, &mut o);
    }
    if let Some(h) = hover {
        if let Some(p) = series.first().and_then(|s| s.points.get(h)) {
            o += &format!(
                r#"<line class="hover" x1="{x:.1}" x2="{x:.1}" y1="{TOP}" y2="{}"/>"#,
                TOP + ph,
                x = x(p.distance)
            );
            for (i, s) in series.iter().enumerate() {
                if let Some(v) = s.points.get(h).and_then(|p| value(metric, p)) {
                    o += &format!(
                        r##"<circle cx="{:.1}" cy="{:.1}" r="4" fill="{}" stroke="#111" stroke-width="1.5"/>"##,
                        x(p.distance),
                        y(v),
                        COLORS[i % COLORS.len()]
                    );
                }
            }
        }
    }
    o += "</svg>";
    o
}
