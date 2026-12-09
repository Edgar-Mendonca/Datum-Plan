//! The HSE module as a workbook: a Summary (the key figures and the pyramid, with a bar chart) and the
//! Monthly log (man-hours and the six levels per month, with a chart of incidents and man-hours).
use crate::hse::HseOut;
use std::path::Path;

const COLS: [u32; 6] = [0x7F1D1D, 0xC0392B, 0xE07B24, 0xD4A017, 0x2F6FCF, 0x2E9D57];

pub fn write(path: &Path, title: &str, h: &HseOut) -> Result<(), String> {
    use rust_xlsxwriter::{Chart, ChartFont, ChartFormat, ChartLegendPosition, ChartLine, ChartPoint, ChartSolidFill, ChartType, Format, FormatAlign, FormatBorder, Workbook};
    let e = |x: rust_xlsxwriter::XlsxError| x.to_string();
    let mut wb = Workbook::new();
    let title_f = Format::new().set_bold().set_font_size(14).set_font_color(0x1F3864);
    let note_f = Format::new().set_italic().set_font_color(0x8C8C8C);
    let head_f = Format::new().set_bold().set_font_color(0xFFFFFF).set_background_color(0x1F3864).set_text_wrap().set_align(FormatAlign::Center).set_align(FormatAlign::VerticalCenter).set_border(FormatBorder::Thin).set_border_color(0xBFBFBF);
    let thin = |f: Format| f.set_border(FormatBorder::Thin).set_border_color(0xD9D9D9);
    let num = thin(Format::new().set_num_format("#,##0"));
    let two = thin(Format::new().set_num_format("0.00"));
    let txt = thin(Format::new());
    let bold = thin(Format::new().set_bold().set_background_color(0xEAF1FB));
    let bold_n = thin(Format::new().set_bold().set_num_format("#,##0").set_background_color(0xEAF1FB));
    let mut font = ChartFont::new(); font.set_name("Calibri").set_size(9);
    let mut tf = ChartFont::new(); tf.set_name("Calibri").set_size(14).set_bold().set_color(0x1F3864);
    let base = if h.base >= 1_000_000.0 { "1,000,000" } else { "200,000" };

    // Summary: the figures, then the pyramid (top to base), total and latest month.
    {
        let ws = wb.add_worksheet();
        ws.set_name("Summary").map_err(e)?;
        ws.write_string_with_format(0, 0, format!("{title} – Health, Safety and Environment (HSE)"), &title_f).map_err(e)?;
        ws.write_string_with_format(1, 0, format!("Rates per {base} man-hours. Man-hours left empty in the log are the plan's earned man-hours."), &note_f).map_err(e)?;
        ws.set_column_width(0, 38).map_err(e)?;
        ws.set_column_width(1, 16).map_err(e)?;
        ws.set_column_width(2, 16).map_err(e)?;
        let figs: Vec<(String, f64, &Format)> = vec![
            ("Man-hours worked".into(), h.hours, &num),
            (format!("LTIFR (per {base} h)"), h.ltifr, &two),
            (format!("TRIR (per {base} h)"), h.trir, &two),
            (format!("LTIFR target (per {base} h)"), h.target_ltifr.unwrap_or(f64::NAN), &two),
            (format!("TRIR target (per {base} h)"), h.target_trir.unwrap_or(f64::NAN), &two),
            ("Safe man-hours since the last LTI".into(), h.hours_since_lti, &num),
        ];
        for (i, (l, v, f)) in figs.iter().enumerate() {
            ws.write_string_with_format(3 + i as u32, 0, l, &txt).map_err(e)?;
            if v.is_nan() { ws.write_string_with_format(3 + i as u32, 1, "No target", &txt).map_err(e)?; } else { ws.write_number_with_format(3 + i as u32, 1, *v, f).map_err(e)?; }
        }
        let r = 3 + figs.len() as u32;
        ws.write_string_with_format(r, 0, "Days without LTI", &txt).map_err(e)?;
        match h.days_since_lti { Some(d) => ws.write_number_with_format(r, 1, d as f64, &num).map_err(e)?, None => ws.write_string_with_format(r, 1, "No LTI logged", &txt).map_err(e)? };
        let hr = r + 2;
        for (j, t) in ["Level", "Total", if h.latest_month.is_empty() { "Latest month" } else { h.latest_month.as_str() }].iter().enumerate() { ws.write_string_with_format(hr, j as u16, *t, &head_f).map_err(e)?; }
        for (k, l) in h.levels.iter().enumerate() {
            let rr = hr + 1 + k as u32;
            ws.write_string_with_format(rr, 0, l, &txt).map_err(e)?;
            ws.write_number_with_format(rr, 1, h.totals[k] as f64, &num).map_err(e)?;
            ws.write_number_with_format(rr, 2, h.latest[k] as f64, &num).map_err(e)?;
        }
        let tr = hr + 7;
        ws.write_string_with_format(tr, 0, "Total", &bold).map_err(e)?;
        ws.write_number_with_format(tr, 1, h.totals.iter().sum::<u32>() as f64, &bold_n).map_err(e)?;
        ws.write_number_with_format(tr, 2, h.latest.iter().sum::<u32>() as f64, &bold_n).map_err(e)?;
        let mut ch = Chart::new(ChartType::Bar);
        let s = ch.add_series();
        s.set_categories(("Summary", hr + 1, 0, hr + 6, 0)).set_values(("Summary", hr + 1, 1, hr + 6, 1)).set_name("Total").set_gap(30);
        // Each level in its own colour, dark red at the top to green at the base.
        let pts: Vec<ChartPoint> = COLS.iter().map(|c| ChartPoint::new().set_format(ChartFormat::new().set_solid_fill(ChartSolidFill::new().set_color(*c)))).collect();
        s.set_points(&pts);
        ch.title().set_name("HSE pyramid").set_font(&tf);
        ch.legend().set_hidden();
        ch.x_axis().set_font(&font);
        ch.y_axis().set_font(&font).set_reverse();
        ch.set_width(620).set_height(360);
        ws.insert_chart(1, 4, &ch).map_err(e)?;
    }

    // The monthly log.
    {
        let ws = wb.add_worksheet();
        ws.set_name("Monthly log").map_err(e)?;
        let mut head = vec!["Month".to_string(), "Man-hours".into(), "From the plan".into()];
        head.extend(h.levels.iter().cloned());
        head.extend(["Recordable".to_string(), "Cumulative man-hours".into(), format!("LTIFR, 12 months (per {base} h)"), format!("TRIR, 12 months (per {base} h)"), "Note".into()]);
        for (j, t) in head.iter().enumerate() { ws.write_string_with_format(0, j as u16, t, &head_f).map_err(e)?; ws.set_column_width(j as u16, if j == 0 { 10.0 } else { 13.0 }).map_err(e)?; }
        ws.set_row_height(0, 45).map_err(e)?;
        for (i, r) in h.rows.iter().enumerate() {
            let rr = 1 + i as u32;
            ws.write_string_with_format(rr, 0, &r.month, &txt).map_err(e)?;
            ws.write_number_with_format(rr, 1, r.hours, &num).map_err(e)?;
            ws.write_string_with_format(rr, 2, if r.from_plan { "Yes" } else { "" }, &txt).map_err(e)?;
            for (k, c) in r.counts.iter().enumerate() { ws.write_number_with_format(rr, 3 + k as u16, *c as f64, &num).map_err(e)?; }
            ws.write_number_with_format(rr, 9, r.recordable as f64, &num).map_err(e)?;
            ws.write_number_with_format(rr, 10, r.cum_hours, &num).map_err(e)?;
            ws.write_number_with_format(rr, 11, r.ltifr12, &two).map_err(e)?;
            ws.write_number_with_format(rr, 12, r.trir12, &two).map_err(e)?;
            if let Some(d) = r.to_date { ws.write_string_with_format(rr, 13, format!("To {}", d.format("%d-%b-%y")), &txt).map_err(e)?; }
        }
        ws.set_freeze_panes(1, 1).map_err(e)?;
        if !h.rows.is_empty() {
            let (a, b) = (1u32, h.rows.len() as u32);
            let cats = ("Monthly log", a, 0u16, b, 0u16);
            let mut col = Chart::new(ChartType::ColumnStacked);
            for k in 0..6u16 {
                col.add_series().set_categories(cats).set_values(("Monthly log", a, 3 + k, b, 3 + k)).set_name(("Monthly log", 0, 3 + k)).set_format(ChartFormat::new().set_solid_fill(ChartSolidFill::new().set_color(COLS[k as usize]))).set_gap(50);
            }
            let mut lin = Chart::new(ChartType::Line);
            let mut line = ChartLine::new(); line.set_color(0x1F3864).set_width(2.0);
            lin.add_series().set_categories(cats).set_values(("Monthly log", a, 1, b, 1)).set_name(("Monthly log", 0, 1)).set_format(ChartFormat::new().set_line(&line)).set_secondary_axis(true);
            col.combine(&lin);
            col.title().set_name("Incidents and man-hours per month").set_font(&tf);
            col.legend().set_position(ChartLegendPosition::Bottom).set_font(&font);
            col.x_axis().set_font(&font);
            col.y_axis().set_name("Count").set_font(&font).set_min(0);
            col.y2_axis().set_name("Man-hours").set_num_format("#,##0").set_font(&font).set_min(0);
            col.set_width(980).set_height(460);
            ws.insert_chart(b + 3, 0, &col).map_err(e)?;
        }
    }
    // By package: a master's own log and each subplan's.
    if !h.packages.is_empty() {
        let ws = wb.add_worksheet();
        ws.set_name("By package").map_err(e)?;
        let mut head = vec!["Plan".to_string(), "Man-hours".into()];
        head.extend(h.levels.iter().cloned());
        head.push("Recordable".into());
        for (j, t) in head.iter().enumerate() { ws.write_string_with_format(0, j as u16, t, &head_f).map_err(e)?; ws.set_column_width(j as u16, if j == 0 { 36.0 } else { 13.0 }).map_err(e)?; }
        ws.set_row_height(0, 45).map_err(e)?;
        for (i, p) in h.packages.iter().enumerate() {
            let rr = 1 + i as u32;
            ws.write_string_with_format(rr, 0, &p.name, &txt).map_err(e)?;
            ws.write_number_with_format(rr, 1, p.hours, &num).map_err(e)?;
            for (k, c) in p.counts.iter().enumerate() { ws.write_number_with_format(rr, 2 + k as u16, *c as f64, &num).map_err(e)?; }
            ws.write_number_with_format(rr, 8, p.recordable as f64, &num).map_err(e)?;
        }
    }
    wb.save(path).map_err(e)
}
