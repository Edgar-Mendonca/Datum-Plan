//! Layouts for the sheet chart kinds that need more than the cells' values: waterfall steps, Pareto
//! order and running share, histogram bins, box-plot quartiles, funnel shares, treemap rectangles
//! (squarified), and trendlines (linear, exponential, moving average). The window draws what these give.
use crate::model::SheetChart;
use crate::sheet::ChartData;
use serde::Serialize;

/// What a chart kind adds to its data for drawing (the parts a kind does not use stay empty).
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Shape {
    /// Waterfall: each category's bar from `start` to `end`, and its kind: 0 rise, 1 fall, 2 total.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub steps: Vec<(f64, f64, u8)>,
    /// Box plot: each series' [low whisker, q1, median, q3, high whisker, mean] (whiskers within 1.5 × IQR) and the values beyond them.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub boxes: Vec<[f64; 6]>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub outliers: Vec<Vec<f64>>,
    /// Funnel: each stage's share of the first.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub share: Vec<f64>,
    /// Treemap: each category's rectangle (x, y, w, h) as fractions of the plot.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub rects: Vec<[f64; 4]>,
}

/// The kinds drawn from a [`Shape`] or from data reworked here.
pub const SPECIAL: [&str; 6] = ["waterfall", "pareto", "histogram", "box", "funnel", "treemap"];

/// Waterfall steps: each value rises or falls from the running total; a total (its position in
/// `totals`) stands from zero at its own value and the running total goes on from there.
pub fn waterfall(v: &[Option<f64>], totals: &[u32]) -> Vec<(f64, f64, u8)> {
    let mut run = 0.0;
    v.iter().enumerate().map(|(i, x)| {
        let x = x.unwrap_or(0.0);
        if totals.contains(&(i as u32)) { run = x; return (0.0, x, 2) }
        let s = run;
        run += x;
        (s, run, u8::from(x < 0.0))
    }).collect()
}

/// Pareto: the categories with a value, largest first (ties keep their order), and the running share of
/// the total (0–1) at each.
pub fn pareto(v: &[Option<f64>]) -> (Vec<usize>, Vec<f64>) {
    let mut order: Vec<usize> = (0..v.len()).filter(|&i| v[i].is_some_and(f64::is_finite)).collect();
    order.sort_by(|&a, &b| v[b].unwrap_or(0.0).total_cmp(&v[a].unwrap_or(0.0)));
    let tot: f64 = order.iter().map(|&i| v[i].unwrap_or(0.0).max(0.0)).sum();
    let mut run = 0.0;
    let cum = order.iter().map(|&i| { run += v[i].unwrap_or(0.0).max(0.0); if tot > 0.0 { run / tot } else { 0.0 } }).collect();
    (order, cum)
}

/// A step of 1, 2, 2.5 or 5 times a power of ten, at least `raw`.
fn nice(raw: f64) -> f64 {
    if raw <= 0.0 || !raw.is_finite() { return 1.0 }
    let mag = 10f64.powf(raw.log10().floor());
    let f = raw / mag;
    mag * [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().find(|s| f <= *s + 1e-9).unwrap_or(10.0)
}

/// Histogram bins over the values: `n` bins (0: as many as Sturges' rule gives), widened to a round
/// width and started on a multiple of it. Each bin is (from, to, count); a value on an inner edge
/// counts in the bin it starts, the largest value in the last bin.
pub fn bins(v: &[f64], n: u16) -> Vec<(f64, f64, u32)> {
    let v: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    let (Some(lo), Some(hi)) = (v.iter().copied().reduce(f64::min), v.iter().copied().reduce(f64::max)) else { return vec![] };
    let n = if n == 0 { ((v.len() as f64).log2().ceil() as usize + 1).clamp(1, 50) } else { n.min(200) as usize };
    let w = nice(if hi > lo { (hi - lo) / n as f64 } else { 1.0 });
    let start = (lo / w).floor() * w;
    let count = (((hi - start) / w - 1e-9).ceil() as usize).max(1);
    let mut out: Vec<(f64, f64, u32)> = (0..count).map(|k| (start + w * k as f64, start + w * (k + 1) as f64, 0)).collect();
    for x in v { let k = (((x - start) / w + 1e-9).floor() as usize).min(count - 1); out[k].2 += 1; }
    out
}

/// A quantile of sorted values, interpolated as QUARTILE.INC does.
fn quantile(s: &[f64], p: f64) -> f64 {
    let at = p * (s.len() - 1) as f64;
    let (i, f) = (at.floor() as usize, at.fract());
    if i + 1 < s.len() { s[i] + (s[i + 1] - s[i]) * f } else { s[i] }
}

/// A box plot of the values: [low whisker, q1, median, q3, high whisker, mean] and the outliers
/// (beyond 1.5 × the interquartile range). None for no values.
pub fn box_plot(v: &[f64]) -> Option<([f64; 6], Vec<f64>)> {
    let mut s: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if s.is_empty() { return None }
    s.sort_by(f64::total_cmp);
    let (q1, med, q3) = (quantile(&s, 0.25), quantile(&s, 0.5), quantile(&s, 0.75));
    let (lo, hi) = (q1 - 1.5 * (q3 - q1), q3 + 1.5 * (q3 - q1));
    let inside = || s.iter().copied().filter(|x| *x >= lo - 1e-12 && *x <= hi + 1e-12);
    let (wl, wh) = (inside().reduce(f64::min).unwrap_or(q1), inside().reduce(f64::max).unwrap_or(q3));
    let mean = s.iter().sum::<f64>() / s.len() as f64;
    Some(([wl, q1, med, q3, wh, mean], s.iter().copied().filter(|x| *x < lo - 1e-12 || *x > hi + 1e-12).collect()))
}

/// A squarified treemap of the values in a `w` × `h` box: each value's rectangle (x, y, w, h) as
/// fractions of the box, in the values' order (a value of zero or less gets an empty one).
pub fn squarify(v: &[f64], w: f64, h: f64) -> Vec<[f64; 4]> {
    let mut out = vec![[0.0; 4]; v.len()];
    let tot: f64 = v.iter().filter(|x| **x > 0.0 && x.is_finite()).sum();
    if tot <= 0.0 || w <= 0.0 || h <= 0.0 { return out }
    let mut items: Vec<(usize, f64)> = v.iter().enumerate().filter(|(_, x)| **x > 0.0 && x.is_finite()).map(|(i, x)| (i, x / tot * w * h)).collect();
    items.sort_by(|a, b| b.1.total_cmp(&a.1));
    // The worst aspect ratio of a row of areas laid along a side.
    let worst = |row: &[(usize, f64)], side: f64| { let s: f64 = row.iter().map(|x| x.1).sum(); row.iter().map(|x| (side * side * x.1 / (s * s)).max(s * s / (side * side * x.1))).fold(0.0, f64::max) };
    let (mut x, mut y, mut rw, mut rh) = (0.0, 0.0, w, h);
    let mut i = 0;
    while i < items.len() {
        let side = rw.min(rh);
        let mut j = i + 1;
        while j < items.len() && worst(&items[i..=j], side) <= worst(&items[i..j], side) { j += 1 }
        let row = &items[i..j];
        let s: f64 = row.iter().map(|x| x.1).sum();
        if rw >= rh {
            // A column on the left, as wide as the row's area needs.
            let cw = s / rh;
            let mut yy = y;
            for (k, a) in row { out[*k] = [x / w, yy / h, cw / w, a / cw / h]; yy += a / cw; }
            x += cw; rw -= cw;
        } else {
            let ch = s / rw;
            let mut xx = x;
            for (k, a) in row { out[*k] = [xx / w, y / h, a / ch / w, ch / h]; xx += a / ch; }
            y += ch; rh -= ch;
        }
        i = j;
    }
    out
}

/// A trendline through points (x, y): "linear" (least squares), "exp" (y = a·e^(bx), over the
/// positive values) or "avg" (the moving average of `period` points). The points to draw it through.
pub fn trend(kind: &str, period: u8, pts: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut p: Vec<(f64, f64)> = pts.iter().copied().filter(|(x, y)| x.is_finite() && y.is_finite()).collect();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    let fit = |q: &[(f64, f64)]| -> Option<(f64, f64)> {
        let n = q.len() as f64;
        if q.len() < 2 { return None }
        let (mx, my) = (q.iter().map(|x| x.0).sum::<f64>() / n, q.iter().map(|x| x.1).sum::<f64>() / n);
        let sxx: f64 = q.iter().map(|x| (x.0 - mx).powi(2)).sum();
        if sxx == 0.0 { return None }
        let b = q.iter().map(|x| (x.0 - mx) * (x.1 - my)).sum::<f64>() / sxx;
        Some((my - b * mx, b))
    };
    let (Some(x0), Some(x1)) = (p.first().map(|x| x.0), p.last().map(|x| x.0)) else { return vec![] };
    match kind {
        "linear" => fit(&p).map(|(a, b)| vec![(x0, a + b * x0), (x1, a + b * x1)]).unwrap_or_default(),
        "exp" => {
            let logs: Vec<(f64, f64)> = p.iter().filter(|x| x.1 > 0.0).map(|x| (x.0, x.1.ln())).collect();
            fit(&logs).map(|(a, b)| (0..=32).map(|k| { let x = x0 + (x1 - x0) * k as f64 / 32.0; (x, (a + b * x).exp()) }).collect()).unwrap_or_default()
        }
        "avg" => {
            let n = (period.max(2) as usize).min(p.len().max(1));
            if p.len() < n { return vec![] }
            (n - 1..p.len()).map(|i| (p[i].0, p[i + 1 - n..=i].iter().map(|x| x.1).sum::<f64>() / n as f64)).collect()
        }
        _ => vec![],
    }
}

/// A number as a short label (up to four significant digits, no trailing zeros).
fn short(x: f64) -> String {
    let d = if x == 0.0 { 0 } else { (3 - x.abs().log10().floor() as i32).clamp(0, 6) as usize };
    let t = format!("{x:.d$}");
    if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t }
}

/// Reworks a chart's data for its kind: the special kinds get their layout (the chart's filter applied
/// first), and series with a trendline get its points (x: the category's place among those shown, or
/// the scatter chart's x).
pub fn apply(ch: &SheetChart, d: &mut ChartData) {
    let kind = ch.kind.as_str();
    if SPECIAL.contains(&kind) {
        // The chart's filter: skipped categories and hidden series are left out here (the window draws what is left).
        let keep: Vec<usize> = (0..d.cats.len().max(d.vals.iter().map(Vec::len).max().unwrap_or(0))).filter(|j| !ch.skip.contains(&(*j as u32))).collect();
        let cut = |v: &[Option<f64>]| keep.iter().map(|&j| v.get(j).copied().flatten()).collect::<Vec<_>>();
        let shown: Vec<usize> = (0..d.vals.len()).filter(|&i| !ch.series.get(i).is_some_and(|s| s.hide)).collect();
        d.cats = keep.iter().map(|&j| d.cats.get(j).cloned().unwrap_or_default()).collect();
        d.xs = cut(&d.xs);
        d.vals = shown.iter().map(|&i| cut(&d.vals[i])).collect();
        d.names = shown.iter().map(|&i| d.names.get(i).cloned().unwrap_or_default()).collect();
        d.fmts = shown.iter().map(|&i| d.fmts.get(i).cloned().unwrap_or_default()).collect();
        let first = d.vals.first().cloned().unwrap_or_default();
        let nums = |v: &[Option<f64>]| v.iter().flatten().copied().collect::<Vec<f64>>();
        let mut sh = Shape::default();
        match kind {
            "waterfall" => sh.steps = waterfall(&first, &ch.totals),
            "funnel" => { let top = first.iter().flatten().copied().find(|x| *x != 0.0).unwrap_or(0.0); sh.share = first.iter().map(|x| if top != 0.0 { x.unwrap_or(0.0) / top } else { 0.0 }).collect() }
            "treemap" => sh.rects = squarify(&first.iter().map(|x| x.unwrap_or(0.0)).collect::<Vec<_>>(), ch.w.max(120) as f64, (ch.h.max(80) as f64 - if ch.title.is_empty() { 16.0 } else { 40.0 }).max(40.0)),
            "box" => for v in &d.vals { let (b, o) = box_plot(&nums(v)).unwrap_or(([0.0; 6], vec![])); sh.boxes.push(b); sh.outliers.push(o); },
            "pareto" => {
                let (order, cum) = pareto(&first);
                d.cats = order.iter().map(|&j| d.cats.get(j).cloned().unwrap_or_default()).collect();
                d.xs = order.iter().map(|&j| d.xs.get(j).copied().flatten()).collect();
                d.vals = vec![order.iter().map(|&j| first[j]).collect(), cum.into_iter().map(Some).collect()];
                d.names = vec![d.names.first().cloned().unwrap_or_default(), "Cumulative %".into()]; // i18n
                d.fmts = vec![d.fmts.first().cloned().unwrap_or_default(), "0%".into()];
            }
            _ => {
                // Histogram: every value of every series shown, in bins.
                let b = bins(&d.vals.iter().flat_map(|v| nums(v)).collect::<Vec<_>>(), ch.bins);
                d.cats = b.iter().map(|x| format!("{}–{}", short(x.0), short(x.1))).collect();
                d.xs = b.iter().map(|x| Some(x.0)).collect();
                d.vals = vec![b.iter().map(|x| Some(x.2 as f64)).collect()];
                d.names = vec!["Count".into()]; // i18n
                d.fmts = vec!["0".into()];
            }
        }
        d.shape = Some(sh);
        return;
    }
    if ch.series.iter().all(|s| s.trend.is_empty()) { return }
    let scatter = kind == "scatter";
    d.trend = ch.series.iter().zip(&d.vals).map(|(s, v)| {
        if s.trend.is_empty() || s.hide { return vec![] }
        let mut at = 0.0;
        let pts: Vec<(f64, f64)> = v.iter().enumerate().filter(|(j, _)| !ch.skip.contains(&(*j as u32))).filter_map(|(j, y)| {
            let x = if scatter { d.xs.get(j).copied().flatten() } else { Some(at) };
            at += 1.0;
            Some((x?, (*y)?))
        }).collect();
        trend(&s.trend, s.period, &pts)
    }).collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ChartSeries, SheetChart};

    #[test]
    fn waterfall_runs_and_totals() {
        let s = waterfall(&[Some(100.0), Some(30.0), Some(-50.0), None, Some(80.0)], &[4]);
        assert_eq!(s, vec![(0.0, 100.0, 0), (100.0, 130.0, 0), (130.0, 80.0, 1), (80.0, 80.0, 0), (0.0, 80.0, 2)]);
    }

    #[test]
    fn pareto_orders_and_sums() {
        let (o, c) = pareto(&[Some(10.0), Some(40.0), None, Some(30.0), Some(20.0)]);
        assert_eq!(o, vec![1, 3, 4, 0]);
        assert_eq!(c, vec![0.4, 0.7, 0.9, 1.0]);
    }

    #[test]
    fn histogram_bins_are_round() {
        let b = bins(&[1.0, 2.0, 2.5, 3.0, 7.0, 9.9, 10.0], 5);
        assert_eq!(b.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), vec![(0.0, 2.0), (2.0, 4.0), (4.0, 6.0), (6.0, 8.0), (8.0, 10.0)]);
        assert_eq!(b.iter().map(|x| x.2).collect::<Vec<_>>(), vec![1, 3, 0, 1, 2], "2.0 starts the second bin; 10 is in the last");
        assert_eq!(bins(&[5.0, 5.0], 0), vec![(5.0, 6.0, 2)], "one value: one bin");
        assert!(bins(&[], 4).is_empty());
        assert_eq!(bins(&(1..=100).map(f64::from).collect::<Vec<_>>(), 0).len(), 5, "Sturges asks for 8 bins of 12.4: widened to round 20s");
    }

    #[test]
    fn box_plot_quartiles_and_outliers() {
        let (b, o) = box_plot(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 100.0]).unwrap();
        assert_eq!(&b[1..4], &[3.0, 5.0, 7.0], "quartiles as QUARTILE.INC");
        assert_eq!((b[0], b[4]), (1.0, 8.0), "whiskers stop at the last value within 1.5 × IQR");
        assert_eq!(o, vec![100.0]);
        assert!((b[5] - 136.0 / 9.0).abs() < 1e-9);
        assert!(box_plot(&[]).is_none());
    }

    #[test]
    fn treemap_fills_the_box() {
        let r = squarify(&[6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0], 6.0, 4.0);
        let area: f64 = r.iter().map(|x| x[2] * x[3]).sum();
        assert!((area - 1.0).abs() < 1e-9, "the areas add up to the box");
        for (x, v) in r.iter().zip([6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0]) { assert!((x[2] * x[3] * 24.0 - v).abs() < 1e-9, "each area is its value"); assert!(x[0] >= -1e-9 && x[1] >= -1e-9 && x[0] + x[2] <= 1.0 + 1e-9 && x[1] + x[3] <= 1.0 + 1e-9); }
        // The first two (6 and 6 in a 6 × 4 box) make a column of two squares on the left.
        assert!((r[0][2] - 0.5).abs() < 1e-9 && (r[0][3] - 0.5).abs() < 1e-9);
        assert_eq!(squarify(&[0.0, -1.0], 1.0, 1.0), vec![[0.0; 4]; 2]);
    }

    #[test]
    fn trendlines() {
        let p: Vec<(f64, f64)> = (0..5).map(|x| (x as f64, 2.0 * x as f64 + 1.0)).collect();
        assert_eq!(trend("linear", 0, &p), vec![(0.0, 1.0), (4.0, 9.0)]);
        let e: Vec<(f64, f64)> = (0..4).map(|x| (x as f64, 3.0 * (0.5 * x as f64).exp())).collect();
        let t = trend("exp", 0, &e);
        assert_eq!(t.len(), 33);
        assert!((t[32].1 - 3.0 * 1.5f64.exp()).abs() < 1e-9 && (t[0].1 - 3.0).abs() < 1e-9);
        assert_eq!(trend("avg", 3, &[(0.0, 1.0), (1.0, 2.0), (2.0, 6.0), (3.0, 4.0)]), vec![(2.0, 3.0), (3.0, 4.0)]);
        assert!(trend("linear", 0, &[(1.0, 1.0)]).is_empty());
    }

    #[test]
    fn apply_reworks_the_data() {
        let d0 = ChartData { cats: vec!["A".into(), "B".into(), "C".into()], xs: vec![None; 3], names: vec!["Cost".into()], vals: vec![vec![Some(5.0), Some(20.0), Some(15.0)]], fmts: vec![String::new()], ..Default::default() };
        let mut d = d0.clone();
        apply(&SheetChart { kind: "pareto".into(), series: vec![ChartSeries::default()], ..Default::default() }, &mut d);
        assert_eq!(d.cats, vec!["B", "C", "A"]);
        assert_eq!(d.vals[1], vec![Some(0.5), Some(0.875), Some(1.0)]);
        let mut d = d0.clone();
        apply(&SheetChart { kind: "waterfall".into(), skip: vec![1], series: vec![ChartSeries::default()], ..Default::default() }, &mut d);
        assert_eq!((d.cats.len(), d.shape.unwrap().steps), (2, vec![(0.0, 5.0, 0), (5.0, 20.0, 0)]), "a skipped category is left out");
        let mut d = d0.clone();
        apply(&SheetChart { kind: "histogram".into(), bins: 2, series: vec![ChartSeries::default()], ..Default::default() }, &mut d);
        assert_eq!((d.cats.clone(), d.vals[0].clone()), (vec!["0–10".to_string(), "10–20".into()], vec![Some(1.0), Some(2.0)]));
        let mut d = d0.clone();
        apply(&SheetChart { kind: "line".into(), series: vec![ChartSeries { trend: "linear".into(), ..Default::default() }], ..Default::default() }, &mut d);
        let t = &d.trend[0];
        assert!(t.len() == 2 && (t[0].1 - 25.0 / 3.0).abs() < 1e-9 && (t[1].1 - 55.0 / 3.0).abs() < 1e-9 && t[1].0 == 2.0, "{t:?}");
    }
}
