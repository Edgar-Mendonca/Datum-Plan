//! Narrative boxes: the user's own words in a pack, kept per reporting period (`Pack.narr`, keyed by
//! the box and the period's last day), so last month's text stays with last month. Only
//! `Op::Narrative` writes them (one Undo step). An assistant drafts a box through the AI Link: it
//! reads `context` (the period's figures, result, milestones, protected dates, changes and revisions)
//! and writes with `draft_narrative`, marked as a draft the user reviews; `request` is the same
//! context as a ready request to paste into any assistant. Datum Plan never calls an AI itself.
use super::*;
use serde_json::{json, Value};

/// Characters a box's text may hold, and the texts a pack keeps (all boxes, all periods).
pub const MAX_NARR: usize = 8000;
const MAX_ENTRIES: usize = 2000;

/// Gives each narrative box a key, unique in the pack ("n1", "n2"… for boxes without one).
pub(super) fn keys(k: &mut Pack) {
    let mut seen = std::collections::HashSet::new();
    for i in 0..k.items.len() {
        if k.items[i].kind != "narrative" { continue }
        let mut key = k.items[i].key.trim().to_string();
        if key.is_empty() || seen.contains(&key) {
            let mut n = 1;
            while seen.contains(&format!("n{n}")) || k.items.iter().any(|x| x.key == format!("n{n}")) { n += 1 }
            key = format!("n{n}");
        }
        seen.insert(key.clone());
        k.items[i].key = key;
    }
}

/// A box's title: its own, else its topic's.
pub fn title(it: &Item) -> String {
    if !it.title.trim().is_empty() { return it.title.trim().into() }
    TOPICS.iter().find(|t| t.0 == it.src).map_or("Commentary", |t| t.1).into() // i18n
}

/// The period a box's text belongs to: the last day of the reporting period (the box's weeks or
/// months, else the plan's) that holds the status date.
pub fn period(c: &Calc, it: &Item) -> NaiveDate {
    let s = c.progress_date();
    crate::period::next_end(c.p, s.pred_opt().unwrap_or(s), unit(c, it))
}

/// The text of box `key` for `period`, and the latest earlier text (to copy into a new period).
pub fn text_of<'a>(k: &'a Pack, key: &str, period: NaiveDate) -> Option<&'a Narr> { k.narr.iter().find(|n| n.key == key && n.period == Some(period)) }
pub fn earlier<'a>(k: &'a Pack, key: &str, period: NaiveDate) -> Option<&'a Narr> {
    k.narr.iter().filter(|n| n.key == key && n.period.is_some_and(|d| d < period) && !n.text.trim().is_empty()).max_by_key(|n| n.period)
}

/// What the window shows with a narrative box's slide (item `item`): the box, its period, whether its text is a draft,
/// and the earlier period it can copy from.
#[derive(Serialize, Debug, Default, Clone)]
pub struct NarrBox { pub item: usize, pub key: String, pub topic: String, pub hint: String, pub period: Option<NaiveDate>, pub label: String, pub draft: bool, pub prev: Option<NaiveDate>, pub prev_label: String }

/// The slide of narrative box `n` of pack `k`: its text for the period (empty when nothing is written).
pub(super) fn slides(c: &Calc, k: &Pack, n: usize, notes: &mut Vec<String>, boxes: &mut Vec<NarrBox>) -> Vec<Slide> {
    let it = &k.items[n];
    let per = period(c, it);
    let t = title(it);
    let x = text_of(k, &it.key, per);
    let paras: Vec<String> = x.map_or(vec![], |x| x.text.lines().map(|l| l.trim_end().to_string()).collect());
    if paras.iter().all(|p| p.trim().is_empty()) { notes.push(format!("{t}: nothing written for the period ending {}.", dn(c, per))) } // i18n
    else if x.is_some_and(|x| x.draft) { notes.push(format!("{t}: the assistant's draft is not reviewed yet.")) } // i18n
    let prev = earlier(k, &it.key, per).and_then(|p| p.period);
    let b = NarrBox { item: n, key: it.key.clone(), topic: it.src.clone(), hint: it.text.clone(), period: Some(per), label: dn(c, per), draft: x.is_some_and(|x| x.draft), prev, prev_label: od(c, prev) };
    boxes.push(b);
    vec![Slide { item: n, kind: "narrative".into(), title: t, sub: String::new(), blocks: vec![Block::Text { paras }] }]
}

/// Writes (or with empty text, clears) the text of box `key` of pack `pack` for `period`; `draft`
/// marks an assistant's text the user has not reviewed (behind `Op::Narrative`).
pub fn write(p: &mut Project, pack: &str, key: &str, period: NaiveDate, text: &str, draft: bool) -> Result<(), String> {
    let k = p.packs.iter_mut().find(|x| same(&x.name, pack)).ok_or("That report pack no longer exists.")?;
    if !k.items.iter().any(|i| i.kind == "narrative" && i.key == key) { return Err("That narrative box is not in the report pack: save the pack first.".into()) }
    let text = text.trim_end();
    if text.chars().count() > MAX_NARR { return Err(format!("A narrative box holds at most {MAX_NARR} characters.")) }
    k.narr.retain(|n| !(n.key == key && n.period == Some(period)));
    if !text.trim().is_empty() {
        if k.narr.len() >= MAX_ENTRIES { return Err("The report pack keeps too many texts: remove boxes or periods you no longer need.".into()) }
        k.narr.push(Narr { key: key.into(), period: Some(period), text: text.into(), draft });
        k.narr.sort_by(|a, b| a.key.cmp(&b.key).then(a.period.cmp(&b.period)));
    }
    Ok(())
}

/// The pack and the box (by key or title) an assistant names.
pub fn find<'a>(p: &'a Project, pack: &str, b: &str) -> Result<(&'a Pack, usize), String> {
    let k = p.packs.iter().find(|x| same(&x.name, pack)).ok_or_else(|| format!("The plan has no report pack called {pack}."))?;
    let n = k.items.iter().position(|i| i.kind == "narrative" && i.key == b)
        .or_else(|| k.items.iter().position(|i| i.kind == "narrative" && same(&title(i), b)))
        .or_else(|| (b.trim().is_empty() && k.items.iter().filter(|i| i.kind == "narrative").count() == 1).then(|| k.items.iter().position(|i| i.kind == "narrative")).flatten())
        .ok_or_else(|| format!("The report pack {} has no narrative box {b}.", k.name))?;
    Ok((k, n))
}

/// Every narrative box of the plan's packs, with its period and whether it has text.
pub fn list(c: &Calc) -> Value {
    json!(c.p.packs.iter().flat_map(|k| k.items.iter().filter(|i| i.kind == "narrative").map(move |i| (k, i))).map(|(k, i)| {
        let per = period(c, i);
        let x = text_of(k, &i.key, per);
        json!({ "pack": k.name, "box": i.key, "title": title(i), "topic": i.src, "period_end": per.to_string(), "written": x.is_some(), "draft": x.is_some_and(|x| x.draft) })
    }).collect::<Vec<_>>())
}

/// What an assistant reads to draft box `n` of pack `k`: the box, its period and the period's facts,
/// every value from the engine's own reports.
pub fn context(c: &Calc, k: &Pack, n: usize) -> Value {
    let it = &k.items[n];
    let per = period(c, it);
    let u = unit(c, it);
    let figs = figures(c, &Item::default());
    let (items, paras) = match (&figs[0], &figs[1]) { (Block::Figures { items }, Block::Text { paras }) => (items.clone(), paras.clone()), _ => (vec![], vec![]) };
    let r = crate::report::period_report(c, u, None);
    let rows = |l: &[crate::report::PRow]| l.iter().take(15).map(|x| json!({ "id": x.code, "task": x.name, "finish": x.finish, "pct": x.pct })).collect::<Vec<_>>();
    let m = crate::milestones::list(c, 0, 14);
    let snap = c.p.snapshots.iter().filter(|s| s.date.is_some()).max_by_key(|s| s.date);
    let rec = crate::record::record(snap.map_or(crate::record::Was::Baseline(0), crate::record::Was::Period), c);
    let mut risks: Vec<&crate::model::Risk> = c.p.risks.iter().filter(|r| r.status != "Closed").collect();
    risks.sort_by_key(|r| std::cmp::Reverse(r.prob as u32 * r.impact as u32));
    let la = crate::progress::lookahead(c, 3);
    let now = text_of(k, &it.key, per);
    json!({
        "project": c.p.name, "pack": k.name, "box": { "key": it.key, "title": title(it), "topic": it.src, "what_to_write": it.text },
        "period": { "unit": u, "end": per.to_string(), "status_date": dn(c, c.progress_date()), "from": dd(c, r.from), "to": dd(c, r.to) },
        "text_now": now.map_or("", |x| x.text.as_str()), "text_now_is_draft": now.is_some_and(|x| x.draft),
        "previous_period_text": earlier(k, &it.key, per).map(|x| json!({ "period_end": x.period.map(|d| d.to_string()), "text": x.text })),
        "key_figures": items.iter().map(|f| json!({ "label": f.label, "value": f.value, "note": f.note, "status": f.st })).collect::<Vec<_>>(), "facts": paras,
        "period_result": { "actual_pct": r.actual, "actual_pct_before": r.actual_prev, "planned_pct": r.planned, "planned_pct_before": r.planned_prev, "forecast_finish": r.finish, "finish_against_baseline": r.finish_var,
            "late_tasks": r.late, "critical_tasks": r.critical, "completed": rows(&r.completed), "slipped": rows(&r.slipped), "started": rows(&r.started) },
        "milestones": m.rows.iter().take(25).map(|x| json!({ "id": x.code, "milestone": x.name, "forecast": od(c, x.actual.or(x.forecast)), "done": x.actual.is_some(), "baseline": od(c, x.baselines.iter().find(|b| b.0 == 0).map(|b| b.1)), "variance_days": x.var, "status": x.status })).collect::<Vec<_>>(),
        "protected_date_warnings": crate::protect::warnings(c).iter().map(|w| json!({ "task": w.name, "protected_date": dn(c, w.date), "forecast": dn(c, w.forecast), "days_over": w.days, "driven_by": w.by })).collect::<Vec<_>>(),
        "change_record": { "since": snap.map_or("the baseline".to_string(), |s| if s.label.is_empty() { od(c, s.date) } else { s.label.clone() }), "finish_was": rec.finish[0], "finish_now": rec.finish[1], "finish_change": rec.finish_var,
            "changes": rec.items.iter().take(25).map(|e| json!({ "change": e.kind, "id": e.id, "task": e.name, "was": e.was, "now": e.now, "days": e.days, "critical": e.crit })).collect::<Vec<_>>(), "more": rec.items.len().saturating_sub(25) },
        "accepted_revisions": c.p.revisions.log.iter().rev().take(3).map(|a| json!({ "date": od(c, a.date), "source": a.source, "taken": a.taken, "left": a.left })).collect::<Vec<_>>(),
        "open_risks": risks.iter().take(5).map(|r| json!({ "risk": r.name, "score": r.prob as u32 * r.impact as u32, "owner": r.owner, "response": r.response })).collect::<Vec<_>>(),
        "lookahead": { "from": dd(c, la.from), "to": dd(c, la.to), "tasks": la.rows.iter().take(20).map(|x| json!({ "id": x.code, "task": x.name, "start": dd(c, x.es / DAY), "critical": x.crit, "overdue_days": x.overdue })).collect::<Vec<_>>() },
        "how_to_write": HOW,
    })
}

const HOW: &str = "Write the box's text for this period in plain words for a project report: short paragraphs, a line starting with \"- \" is a bullet. About 80 to 200 words. Use only the facts given, the plan's own dates and figures; do not invent causes, names or numbers. Write in the language of the box's title. Then save it with draft_narrative (it is kept as a draft the user reviews).";

/// A ready request for any assistant: the box, what to write and the period's facts as text. With
/// the AI Link on (`linked`), a short request that names the tools instead.
pub fn request(c: &Calc, k: &Pack, n: usize, linked: bool) -> String {
    let it = &k.items[n];
    let per = period(c, it);
    if linked {
        return format!("In Datum Plan, draft the narrative box “{}” of the report pack “{}” for the period ending {}: read narrative_context (pack “{}”, box “{}”), then write the text with draft_narrative.", title(it), k.name, per, k.name, it.key);
    }
    let v = context(c, k, n);
    let mut o = format!("Please write the “{}” section of the report “{}” for the project “{}”, for the period ending {}.\n", title(it), k.name, c.p.name, dn(c, per));
    if !it.text.trim().is_empty() { o += &format!("What it should say: {}\n", it.text.trim()) }
    o += &HOW.replace(" Then save it with draft_narrative (it is kept as a draft the user reviews).", " Answer with the text only.");
    o += "\n\nKey figures:\n";
    for f in v["key_figures"].as_array().into_iter().flatten() { o += &format!("- {}: {}{}\n", f["label"].as_str().unwrap_or(""), f["value"].as_str().unwrap_or(""), f["note"].as_str().filter(|x| !x.is_empty()).map(|x| format!(" ({x})")).unwrap_or_default()) }
    for f in v["facts"].as_array().into_iter().flatten() { o += &format!("- {}\n", f.as_str().unwrap_or("")) }
    let pr = &v["period_result"];
    o += &format!("\nThis period ({} to {}): {:.1}% complete (planned {:.1}%), before {:.1}% (planned {:.1}%). Forecast finish {}{}. {} late tasks, {} critical.\n",
        v["period"]["from"].as_str().unwrap_or(""), v["period"]["to"].as_str().unwrap_or(""), pr["actual_pct"].as_f64().unwrap_or(0.0), pr["planned_pct"].as_f64().unwrap_or(0.0), pr["actual_pct_before"].as_f64().unwrap_or(0.0), pr["planned_pct_before"].as_f64().unwrap_or(0.0),
        pr["forecast_finish"].as_str().unwrap_or(""), pr["finish_against_baseline"].as_str().filter(|x| !x.is_empty()).map(|x| format!(" ({x} against the baseline)")).unwrap_or_default(), pr["late_tasks"], pr["critical_tasks"]);
    for (key, what) in [("completed", "Completed"), ("slipped", "Slipped"), ("started", "Started")] {
        let l = pr[key].as_array().cloned().unwrap_or_default();
        if !l.is_empty() { o += &format!("{what}: {}.\n", l.iter().map(|x| format!("{} {} ({}%)", x["id"].as_str().unwrap_or(""), x["task"].as_str().unwrap_or(""), x["pct"])).collect::<Vec<_>>().join("; ")) }
    }
    let ms = v["milestones"].as_array().cloned().unwrap_or_default();
    if !ms.is_empty() {
        o += "\nMilestones (forecast, baseline, variance in days, status):\n";
        for m in &ms { o += &format!("- {}: {}, {}, {}, {}\n", m["milestone"].as_str().unwrap_or(""), m["forecast"].as_str().unwrap_or(""), m["baseline"].as_str().unwrap_or(""), m["variance_days"], m["status"].as_str().unwrap_or("")) }
    }
    for w in v["protected_date_warnings"].as_array().into_iter().flatten() {
        o += &format!("Warning: {} forecast {}, {} days after its protected date {}, driven by {}.\n", w["task"].as_str().unwrap_or(""), w["forecast"].as_str().unwrap_or(""), w["days_over"], w["protected_date"].as_str().unwrap_or(""), w["driven_by"].as_str().unwrap_or(""))
    }
    let cr = &v["change_record"];
    o += &format!("\nChanges since {}: finish {} → {} ({}).\n", cr["since"].as_str().unwrap_or(""), cr["finish_was"].as_str().unwrap_or(""), cr["finish_now"].as_str().unwrap_or(""), cr["finish_change"].as_str().unwrap_or(""));
    for x in cr["changes"].as_array().into_iter().flatten() { o += &format!("- {} {} {}: {} → {}\n", x["change"].as_str().unwrap_or(""), x["id"].as_str().unwrap_or(""), x["task"].as_str().unwrap_or(""), x["was"].as_str().unwrap_or(""), x["now"].as_str().unwrap_or("")) }
    for a in v["accepted_revisions"].as_array().into_iter().flatten() { o += &format!("Revision accepted {} from {}: {} changes taken, {} left.\n", a["date"].as_str().unwrap_or(""), a["source"].as_str().unwrap_or(""), a["taken"], a["left"]) }
    let rs = v["open_risks"].as_array().cloned().unwrap_or_default();
    if !rs.is_empty() { o += "\nTop open risks:\n"; for r in &rs { o += &format!("- {} (score {}, {}): {}\n", r["risk"].as_str().unwrap_or(""), r["score"], r["owner"].as_str().unwrap_or(""), r["response"].as_str().unwrap_or("")) } }
    let la = v["lookahead"]["tasks"].as_array().cloned().unwrap_or_default();
    if !la.is_empty() { o += &format!("\nWork in the next weeks ({} to {}): {}.\n", v["lookahead"]["from"].as_str().unwrap_or(""), v["lookahead"]["to"].as_str().unwrap_or(""), la.iter().map(|x| format!("{} {}{}", x["id"].as_str().unwrap_or(""), x["task"].as_str().unwrap_or(""), if x["critical"].as_bool() == Some(true) { " (critical)" } else { "" })).collect::<Vec<_>>().join("; ")) }
    if let Some(p) = v["previous_period_text"]["text"].as_str() { o += &format!("\nLast period's text, for reference:\n{p}\n") }
    o
}
