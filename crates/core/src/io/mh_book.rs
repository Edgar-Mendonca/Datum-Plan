//! Man-hours by package and discipline as a workbook: a Summary (planned, earned and % earned per
//! discipline and package), one sheet per period (Monthly or Weekly: totals, cumulative, people and
//! the planned hours of each discipline, with a native histogram and cumulative curves), a By package
//! sheet, and a Detail sheet (one row per package, discipline and period) for pivot tables.
use crate::progress::{ManHours, MhRow};
use std::path::Path;

fn serial(d: i64) -> f64 { d as f64 + 25569.0 }
const PALETTE: [u32; 12] = [0x1F77B4, 0xFF7F0E, 0x2CA02C, 0xD62728, 0x9467BD, 0x8C564B, 0xE377C2, 0x7F7F7F, 0xBCBD22, 0x17BECF, 0x0B5CAD, 0xA0522D];

/// Writes the workbook; `sheets` are (name, man-hours) for each period length, e.g. Monthly and Weekly.
pub fn write(path: &Path, title: &str, sheets: &[(String, ManHours)]) -> Result<(), String> {
    use rust_xlsxwriter::{Chart, ChartFont, ChartFormat, ChartLegendPosition, ChartLine, ChartSolidFill, ChartType, Format, FormatAlign, FormatBorder, Workbook};
    let e = |x: rust_xlsxwriter::XlsxError| x.to_string();
    let mut wb = Workbook::new();
    let title_f = Format::new().set_bold().set_font_size(14).set_font_color(0x1F3864);
    let note_f = Format::new().set_italic().set_font_color(0x8C8C8C);
    let head_f = Format::new().set_bold().set_font_color(0xFFFFFF).set_background_color(0x1F3864).set_text_wrap().set_align(FormatAlign::Center).set_align(FormatAlign::VerticalCenter).set_border(FormatBorder::Thin).set_border_color(0xBFBFBF);
    let thin = |f: Format| f.set_border(FormatBorder::Thin).set_border_color(0xD9D9D9);
    let num = thin(Format::new().set_num_format("#,##0"));
    let one = thin(Format::new().set_num_format("#,##0.0"));
    let pct = thin(Format::new().set_num_format("0.0%"));
    let txt = thin(Format::new());
    let bold_n = thin(Format::new().set_bold().set_num_format("#,##0").set_background_color(0xEAF1FB));
    let bold_p = thin(Format::new().set_bold().set_num_format("0.0%").set_background_color(0xEAF1FB));
    let bold_t = thin(Format::new().set_bold().set_background_color(0xEAF1FB));
    let day_f = thin(Format::new().set_num_format("dd-mmm-yy").set_align(FormatAlign::Center));
    let Some((_, m0)) = sheets.first() else { return Err("Nothing to save.".into()) };
    let find = |m: &'_ ManHours, p: &str, d: &str| -> Option<MhRow> { m.rows.iter().find(|r| r.key == p && r.discipline == d).cloned() };
    let status = crate::cal::date_of(m0.status_day.max(0) * crate::cal::DAY).format("%d-%b-%y").to_string();
    let note = format!("Planned: baseline work over the baseline dates. Earned: planned hours × progress, to the status date ({status}). Hours, not hours booked.");

    // Summary: a row per discipline, Planned and Earned per package, then the totals.
    {
        let ws = wb.add_worksheet();
        ws.set_name("Summary").map_err(e)?;
        ws.write_string_with_format(0, 0, format!("{title} – Man-hours by package and discipline"), &title_f).map_err(e)?;
        ws.write_string_with_format(1, 0, &note, &note_f).map_err(e)?;
        let (h1, h2) = (3u32, 4u32);
        ws.merge_range(h1, 0, h2, 0, "Discipline", &head_f).map_err(e)?;
        // Packages by key (two plans may share a name), then the total.
        let cols: Vec<(&str, &str)> = m0.keys.iter().zip(&m0.packages).map(|(k, p)| (k.as_str(), p.as_str())).chain([("", "Total")]).collect();
        for (k, &(_, p)) in cols.iter().enumerate() {
            let c = 1 + 3 * k as u16;
            ws.merge_range(h1, c, h1, c + 2, p, &head_f).map_err(e)?;
            for (j, h) in ["Planned h", "Earned h", "% earned"].iter().enumerate() { ws.write_string_with_format(h2, c + j as u16, *h, &head_f).map_err(e)?; }
            for j in 0..3 { ws.set_column_width(c + j, 11).map_err(e)?; }
        }
        ws.set_column_width(0, 30).map_err(e)?;
        ws.set_row_height(h1, 30).map_err(e)?;
        let mut names: Vec<String> = m0.disciplines.clone();
        names.push(String::new());
        for (i, d) in names.iter().enumerate() {
            let r = h2 + 1 + i as u32;
            let tot = d.is_empty();
            ws.write_string_with_format(r, 0, if tot { "Total" } else { d.as_str() }, if tot { &bold_t } else { &txt }).map_err(e)?;
            for (k, &(key, _)) in cols.iter().enumerate() {
                let c = 1 + 3 * k as u16;
                let row = find(m0, key, d);
                let (pl, ea) = row.map_or((0.0, 0.0), |x| (x.planned_total, x.earned_total));
                let (nf, pf) = if tot || key.is_empty() { (&bold_n, &bold_p) } else { (&num, &pct) };
                if pl > 0.0 || tot {
                    ws.write_number_with_format(r, c, pl, nf).map_err(e)?;
                    ws.write_number_with_format(r, c + 1, ea, nf).map_err(e)?;
                    ws.write_number_with_format(r, c + 2, if pl > 0.0 { ea / pl } else { 0.0 }, pf).map_err(e)?;
                } else { for j in 0..3 { ws.write_blank(r, c + j, nf).map_err(e)?; } }
            }
        }
        ws.set_freeze_panes(h2 + 1, 1).map_err(e)?;
    }

    // Each period length: totals, cumulative and people, then the planned hours of each discipline.
    for (name, m) in sheets {
        let ws = wb.add_worksheet();
        ws.set_name(name).map_err(e)?;
        ws.write_string_with_format(0, 0, format!("{title} – Man-hours ({})", name.to_lowercase()), &title_f).map_err(e)?;
        ws.write_string_with_format(1, 0, &note, &note_f).map_err(e)?;
        ws.write_string_with_format(2, 0, "People = hours ÷ one person's hours in the period.", &note_f).map_err(e)?;
        let hr = 4u32;
        let mut head: Vec<String> = ["Period ending", "Planned h", "Earned h", "Planned cum. h", "Earned cum. h", "Planned people", "Earned people"].iter().map(|x| x.to_string()).collect();
        head.extend(m.disciplines.iter().map(|d| format!("{d} (planned h)")));
        for (j, h) in head.iter().enumerate() { ws.write_string_with_format(hr, j as u16, h, &head_f).map_err(e)?; ws.set_column_width(j as u16, if j == 0 { 13.0 } else { 12.5 }).map_err(e)?; }
        ws.set_row_height(hr, 45).map_err(e)?;
        let Some(t) = find(m, "", "") else { continue };
        let nb = m.buckets.len();
        let last = (0..nb).rev().find(|&j| t.earned[j].is_some());
        for j in 0..nb {
            let r = hr + 1 + j as u32;
            let end = m.buckets.get(j + 1).copied().map_or_else(|| m.buckets[j] + if m.unit == "month" { 30 } else { 6 }, |x| x - 1);
            ws.write_number_with_format(r, 0, serial(end), &day_f).map_err(e)?;
            ws.write_number_with_format(r, 1, t.planned[j], &num).map_err(e)?;
            ws.write_number_with_format(r, 3, t.planned_cum[j], &num).map_err(e)?;
            ws.write_number_with_format(r, 5, t.planned[j] / m.person[j].max(1e-9), &one).map_err(e)?;
            match (t.earned[j], t.earned_cum[j]) {
                (Some(a), Some(c)) if last.is_some_and(|l| j <= l) => {
                    ws.write_number_with_format(r, 2, a, &num).map_err(e)?;
                    ws.write_number_with_format(r, 4, c, &num).map_err(e)?;
                    ws.write_number_with_format(r, 6, a / m.person[j].max(1e-9), &one).map_err(e)?;
                }
                _ => { for c in [2, 4, 6] { ws.write_blank(r, c, &num).map_err(e)?; } }
            }
            for (k, d) in m.disciplines.iter().enumerate() {
                ws.write_number_with_format(r, 7 + k as u16, find(m, "", d).map_or(0.0, |x| x.planned[j]), &num).map_err(e)?;
            }
        }
        ws.set_freeze_panes(hr + 1, 1).map_err(e)?;
        if nb == 0 { continue }
        let (a, b) = (hr + 1, hr + nb as u32);
        let cats = (name.as_str(), a, 0u16, b, 0u16);
        let mut font = ChartFont::new(); font.set_name("Calibri").set_size(9);
        let mut bold = font.clone(); bold.set_bold();
        let mut col = Chart::new(ChartType::ColumnStacked);
        for (k, _) in m.disciplines.iter().enumerate() {
            let c = 7 + k as u16;
            col.add_series().set_categories(cats).set_values((name.as_str(), a, c, b, c)).set_name((name.as_str(), hr, c)).set_format(ChartFormat::new().set_solid_fill(ChartSolidFill::new().set_color(PALETTE[k % PALETTE.len()]))).set_gap(40);
        }
        let mut lin = Chart::new(ChartType::Line);
        for (c, color) in [(3u16, 0x1F3864u32), (4, 0x2E8B3E)] {
            let mut line = ChartLine::new(); line.set_color(color).set_width(2.25);
            lin.add_series().set_categories(cats).set_values((name.as_str(), a, c, b, c)).set_name((name.as_str(), hr, c)).set_format(ChartFormat::new().set_line(&line)).set_secondary_axis(true);
        }
        col.combine(&lin);
        let mut tf = ChartFont::new(); tf.set_name("Calibri").set_size(14).set_bold().set_color(0x1F3864);
        col.title().set_name(&format!("{title} – Planned man-hours by discipline")).set_font(&tf);
        col.legend().set_position(ChartLegendPosition::Bottom).set_font(&font);
        col.x_axis().set_num_format(if m.unit == "month" { "mmm-yy" } else { "dd-mmm-yy" }).set_font(&font).set_text_axis(true);
        col.y_axis().set_name(if m.unit == "month" { "Hours per month" } else { "Hours per week" }).set_num_format("#,##0").set_font(&font).set_name_font(&bold).set_min(0);
        col.y2_axis().set_name("Cumulative hours").set_num_format("#,##0").set_font(&font).set_name_font(&bold).set_min(0);
        col.set_width(1100).set_height(520);
        ws.insert_chart(1, 8 + m.disciplines.len() as u16, &col).map_err(e)?;
    }

    // By package: planned and earned per period of the first sheet's length.
    {
        let ws = wb.add_worksheet();
        ws.set_name("By package").map_err(e)?;
        ws.write_string_with_format(0, 0, format!("{title} – Man-hours by package ({})", sheets[0].0.to_lowercase()), &title_f).map_err(e)?;
        let hr = 2u32;
        ws.merge_range(hr, 0, hr + 1, 0, "Period ending", &head_f).map_err(e)?;
        ws.set_column_width(0, 13).map_err(e)?;
        let cols: Vec<(&str, &str)> = m0.keys.iter().zip(&m0.packages).map(|(k, p)| (k.as_str(), p.as_str())).chain([("", "Total")]).collect();
        for (k, &(_, p)) in cols.iter().enumerate() {
            let c = 1 + 2 * k as u16;
            ws.merge_range(hr, c, hr, c + 1, p, &head_f).map_err(e)?;
            ws.write_string_with_format(hr + 1, c, "Planned h", &head_f).map_err(e)?;
            ws.write_string_with_format(hr + 1, c + 1, "Earned h", &head_f).map_err(e)?;
            ws.set_column_width(c, 11).map_err(e)?; ws.set_column_width(c + 1, 11).map_err(e)?;
        }
        ws.set_row_height(hr, 30).map_err(e)?;
        let rows: Vec<Option<MhRow>> = cols.iter().map(|&(key, _)| find(m0, key, "")).collect();
        for j in 0..m0.buckets.len() {
            let r = hr + 2 + j as u32;
            let end = m0.buckets.get(j + 1).copied().map_or_else(|| m0.buckets[j] + if m0.unit == "month" { 30 } else { 6 }, |x| x - 1);
            ws.write_number_with_format(r, 0, serial(end), &day_f).map_err(e)?;
            for (k, row) in rows.iter().enumerate() {
                let c = 1 + 2 * k as u16;
                let (pl, ea) = row.as_ref().map_or((0.0, None), |x| (x.planned[j], x.earned[j]));
                ws.write_number_with_format(r, c, pl, &num).map_err(e)?;
                match ea { Some(v) => ws.write_number_with_format(r, c + 1, v, &num).map_err(e)?, None => ws.write_blank(r, c + 1, &num).map_err(e)? };
            }
        }
        ws.set_freeze_panes(hr + 2, 1).map_err(e)?;
    }

    // Detail: one row per package, discipline and period.
    {
        let ws = wb.add_worksheet();
        ws.set_name("Detail").map_err(e)?;
        for (j, h) in ["Package", "Discipline", "Period start", "Planned h", "Earned h"].iter().enumerate() { ws.write_string_with_format(0, j as u16, *h, &head_f).map_err(e)?; }
        for (j, w) in [34.0, 30.0, 13.0, 12.0, 12.0].iter().enumerate() { ws.set_column_width(j as u16, *w).map_err(e)?; }
        let mut r = 1u32;
        for row in m0.rows.iter().filter(|x| !x.key.is_empty() && !x.discipline.is_empty()) {
            for j in 0..m0.buckets.len() {
                if row.planned[j] == 0.0 && row.earned[j].unwrap_or(0.0) == 0.0 { continue }
                ws.write_string_with_format(r, 0, &row.package, &txt).map_err(e)?;
                ws.write_string_with_format(r, 1, &row.discipline, &txt).map_err(e)?;
                ws.write_number_with_format(r, 2, serial(m0.buckets[j]), &day_f).map_err(e)?;
                ws.write_number_with_format(r, 3, row.planned[j], &one).map_err(e)?;
                match row.earned[j] { Some(v) => ws.write_number_with_format(r, 4, v, &one).map_err(e)?, None => ws.write_blank(r, 4, &one).map_err(e)? };
                r += 1;
            }
        }
        ws.autofilter(0, 0, r.saturating_sub(1).max(1), 4).map_err(e)?;
        ws.set_freeze_panes(1, 0).map_err(e)?;
    }
    wb.save(path).map_err(e)
}
