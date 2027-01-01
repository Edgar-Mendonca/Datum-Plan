//! Pictures for report packs: the Gantt chart, the WBS map and the network drawn as a small scene
//! of boxes, lines and text, written as SVG (sharp at any size) and as a PNG the file carries for
//! programs that do not read SVG (shapes only, no text).
use crate::cal::{date_of, DAY};
use crate::fields::Calc;
use crate::pack::look;
use crate::query::GRow;
use chrono::{Datelike, NaiveDate};
use std::fmt::Write;

#[derive(Debug, Clone)]
pub enum Shape {
    /// Colours are hex without '#'; empty: none.
    Rect { x: f64, y: f64, w: f64, h: f64, fill: String, stroke: String, rx: f64 },
    Line { pts: Vec<(f64, f64)>, stroke: String, width: f64, dash: bool },
    Poly { pts: Vec<(f64, f64)>, fill: String },
    /// anchor: 0 start, 1 middle, 2 end.
    Text { x: f64, y: f64, size: f64, anchor: u8, bold: bool, fill: String, s: String },
}

#[derive(Debug, Default, Clone)]
pub struct Scene { pub w: f64, pub h: f64, pub items: Vec<Shape> }

const FONT: &str = "Segoe UI, IBM Plex Sans, Arial, sans-serif";

fn esc(s: &str) -> String { crate::io::pptx::esc(s) }

impl Scene {
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, fill: &str, stroke: &str) { self.items.push(Shape::Rect { x, y, w: w.max(0.0), h: h.max(0.0), fill: fill.into(), stroke: stroke.into(), rx: 0.0 }) }
    fn boxr(&mut self, x: f64, y: f64, w: f64, h: f64, fill: &str, stroke: &str) { self.items.push(Shape::Rect { x, y, w, h, fill: fill.into(), stroke: stroke.into(), rx: 4.0 }) }
    fn line(&mut self, pts: Vec<(f64, f64)>, stroke: &str, width: f64, dash: bool) { self.items.push(Shape::Line { pts, stroke: stroke.into(), width, dash }) }
    fn poly(&mut self, pts: Vec<(f64, f64)>, fill: &str) { self.items.push(Shape::Poly { pts, fill: fill.into() }) }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, x: f64, y: f64, size: f64, s: &str, fill: &str, anchor: u8, bold: bool) { if !s.is_empty() { self.items.push(Shape::Text { x, y, size, anchor, bold, fill: fill.into(), s: s.into() }) } }

    /// The scene as an SVG document.
    pub fn svg(&self) -> String {
        let mut o = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="{FONT}"><rect width="{w}" height="{h}" fill="#FFFFFF"/>"##, w = self.w.ceil(), h = self.h.ceil());
        let col = |c: &str| if c.is_empty() { "none".to_string() } else { format!("#{c}") };
        let pts = |p: &[(f64, f64)]| p.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect::<Vec<_>>().join(" ");
        for s in &self.items {
            let _ = match s {
                Shape::Rect { x, y, w, h, fill, stroke, rx } => write!(o, r#"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="{rx}" fill="{}" stroke="{}"/>"#, col(fill), col(stroke)),
                Shape::Line { pts: p, stroke, width, dash } => write!(o, r#"<polyline points="{}" fill="none" stroke="{}" stroke-width="{width}"{}/>"#, pts(p), col(stroke), if *dash { r#" stroke-dasharray="4 3""# } else { "" }),
                Shape::Poly { pts: p, fill } => write!(o, r#"<polygon points="{}" fill="{}"/>"#, pts(p), col(fill)),
                Shape::Text { x, y, size, anchor, bold, fill, s } => write!(o, r#"<text x="{x:.1}" y="{y:.1}" font-size="{size}" fill="{}"{}{}>{}</text>"#, col(fill), [""," text-anchor=\"middle\""," text-anchor=\"end\""][*anchor as usize % 3], if *bold { r#" font-weight="bold""# } else { "" }, esc(s)),
            };
        }
        o + "</svg>"
    }

    /// The scene's shapes as a PNG (no text), at most `max` pixels wide.
    pub fn png(&self, max: f64) -> Vec<u8> {
        let k = (max / self.w.max(1.0)).min(2.0);
        let (w, h) = ((self.w * k).ceil().max(1.0) as usize, (self.h * k).ceil().max(1.0) as usize);
        let mut px = vec![255u8; w * h * 3];
        let rgb = |c: &str| u32::from_str_radix(c, 16).ok().map(|v| [(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        let mut put = |x: i64, y: i64, c: [u8; 3]| if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h { let i = (y as usize * w + x as usize) * 3; px[i..i + 3].copy_from_slice(&c) };
        let fill = |put: &mut dyn FnMut(i64, i64, [u8; 3]), pts: &[(f64, f64)], c: [u8; 3]| {
            let (y0, y1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1 * k), a.1.max(p.1 * k)));
            for y in y0.floor() as i64..=y1.ceil() as i64 {
                let yc = y as f64 + 0.5;
                let mut xs: Vec<f64> = (0..pts.len()).filter_map(|i| { let (a, b) = (pts[i], pts[(i + 1) % pts.len()]); let (ay, by) = (a.1 * k, b.1 * k); ((ay <= yc) != (by <= yc)).then_some(a.0 * k + (yc - ay) / (by - ay) * (b.0 - a.0) * k) }).collect();
                xs.sort_by(f64::total_cmp);
                for pr in xs.chunks(2) { if let [a, b] = pr { for x in a.round() as i64..b.round() as i64 { put(x, y, c) } } }
            }
        };
        let seg = |put: &mut dyn FnMut(i64, i64, [u8; 3]), a: (f64, f64), b: (f64, f64), wd: f64, c: [u8; 3]| {
            let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) * k).ceil().max(1.0) as i64;
            let r = ((wd * k) / 2.0).max(0.5);
            for s in 0..=n {
                let t = s as f64 / n as f64;
                let (x, y) = ((a.0 + (b.0 - a.0) * t) * k, (a.1 + (b.1 - a.1) * t) * k);
                for dy in (-r).floor() as i64..r.ceil() as i64 { for dx in (-r).floor() as i64..r.ceil() as i64 { put(x as i64 + dx, y as i64 + dy, c) } }
            }
        };
        for s in &self.items {
            match s {
                Shape::Rect { x, y, w: rw, h: rh, fill: f, stroke, .. } => {
                    let pts = [(*x, *y), (x + rw, *y), (x + rw, y + rh), (*x, y + rh)];
                    if let Some(c) = rgb(f) { fill(&mut put, &pts, c) }
                    if let Some(c) = rgb(stroke) { for i in 0..4 { seg(&mut put, pts[i], pts[(i + 1) % 4], 1.0, c) } }
                }
                Shape::Poly { pts, fill: f } => if let Some(c) = rgb(f) { fill(&mut put, pts, c) },
                Shape::Line { pts, stroke, width, .. } => if let Some(c) = rgb(stroke) { for p in pts.windows(2) { seg(&mut put, p[0], p[1], *width, c) } },
                Shape::Text { .. } => {}
            }
        }
        png(w, h, &px)
    }
}

/// An RGB image as PNG bytes.
pub fn png(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
    use flate2::{write::ZlibEncoder, Compression};
    use std::io::Write as _;
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for row in rgb.chunks(w * 3) { raw.push(0); raw.extend_from_slice(row) }
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    let _ = z.write_all(&raw);
    let data = z.finish().unwrap_or_default();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], body: &[u8]| {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        let mut c = flate2::Crc::new();
        c.update(kind);
        c.update(body);
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out.extend_from_slice(&c.sum().to_be_bytes());
    };
    let mut ihdr = (w as u32).to_be_bytes().to_vec();
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &data);
    chunk(b"IEND", &[]);
    out
}

fn cut(s: &str, n: usize) -> String { if s.chars().count() > n { format!("{}…", s.chars().take(n.saturating_sub(1)).collect::<String>()) } else { s.to_string() } }

const ROW: f64 = 22.0;
const HEAD: f64 = 40.0;

/// A Gantt chart of `rows` (cells: ID, name, start, finish) from day `lo` to `hi`.
pub fn gantt(c: &Calc, rows: &[GRow], lo: Option<i64>, hi: Option<i64>, base: u8, lk: &str) -> Scene {
    let l = look(lk);
    let (lo, hi) = (lo.unwrap_or(c.s.start / DAY) - 1, hi.unwrap_or(c.s.finish / DAY + 1) + 1);
    let span = (hi - lo).max(1) as f64;
    let (cw, left) = (640.0, 560.0);
    let mut s = Scene { w: left + cw + 10.0, h: HEAD + rows.len().max(1) as f64 * ROW + 6.0, items: vec![] };
    let x = |d: f64| left + (d - lo as f64) / span * cw;
    // Heading and the time scale.
    s.rect(0.0, 0.0, s.w, HEAD, l.band, "");
    for (cx, t, a) in [(8.0, "ID", 0), (78.0, "Task", 0), (470.0, "Start", 2), (552.0, "Finish", 2)] { s.text(cx, 26.0, 11.0, t, l.dark, a, true) } // i18n
    let step = if span <= 70.0 { 7 } else if span <= 800.0 { 31 } else { 92 };
    let mut d = date_of(lo * DAY);
    d = if step == 7 { d - chrono::Duration::days(d.weekday().num_days_from_monday() as i64) } else { NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d) };
    let end = date_of(hi * DAY);
    let mut ticks = vec![];
    while d <= end {
        ticks.push(d);
        d = if step == 7 { d + chrono::Duration::days(7) } else { let m = d.month0() + if step == 31 { 1 } else { 3 }; NaiveDate::from_ymd_opt(d.year() + (m / 12) as i32, m % 12 + 1, 1).unwrap_or(end) };
        if ticks.len() > 400 { break }
    }
    let every = (ticks.len() / 14).max(1);
    for (j, t) in ticks.iter().enumerate() {
        let tx = x((crate::cal::at(*t) / DAY) as f64);
        if tx < left || tx > s.w { continue }
        s.line(vec![(tx, HEAD - 14.0), (tx, s.h)], l.line, 0.5, false);
        if j % every == 0 { s.text(tx + 3.0, HEAD - 4.0, 10.0, &if step == 7 { t.format("%d %b").to_string() } else { t.format("%b %y").to_string() }, l.muted, 0, false) }
    }
    s.text(left + 4.0, 14.0, 10.0, &format!("{} – {}", date_of(lo * DAY).format(&c.fmt), end.format(&c.fmt)), l.muted, 0, false);
    s.line(vec![(0.0, HEAD), (s.w, HEAD)], l.line, 1.0, false);
    s.line(vec![(left, 0.0), (left, s.h)], l.line, 1.0, false);
    // Rows.
    for (k, r) in rows.iter().enumerate() {
        let y = HEAD + k as f64 * ROW;
        if k % 2 == 1 { s.rect(0.0, y, s.w, ROW, "F7F9FB", "") }
        let sum = r.kind != "task";
        let cell = |n: usize| r.cells.get(n).cloned().unwrap_or_default();
        let ind = r.lvl as f64 * 10.0;
        s.text(8.0, y + 15.0, 10.0, &cell(0), l.muted, 0, false);
        s.text(78.0 + ind, y + 15.0, 10.5, &cut(&r.name, ((300.0 - ind) / 6.0) as usize), l.text, 0, sum);
        s.text(470.0, y + 15.0, 10.0, &cell(2), l.text, 2, false);
        s.text(552.0, y + 15.0, 10.0, &cell(3), l.text, 2, false);
        let b = &r.bar;
        if let (Some(bs), Some(bf)) = (b.bs, b.bf) { let _ = base; s.rect(x(bs), y + 16.0, (x(bf) - x(bs)).max(1.0), 3.0, "9AA5B0", ""); }
        let (x0, x1) = (x(b.s).max(left), x(b.f).min(s.w));
        let col = if r.crit { l.bad } else { l.accent };
        if r.ms {
            let (cx, cy) = (x(b.f), y + 11.0);
            if cx >= left { s.poly(vec![(cx, cy - 6.0), (cx + 6.0, cy), (cx, cy + 6.0), (cx - 6.0, cy)], if r.crit { l.bad } else { l.dark }) }
        } else if sum {
            s.rect(x0, y + 8.0, x1 - x0, 5.0, l.dark, "");
            for e in [x0, x1] { s.poly(vec![(e - 4.0, y + 8.0), (e + 4.0, y + 8.0), (e, y + 16.0)], l.dark) }
        } else if x1 > x0 {
            s.rect(x0, y + 5.0, (x1 - x0).max(2.0), 10.0, col, "");
            if b.pct > 0 { s.rect(x0, y + 8.0, (x1 - x0) * b.pct as f64 / 100.0, 4.0, l.dark, "") }
        }
    }
    // The status date.
    let sd = (c.progress_at() / DAY) as f64;
    if sd > lo as f64 && sd < hi as f64 { s.line(vec![(x(sd), HEAD), (x(sd), s.h)], l.watch, 1.5, true) }
    s
}

/// The WBS map as laid out by `wbsmap::map` (top-down).
pub fn wbs(m: &crate::wbsmap::WMap, lk: &str) -> Scene {
    let l = look(lk);
    let (bw, bh) = (m.bw as f64, m.bh as f64);
    let mut s = Scene { w: m.w as f64 + 20.0, h: m.h as f64 + 20.0, items: vec![] };
    let o = 10.0;
    for n in &m.nodes {
        let Some(p) = usize::try_from(n.parent).ok().and_then(|k| m.nodes.get(k)) else { continue };
        let (px, py, nx, ny) = (p.x as f64 + o, p.y as f64 + o, n.x as f64 + o, n.y as f64 + o);
        let pts = if p.stack { vec![(px + 10.0, py + bh), (px + 10.0, ny + bh / 2.0), (nx, ny + bh / 2.0)] } else { let my = py + bh + (ny - py - bh) / 2.0; vec![(px + bw / 2.0, py + bh), (px + bw / 2.0, my), (nx + bw / 2.0, my), (nx + bw / 2.0, ny)] };
        s.line(pts, l.muted, 1.0, false);
    }
    for n in &m.nodes {
        let (x, y) = (n.x as f64 + o, n.y as f64 + o);
        let top = n.parent < 0;
        s.boxr(x, y, bw, bh, if top { l.dark } else if n.sum { l.band } else { "FFFFFF" }, if n.crit { l.bad } else { l.line });
        s.rect(x, y, bw, 4.0, [l.line, l.accent, l.ok, l.bad][n.status.min(3) as usize], "");
        let tc = if top { "FFFFFF" } else { l.text };
        let name = format!("{}{}", if n.wbs.is_empty() { String::new() } else { format!("{} ", n.wbs) }, n.name);
        s.text(x + 8.0, y + 20.0, 11.0, &cut(&name, (bw / 6.4) as usize), tc, 0, n.sum || top);
        s.text(x + 8.0, y + 36.0, 9.5, &cut(&n.line, (bw / 5.6) as usize), if top { "DDDDDD" } else { l.muted }, 0, false);
        if n.hidden > 0 { s.text(x + bw - 6.0, y + bh - 6.0, 9.0, &format!("+{}", n.hidden), l.muted, 2, false) }
    }
    s
}

/// A network diagram as laid out by `network::layout`: boxes by column and row, links between them.
pub fn network(c: &Calc, nodes: &[(u32, usize, usize)], links: &[crate::network::NetLink], lk: &str) -> Scene {
    let l = look(lk);
    let (gx, gy, bw, bh) = (210.0, 80.0, 180.0, 58.0);
    let pos = |col: usize, row: usize| (14.0 + col as f64 * gx, 14.0 + row as f64 * gy);
    let (cols, rows) = nodes.iter().fold((1, 1), |a, x| (a.0.max(x.1 + 1), a.1.max(x.2 + 1)));
    let mut s = Scene { w: 14.0 + cols as f64 * gx, h: 14.0 + rows as f64 * gy, items: vec![] };
    let at: std::collections::HashMap<u32, (usize, usize)> = nodes.iter().map(|x| (x.0, (x.1, x.2))).collect();
    for k in links {
        let (Some(&a), Some(&b)) = (at.get(&k.from), at.get(&k.to)) else { continue };
        let (a, b) = (pos(a.0, a.1), pos(b.0, b.1));
        let (x0, y0, x1, y1) = (a.0 + bw, a.1 + bh / 2.0, b.0, b.1 + bh / 2.0);
        let mx = x0 + (x1 - x0).max(20.0) / 2.0;
        s.line(vec![(x0, y0), (mx, y0), (mx, y1), (x1, y1)], if k.crit { l.bad } else { l.muted }, if k.crit { 1.6 } else { 1.0 }, false);
        s.poly(vec![(x1, y1), (x1 - 6.0, y1 - 3.5), (x1 - 6.0, y1 + 3.5)], if k.crit { l.bad } else { l.muted });
    }
    for &(uid, col, row) in nodes {
        let Some(i) = c.p.idx(uid) else { continue };
        let (bx, by) = pos(col, row);
        let crit = c.s.critical(c.p, i);
        s.boxr(bx, by, bw, bh, "FFFFFF", if crit { l.bad } else { l.line });
        s.rect(bx, by, 4.0, bh, if crit { l.bad } else { l.accent }, "");
        let t = &c.p.tasks[i];
        s.text(bx + 10.0, by + 16.0, 9.5, &t.code, l.muted, 0, false);
        s.text(bx + 10.0, by + 32.0, 11.0, &cut(&t.name, 26), l.text, 0, true);
        let df = |m: i64| date_of(m).format(&c.fmt).to_string();
        s.text(bx + 10.0, by + 49.0, 9.5, &format!("{} – {}", df(c.s.es[i]), df((c.s.ef[i] - 1).max(c.s.es[i]))), l.muted, 0, false);
    }
    s
}

/// The line of balance as `lob::lob` gives it: locations up the side (the first at the bottom), time
/// along the bottom, each trade's line through its locations (planned solid, now dashed when it differs),
/// the status date and the warnings marked.
pub fn lob(o: &crate::lob::Lob, lk: &str) -> Scene {
    let l = look(lk);
    let (left, cw, row, top) = (170.0, 700.0, (300.0 / o.rows.len().max(1) as f64).clamp(14.0, 34.0), 24.0);
    let h = top + o.rows.len().max(1) as f64 * row;
    let mut s = Scene { w: left + cw + 14.0, h: h + 40.0 + 16.0 * o.lines.len().div_ceil(4) as f64, items: vec![] };
    let (lo, hi) = (o.start / DAY - 1, o.finish / DAY + 2);
    let span = (hi - lo).max(1) as f64;
    let x = |t: i64| left + (t as f64 / DAY as f64 - lo as f64) / span * cw;
    let y = |r: usize, up: bool| h - (r as f64 + up as u8 as f64) * row;
    for (k, r) in o.rows.iter().enumerate() {
        if k % 2 == 1 { s.rect(left, y(k, true), cw, row, "F7F9FB", "") }
        s.text(left - 6.0, y(k, false) - row / 2.0 + 4.0, 10.0, &cut(&r.name, 26), l.text, 2, false);
        s.line(vec![(left, y(k, false)), (left + cw, y(k, false))], l.line, 0.5, false);
    }
    s.line(vec![(left, top), (left, h), (left + cw, h)], l.muted, 1.0, false);
    let step = if span <= 70.0 { 7 } else if span <= 800.0 { 30 } else { 91 };
    let mut d = lo;
    while d <= hi { let tx = x(d * DAY); s.line(vec![(tx, h), (tx, h + 4.0)], l.muted, 0.5, false); s.text(tx, h + 16.0, 9.0, &date_of(d * DAY).format(if step == 7 { "%d %b" } else { "%b %y" }).to_string(), l.muted, 1, false); d += step; }
    for (k, ln) in o.lines.iter().enumerate() {
        let col = if ln.color.len() == 7 { ln.color[1..].to_string() } else { l.series[k % l.series.len()].to_string() };
        let pts = |plan: bool| ln.cells.iter().flat_map(|c| { let (a, b) = if plan { (c.plan_start, c.plan_finish) } else { (c.start, c.finish) }; [(x(a), y(c.row, false)), (x(b), y(c.row, true))] }).collect::<Vec<_>>();
        s.line(pts(true), &col, 2.0, false);
        if ln.cells.iter().any(|c| (c.start, c.finish) != (c.plan_start, c.plan_finish)) { s.line(pts(false), &col, 1.5, true) }
        let (lx, ly) = (left + (k % 4) as f64 * (cw / 4.0), h + 34.0 + (k / 4) as f64 * 16.0);
        s.line(vec![(lx, ly - 3.0), (lx + 18.0, ly - 3.0)], &col, 2.5, false);
        s.text(lx + 22.0, ly, 10.0, &cut(&ln.name, 24), l.text, 0, false);
    }
    if let Some(sd) = o.status.map(|t| t + DAY) { if sd > lo * DAY && sd < hi * DAY { s.line(vec![(x(sd), top), (x(sd), h)], l.watch, 1.5, true) } }
    for w in &o.warnings {
        let (cx, cy) = (x(w.at), y(w.row, false) - row / 2.0);
        s.poly(vec![(cx, cy - 6.0), (cx + 6.0, cy), (cx, cy + 6.0), (cx - 6.0, cy)], l.bad);
    }
    s
}
