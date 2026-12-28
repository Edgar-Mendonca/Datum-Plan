//! The views library: layouts, tables, filters, groups and bar styles kept on the computer, outside any
//! plan, for every plan. The shell keeps the user's own library in one file and reads a shared team
//! folder (read-only); this module is the pure part: the items and their content hash, saving from a
//! plan (a layout with the table, filter and group it uses), using in a plan (`Op::LibraryUse`: name
//! clashes replaced, kept both or skipped; fields the plan lacks listed and left out), the status of
//! each item against a plan, the defaults for new plans, and export and import.
//!
//! A plan copy is an ordinary layout, table, filter, group or bar style; `Project.library` remembers
//! which library item each copy came from (its id and content hash then).
use crate::layouts::{self, Layout};
use crate::model::Project;
use crate::query::Filter;
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// The kinds of item, as stored.
pub const KINDS: [&str; 5] = ["layout", "table", "filter", "group", "bars"];
/// The kinds' names in the window and the CLI.
pub const KIND_NAMES: [&str; 5] = ["Layout", "Table", "Filter", "Group", "Bar style"]; // i18n
/// The export file's extension.
pub const EXT: &str = "dviews";
pub const FORMAT: u32 = 1;
const TAG: &str = "datum-views";
/// Items a library keeps at most, and the longest name.
pub const MAX_ITEMS: usize = 2000;
const MAX_NAME: usize = 60;

pub fn kind_name(k: &str) -> &'static str { KINDS.iter().position(|x| *x == k).map_or("View", |i| KIND_NAMES[i]) }

/// A custom field or activity code an item names, with its name where it was saved.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Need { pub key: String, pub name: String }

/// One library item. `body` is its content without its name, in the plan's own form: a layout as
/// `layouts::Layout`, a table `{cols}`, a filter as `query::Filter`, a group `{fields}`, a bar style
/// `{gantt, text}` (the Gantt style and the text styles).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: String,
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    pub body: Value,
    /// The custom fields (with a definition where saved) and activity codes it names.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<Need>,
    /// A layout: the ids of the table, filter and group items saved with it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uses: Vec<String>,
    pub saved: Option<NaiveDateTime>,
    /// The content hash, worked out again whenever a library is read (never trusted from a file).
    pub hash: String,
    /// From the shared team folder (read-only); set by the shell, never stored.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shared: bool,
}

/// The user's library file (and an export file, without `defaults`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub format: u32,
    pub kind: String,
    pub items: Vec<Item>,
    /// Items (own or shared) every new plan gets.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub defaults: Vec<String>,
}

/// In a plan: the library item a copy came from, and the item's hash when it was copied.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Origin { pub kind: String, pub name: String, pub id: String, pub hash: String }

/// What to do when the name is taken by something different.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Clash { #[default] Ask, Replace, Both, Skip }

/// An item named in a report: kind and name, and the new name when it was kept as a second copy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ref {
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub to: String,
}
fn r(kind: &str, name: &str) -> Ref { Ref { kind: kind.into(), name: name.into(), to: String::new() } }

/// A field an item names that the plan lacks: left out of the copy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Missing { pub kind: String, pub item: String, pub key: String, pub name: String }

/// What saving to or using from the library did (or, with `clashes`, would ask about first).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Done {
    pub added: Vec<Ref>,
    pub replaced: Vec<Ref>,
    /// Kept both: the second copy under a new name (`to`).
    pub renamed: Vec<Ref>,
    /// Already the same: nothing to do but remember where it came from.
    pub same: Vec<Ref>,
    pub skipped: Vec<Ref>,
    /// A table, filter or group a layout brought along that the plan has its own of (the plan's kept).
    pub kept: Vec<Ref>,
    /// Names taken by something different: the window asks Replace, Keep both or Skip.
    pub clashes: Vec<Ref>,
    pub missing: Vec<Missing>,
    pub notes: Vec<String>,
}

// ---------- content and hash ----------

/// JSON with every object's keys sorted, so the same content always reads the same.
fn canon(v: &Value, out: &mut String) {
    match v {
        Value::Object(m) => {
            let mut ks: Vec<&String> = m.keys().collect();
            ks.sort();
            out.push('{');
            for (i, k) in ks.into_iter().enumerate() {
                if i > 0 { out.push(',') }
                out.push_str(&Value::String(k.clone()).to_string());
                out.push(':');
                canon(&m[k], out);
            }
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 { out.push(',') }
                canon(x, out);
            }
            out.push(']');
        }
        v => out.push_str(&v.to_string()),
    }
}

fn fnv(s: &str) -> u64 { s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)) }

/// The content hash of a kind and body (16 hex digits): the name is not part of it.
pub fn hash(kind: &str, body: &Value) -> String {
    let mut s = format!("{kind}\n");
    canon(body, &mut s);
    format!("{:016x}", fnv(&s))
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Table { cols: Vec<(String, i32)> }
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Group { name: String, fields: Vec<String> }

fn without_name(mut v: Value) -> Value { if let Some(m) = v.as_object_mut() { m.remove("name"); } v }
fn bad(kind: &str) -> String { format!("That {} is not one Datum Plan can read.", kind_name(kind).to_lowercase()) } // i18n

/// The body in its one normal form (through the plan's own types), or why it cannot be one.
pub fn norm(kind: &str, body: &Value) -> Result<Value, String> {
    let e = |_| bad(kind);
    let v = match kind {
        "layout" => {
            let mut l: Layout = serde_json::from_value(body.clone()).map_err(e)?;
            if l.filter.rules.is_empty() { l.filter.name = "All Tasks".into() } // as `layouts::put` keeps it
            layouts::check(&Layout { name: "x".into(), ..l.clone() })?;
            without_name(serde_json::to_value(l).map_err(|e| e.to_string())?)
        }
        "table" => {
            let t: Table = serde_json::from_value(body.clone()).map_err(e)?;
            if t.cols.is_empty() || t.cols.len() > 400 { return Err(bad(kind)) }
            json!({ "cols": t.cols })
        }
        "filter" => {
            let f: Filter = serde_json::from_value(body.clone()).map_err(e)?;
            if f.rules.len() > 50 { return Err(bad(kind)) }
            without_name(serde_json::to_value(f).map_err(|e| e.to_string())?)
        }
        "group" => {
            let g: Group = serde_json::from_value(body.clone()).map_err(e)?;
            if g.fields.is_empty() || g.fields.len() > 10 { return Err(bad(kind)) }
            json!({ "fields": g.fields })
        }
        "bars" => {
            let g = body.get("gantt").cloned().unwrap_or_else(|| json!({}));
            let t = body.get("text").cloned().filter(|t| !t.is_null()).unwrap_or_else(|| json!({}));
            if !g.is_object() || !t.is_object() || g.to_string().len() + t.to_string().len() > 20_000 { return Err(bad(kind)) }
            json!({ "gantt": without_name(g), "text": t })
        }
        _ => return Err(format!("{kind} is not a kind of view (layout, table, filter, group or bars).")), // i18n
    };
    Ok(v)
}

/// The field keys an item's content names (columns, filter rules, group and sort).
fn keys(kind: &str, b: &Value) -> Vec<String> {
    let first = |a: &Value| a.as_array().into_iter().flatten().filter_map(|x| x.get(0).and_then(Value::as_str).map(String::from)).collect::<Vec<_>>();
    let strs = |a: &Value| a.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>();
    let rules = |f: &Value| f["rules"].as_array().into_iter().flatten().filter_map(|x| x["field"].as_str().map(String::from)).collect::<Vec<_>>();
    let mut v = match kind {
        "layout" => [first(&b["cols"]), rules(&b["filter"]), strs(&b["group"]), first(&b["sort"])].concat(),
        "table" => first(&b["cols"]),
        "filter" => rules(b),
        "group" => strs(&b["fields"]),
        _ => vec![],
    };
    v.sort();
    v.dedup();
    v
}

/// The custom fields with a definition and the activity codes an item names, in plan `p`.
fn needs(p: &Project, kind: &str, b: &Value) -> Vec<Need> {
    keys(kind, b).into_iter().filter_map(|k| {
        if let Some(c) = k.strip_prefix("code:") { return Some(Need { name: p.codes.iter().find(|d| d.name.eq_ignore_ascii_case(c)).map_or(c, |d| d.name.as_str()).into(), key: k }) }
        let d = p.fields.iter().find(|d| Some(d.key.as_str()) == k.strip_prefix("c:"))?;
        Some(Need { name: if d.alias.is_empty() { d.key.clone() } else { d.alias.clone() }, key: k })
    }).collect()
}

/// Does plan `p` have what this field key needs?
fn has(p: &Project, key: &str, needs: &[Need]) -> bool {
    if let Some(c) = key.strip_prefix("code:") { return p.codes.iter().any(|d| d.name.eq_ignore_ascii_case(c)) }
    match key.strip_prefix("c:") {
        Some(c) => !needs.iter().any(|n| n.key == key) || p.fields.iter().any(|d| d.key == c),
        None => true,
    }
}

/// The body with the fields `p` lacks left out (and which they were).
fn strip(p: &Project, it: &Item) -> (Value, Vec<Missing>) {
    let gone: Vec<String> = keys(&it.kind, &it.body).into_iter().filter(|k| !has(p, k, &it.needs)).collect();
    if gone.is_empty() { return (it.body.clone(), vec![]) }
    let out = |k: &str| gone.iter().any(|g| g == k);
    let mut b = it.body.clone();
    let pairs = |a: &mut Value| if let Some(v) = a.as_array_mut() { v.retain(|x| !x.get(0).and_then(Value::as_str).is_some_and(out)) };
    let strs = |a: &mut Value| if let Some(v) = a.as_array_mut() { v.retain(|x| !x.as_str().is_some_and(out)) };
    let rules = |f: &mut Value| if let Some(v) = f["rules"].as_array_mut() { v.retain(|x| !x["field"].as_str().is_some_and(out)) };
    match it.kind.as_str() {
        "layout" => { pairs(&mut b["cols"]); rules(&mut b["filter"]); strs(&mut b["group"]); pairs(&mut b["sort"]) }
        "table" => pairs(&mut b["cols"]),
        "filter" => rules(&mut b),
        _ => strs(&mut b["fields"]),
    }
    let name = |k: &String| it.needs.iter().find(|n| &n.key == k).map_or_else(|| k.strip_prefix("code:").unwrap_or(k).to_string(), |n| n.name.clone());
    (b, gone.iter().map(|k| Missing { kind: it.kind.clone(), item: it.name.clone(), key: k.clone(), name: name(k) }).collect())
}

// ---------- the plan's own views ----------

/// A view in a plan: kind, name and normalised content.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlanView { pub kind: &'static str, pub name: String, pub body: Value, pub hash: String }

fn same(a: &str, b: &str) -> bool { a.trim().eq_ignore_ascii_case(b.trim()) }
fn ui_list<'a>(p: &'a Project, key: &str) -> impl Iterator<Item = &'a Value> { p.ui.get(key).and_then(Value::as_array).into_iter().flatten() }
fn gantt_name(p: &Project) -> String { p.ui["gantt"]["name"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or("Custom").into() }
fn has_bars(p: &Project) -> bool { p.ui.get("gantt").is_some_and(Value::is_object) || p.ui.get("textStyles").is_some_and(Value::is_object) }

/// The names of the plan's views (cheap: no content).
pub fn names(p: &Project) -> Vec<(&'static str, String)> {
    let mut v: Vec<(&'static str, String)> = p.layouts.list.iter().map(|l| ("layout", l.name.clone())).collect();
    if !p.columns.is_empty() { v.push(("table", "Entry".into())) }
    v.extend(p.ui.get("tables").and_then(Value::as_object).into_iter().flatten().map(|(k, _)| ("table", k.clone())));
    v.extend(ui_list(p, "filters").filter_map(|f| f["name"].as_str()).map(|n| ("filter", n.to_string())));
    v.extend(ui_list(p, "groups").filter_map(|f| f["name"].as_str()).map(|n| ("group", n.to_string())));
    if has_bars(p) { v.push(("bars", gantt_name(p))) }
    v
}

/// The plan's layouts, tables (Entry and those it keeps), saved filters and groups, and its bar style.
pub fn plan_views(p: &Project) -> Vec<PlanView> {
    let mut v = vec![];
    let mut push = |kind: &'static str, name: &str, body: Value| if let Ok(b) = norm(kind, &body) { v.push(PlanView { kind, name: name.into(), hash: hash(kind, &b), body: b }) };
    for l in &p.layouts.list { push("layout", &l.name, serde_json::to_value(l).unwrap_or_default()) }
    if !p.columns.is_empty() { push("table", "Entry", json!({ "cols": p.columns })) }
    for (k, c) in p.ui.get("tables").and_then(Value::as_object).into_iter().flatten() { push("table", k, json!({ "cols": c })) }
    for f in ui_list(p, "filters") { if let Some(n) = f["name"].as_str() { push("filter", n, f.clone()) } }
    for g in ui_list(p, "groups") { if let Some(n) = g["name"].as_str() { push("group", n, g.clone()) } }
    if has_bars(p) { push("bars", &gantt_name(p), json!({ "gantt": p.ui.get("gantt"), "text": p.ui.get("textStyles") })) }
    v
}

fn find<'a>(v: &'a [PlanView], kind: &str, name: &str) -> Option<&'a PlanView> { v.iter().find(|x| x.kind == kind && same(&x.name, name)) }

fn ui_mut(p: &mut Project) -> &mut Map<String, Value> {
    if !p.ui.is_object() { p.ui = json!({}) }
    p.ui.as_object_mut().expect("an object")
}

/// Writes a view into the plan under `name`, replacing the one called `old` (or of the same name).
fn put(p: &mut Project, kind: &str, name: &str, body: &Value, old: Option<&str>) -> Result<(), String> {
    let e = |x: serde_json::Error| x.to_string();
    let mut named = body.clone();
    if let Some(m) = named.as_object_mut() { m.insert("name".into(), json!(name)); }
    let list = |p: &mut Project, key: &str, v: Value| {
        let u = ui_mut(p);
        let l = u.entry(key).or_insert_with(|| json!([]));
        if !l.is_array() { *l = json!([]) }
        let l = l.as_array_mut().expect("an array");
        let at = l.iter().position(|x| x["name"].as_str().is_some_and(|n| same(n, old.unwrap_or(name))));
        match at { Some(k) => l[k] = v, None => l.push(v) }
    };
    match kind {
        "layout" => {
            let l: Layout = serde_json::from_value(named).map_err(e)?;
            let old = old.filter(|o| p.layouts.list.iter().any(|x| same(&x.name, o))).map(String::from);
            layouts::put(p, old, Some(l))?
        }
        "table" if same(name, "Entry") => p.columns = serde_json::from_value(body["cols"].clone()).map_err(e)?,
        "table" => {
            let u = ui_mut(p);
            let t = u.entry("tables").or_insert_with(|| json!({}));
            if !t.is_object() { *t = json!({}) }
            let t = t.as_object_mut().expect("an object");
            if let Some(k) = t.keys().find(|k| same(k, old.unwrap_or(name))).cloned() { t.remove(&k); }
            t.insert(name.into(), body["cols"].clone());
        }
        "filter" => list(p, "filters", named),
        "group" => list(p, "groups", named),
        _ => {
            let u = ui_mut(p);
            let mut g = body["gantt"].clone();
            if let Some(m) = g.as_object_mut() { m.insert("name".into(), json!(name)); }
            u.insert("gantt".into(), g);
            if body["text"].as_object().is_some_and(|t| !t.is_empty()) { u.insert("textStyles".into(), body["text"].clone()); } else { u.remove("textStyles"); }
        }
    }
    Ok(())
}

/// A free name: "Name (2)", "Name (3)" …
fn free(taken: impl Fn(&str) -> bool, name: &str) -> String {
    (2..).map(|k| format!("{name} ({k})")).find(|n| !taken(n)).unwrap_or_default()
}

fn link(p: &mut Project, kind: &str, name: &str, it: &Item) {
    p.library.retain(|o| !(o.kind == kind && same(&o.name, name)));
    p.library.push(Origin { kind: kind.into(), name: name.into(), id: it.id.clone(), hash: it.hash.clone() });
}

// ---------- using items in a plan ----------

/// Copies `items` into the plan (and, for its layouts, the tables, filters and groups in `with` that the
/// plan lacks). A name taken by something different follows `on` (Ask: nothing changes and `clashes`
/// says which; the operation refuses). Fields the plan lacks are left out and listed. Every copy
/// remembers its library item. A plan keeps one bar style: using one replaces it.
pub fn use_items(p: &mut Project, items: &[Item], with: &[Item], on: Clash) -> Result<Done, String> {
    let mut d = Done::default();
    let mut items: Vec<Item> = items.iter().map(fresh).collect::<Result<_, _>>()?;
    let with: Vec<Item> = with.iter().map(fresh).collect::<Result<_, _>>()?;
    items.dedup_by(|a, b| a.id == b.id && !a.id.is_empty());
    // Dependencies first, then the other kinds, then layouts.
    items.sort_by_key(|it| it.kind == "layout");
    let views = plan_views(p);
    for it in &items {
        if it.kind != "bars" && find(&views, &it.kind, &it.name).is_some_and(|v| v.hash != it.hash) { d.clashes.push(r(&it.kind, &it.name)) }
    }
    if on == Clash::Ask && !d.clashes.is_empty() { return Ok(d) }
    let deps: Vec<&Item> = with.iter().filter(|w| !items.iter().any(|i| i.id == w.id) && items.iter().any(|i| i.uses.contains(&w.id))).collect();
    for w in deps {
        let views = plan_views(p);
        match find(&views, &w.kind, &w.name) {
            Some(v) if v.hash == w.hash => { link(p, &w.kind, &v.name.clone(), w); d.same.push(r(&w.kind, &v.name)) }
            Some(v) => d.kept.push(r(&w.kind, &v.name)),
            None => {
                let (b, m) = strip(p, w);
                d.missing.extend(m);
                if norm(&w.kind, &b).is_err() { d.notes.push(format!("{}: nothing is left once the fields this plan lacks are left out.", w.name)); continue } // i18n
                put(p, &w.kind, &w.name, &b, None)?;
                link(p, &w.kind, &w.name, w);
                d.added.push(r(&w.kind, &w.name));
            }
        }
    }
    for it in &items {
        let views = plan_views(p);
        let was = if it.kind == "bars" { views.iter().find(|v| v.kind == "bars") } else { find(&views, &it.kind, &it.name) };
        if was.is_some_and(|v| v.hash == it.hash && same(&v.name, &it.name)) { link(p, &it.kind, &it.name, it); d.same.push(r(&it.kind, &it.name)); continue }
        let (b, m) = strip(p, it);
        if norm(&it.kind, &b).is_err() {
            d.missing.extend(m);
            d.skipped.push(r(&it.kind, &it.name));
            d.notes.push(format!("{}: nothing is left once the fields this plan lacks are left out.", it.name)); // i18n
            continue;
        }
        let name = match (was, on) {
            (None, _) => { d.added.push(r(&it.kind, &it.name)); it.name.clone() }
            (Some(_), _) if it.kind == "bars" => { d.replaced.push(r(&it.kind, &it.name)); it.name.clone() }
            (Some(_), Clash::Skip) => { d.skipped.push(r(&it.kind, &it.name)); continue }
            (Some(v), Clash::Both) => {
                let n = free(|n| find(&views, &it.kind, n).is_some(), &v.name);
                d.renamed.push(Ref { to: n.clone(), ..r(&it.kind, &it.name) });
                n
            }
            (Some(v), _) => { d.replaced.push(r(&it.kind, &v.name)); v.name.clone() }
        };
        let old = was.filter(|_| on != Clash::Both || it.kind == "bars").map(|v| v.name.clone());
        if it.kind == "layout" && old.is_none() && p.layouts.list.len() >= layouts::MAX_LAYOUTS {
            d.added.retain(|x| !(x.kind == "layout" && x.name == it.name));
            d.renamed.retain(|x| !(x.kind == "layout" && x.name == it.name));
            d.skipped.push(r(&it.kind, &it.name));
            d.notes.push(format!("{}: a plan keeps at most {} layouts.", it.name, layouts::MAX_LAYOUTS)); // i18n
            continue;
        }
        d.missing.extend(m);
        put(p, &it.kind, &name, &b, old.as_deref())?;
        if it.kind == "bars" { p.library.retain(|o| o.kind != "bars") }
        link(p, &it.kind, &name, it);
    }
    Ok(d)
}

/// What using `items` would do, the plan unchanged (clashes listed; Replace assumed for the rest).
pub fn preview(p: &Project, items: &[Item], with: &[Item]) -> Result<Done, String> {
    let mut q = p.clone();
    let mut d = use_items(&mut q, items, with, Clash::Replace)?;
    d.clashes = use_items(&mut p.clone(), items, with, Clash::Ask)?.clashes;
    Ok(d)
}

/// The operation: refuses when names clash and no rule was chosen.
pub fn apply(p: &mut Project, items: Vec<Item>, with: Vec<Item>, on: Clash) -> Result<(), String> {
    if items.is_empty() { return Err("Choose the library items to use.".into()) } // i18n
    let d = use_items(p, &items, &with, on)?;
    if on == Clash::Ask && !d.clashes.is_empty() {
        return Err(format!("The plan already has {}: choose Replace, Keep both or Skip.", d.clashes.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", "))) // i18n
    }
    Ok(())
}

/// An item checked and in its normal form, with its hash.
fn fresh(it: &Item) -> Result<Item, String> {
    if !KINDS.contains(&it.kind.as_str()) { return Err(format!("{} is not a kind of view.", it.kind)) } // i18n
    let name = it.name.trim();
    if name.is_empty() { return Err("A library item needs a name.".into()) } // i18n
    let body = norm(&it.kind, &it.body)?;
    Ok(Item { name: name.chars().take(MAX_NAME).collect(), hash: hash(&it.kind, &body), body, ..it.clone() })
}

/// Items `ids` from the library (own, then shared) and the items their layouts use.
pub fn pick(all: &[Item], ids: &[String]) -> (Vec<Item>, Vec<Item>) {
    let get = |id: &String| all.iter().find(|i| &i.id == id);
    let items: Vec<Item> = ids.iter().filter_map(get).cloned().collect();
    let with = items.iter().flat_map(|i| i.uses.iter()).filter_map(get).cloned().collect();
    (items, with)
}

/// A new plan gets the items marked "Add to new plans" (Replace on a clash: they are the user's choice).
pub fn seed(p: &mut Project, lib: &Library, shared: &[Item]) -> Done {
    let all: Vec<Item> = lib.items.iter().chain(shared).cloned().collect();
    let (items, with) = pick(&all, &lib.defaults);
    if items.is_empty() { return Done::default() }
    use_items(p, &items, &with, Clash::Replace).unwrap_or_default()
}

/// After a plan edit: origins of views no longer in the plan are forgotten.
pub fn tidy_plan(p: &mut Project) {
    let n = names(p);
    p.library.retain(|o| n.iter().any(|(k, x)| *k == o.kind && same(x, &o.name)));
    p.library.dedup_by(|a, b| a.kind == b.kind && same(&a.name, &b.name));
}

// ---------- saving from a plan ----------

/// A fresh id for a new item.
fn new_id(lib: &Library, kind: &str, name: &str, now: NaiveDateTime) -> String {
    (0u32..).map(|k| format!("v{:012x}", fnv(&format!("{kind}\n{name}\n{now}\n{k}\n{}", lib.items.len())) & 0xffff_ffff_ffff)).find(|id| !lib.items.iter().any(|i| &i.id == id)).unwrap_or_default()
}

fn item_of(p: &Project, v: &PlanView, now: NaiveDateTime) -> Item {
    Item { kind: v.kind.into(), name: v.name.clone(), needs: needs(p, v.kind, &v.body), body: v.body.clone(), hash: v.hash.clone(), saved: Some(now), ..Item::default() }
}

/// The table, filter and group a layout uses that the plan keeps under a name.
fn deps<'a>(views: &'a [PlanView], l: &PlanView) -> Vec<&'a PlanView> {
    let b = &l.body;
    let mut v = vec![];
    if let Some(t) = b["table"].as_str().and_then(|t| find(views, "table", t)) { v.push(t) }
    if b["filter"]["rules"].as_array().is_some_and(|r| !r.is_empty()) {
        if let Some(f) = b["filter"]["name"].as_str().and_then(|n| find(views, "filter", n)) { v.push(f) }
    }
    if b["group"].as_array().is_some_and(|g| !g.is_empty()) {
        if let Some(g) = views.iter().find(|x| x.kind == "group" && x.body["fields"] == b["group"]) { v.push(g) }
    }
    v
}

/// Saves the plan's views `picks` (kind, name) in the library; a layout takes the table, filter and group
/// it uses along. An item goes over the library item it came from (or one of the same kind and name);
/// when that differs, `on` decides (Ask: nothing is saved and `clashes` says which).
pub fn save(lib: &mut Library, p: &Project, picks: &[(String, String)], on: Clash, now: NaiveDateTime) -> Result<Done, String> {
    let views = plan_views(p);
    let mut todo: Vec<(&PlanView, bool)> = vec![];
    for (k, n) in picks {
        let v = find(&views, k, n).ok_or_else(|| format!("The plan has no {} called {n}.", kind_name(k).to_lowercase()))?; // i18n
        if v.kind == "layout" { for x in deps(&views, v) { if !todo.iter().any(|t| std::ptr::eq(t.0, x)) { todo.push((x, true)) } } }
        todo.retain(|t| !std::ptr::eq(t.0, v));
        todo.push((v, false));
    }
    // Dependencies first, so a layout knows their ids.
    todo.sort_by_key(|t| t.0.kind == "layout");
    let target = |lib: &Library, v: &PlanView| {
        let linked = p.library.iter().find(|o| o.kind == v.kind && same(&o.name, &v.name)).and_then(|o| lib.items.iter().position(|i| i.id == o.id));
        linked.or_else(|| lib.items.iter().position(|i| i.kind == v.kind && same(&i.name, &v.name)))
    };
    let mut d = Done::default();
    for (v, _) in &todo {
        if target(lib, v).is_some_and(|k| lib.items[k].hash != v.hash) { d.clashes.push(r(v.kind, &v.name)) }
    }
    if on == Clash::Ask && !d.clashes.is_empty() { return Ok(d) }
    d.clashes.clear();
    let mut ids: Vec<(&str, String, String)> = vec![];
    for (v, dep) in todo {
        let mut it = item_of(p, v, now);
        if v.kind == "layout" { it.uses = deps(&views, v).iter().filter_map(|x| ids.iter().find(|i| i.0 == x.kind && same(&i.1, &x.name)).map(|i| i.2.clone())).collect() }
        let id = match target(lib, v) {
            None => {
                it.id = new_id(lib, v.kind, &v.name, now);
                d.added.push(r(v.kind, &v.name));
                let id = it.id.clone();
                lib.items.push(it);
                id
            }
            Some(k) if lib.items[k].hash == it.hash && lib.items[k].uses == it.uses => { d.same.push(r(v.kind, &v.name)); lib.items[k].id.clone() }
            Some(k) => match on {
                Clash::Skip => { if !dep { d.skipped.push(r(v.kind, &v.name)) } lib.items[k].id.clone() }
                Clash::Both => {
                    it.name = free(|n| lib.items.iter().any(|i| i.kind == v.kind && same(&i.name, n)), &v.name);
                    it.id = new_id(lib, v.kind, &it.name, now);
                    d.renamed.push(Ref { to: it.name.clone(), ..r(v.kind, &v.name) });
                    let id = it.id.clone();
                    lib.items.push(it);
                    id
                }
                _ => {
                    let x = &mut lib.items[k];
                    (x.body, x.hash, x.needs, x.uses, x.saved) = (it.body, it.hash, it.needs, it.uses, it.saved);
                    d.replaced.push(r(v.kind, &x.name));
                    x.id.clone()
                }
            },
        };
        ids.push((v.kind, v.name.clone(), id));
    }
    if lib.items.len() > MAX_ITEMS { return Err(format!("The library keeps at most {MAX_ITEMS} items: delete some first.")) } // i18n
    Ok(d)
}

// ---------- the library itself ----------

/// Puts a library in order: known kinds, names of 1 to 60 characters, content in its normal form and
/// hashed again, ids present and unique, defaults without repeats. Items that cannot be read are dropped.
pub fn tidy(lib: &mut Library) {
    lib.format = FORMAT;
    lib.kind = TAG.into();
    let items = std::mem::take(&mut lib.items);
    for it in items.into_iter().take(MAX_ITEMS) {
        let Ok(mut it) = fresh(&it) else { continue };
        if it.id.trim().is_empty() || lib.items.iter().any(|i| i.id == it.id) {
            let base = if it.id.trim().is_empty() { format!("v{}", &it.hash[..12]) } else { it.id.clone() };
            it.id = std::iter::once(base.clone()).chain((2..).map(|k| format!("{base}-{k}"))).find(|id| !lib.items.iter().any(|i| &i.id == id)).unwrap_or_default();
        }
        it.shared = false;
        it.uses.dedup();
        lib.items.push(it);
    }
    let mut seen = std::collections::HashSet::new();
    lib.defaults.retain(|d| !d.is_empty() && seen.insert(d.clone()));
    lib.defaults.truncate(500);
}

/// Reads a library or export file (a newer format is refused; damaged items are dropped).
pub fn read(text: &str) -> Result<Library, String> {
    let v: Value = serde_json::from_str(text).map_err(|_| "That is not a views library file.".to_string())?; // i18n
    if v["format"].as_u64().is_some_and(|f| f > FORMAT as u64) { return Err("That views library was saved by a newer version of Datum Plan.".into()) } // i18n
    if !v["items"].is_array() { return Err("That is not a views library file.".into()) } // i18n
    let mut l: Library = serde_json::from_value(v).map_err(|_| "That is not a views library file.".to_string())?; // i18n
    tidy(&mut l);
    Ok(l)
}

/// The library as text (keys in a fixed order for a stable file).
pub fn write(lib: &Library) -> String { serde_json::to_string_pretty(lib).unwrap_or_default() }

/// An export file: items `ids` (all when empty) and the items their layouts use, without defaults.
pub fn export(lib: &Library, ids: &[String]) -> Library {
    let all: Vec<String> = if ids.is_empty() { lib.items.iter().map(|i| i.id.clone()).collect() } else { ids.to_vec() };
    let (mut items, with) = pick(&lib.items, &all);
    for w in with { if !items.iter().any(|i| i.id == w.id) { items.push(w) } }
    Library { format: FORMAT, kind: TAG.into(), items: items.into_iter().map(|i| Item { shared: false, ..i }).collect(), defaults: vec![] }
}

/// Takes an export file's items in: the same id updates that item, the same content is already there,
/// a different item under a taken name comes in as "Name (2)".
pub fn import(lib: &mut Library, from: &Library) -> Done {
    let mut d = Done::default();
    for it in &from.items {
        if let Some(x) = lib.items.iter_mut().find(|i| i.id == it.id) {
            if x.hash == it.hash { d.same.push(r(&it.kind, &it.name)); continue }
            (x.body, x.hash, x.needs, x.uses, x.saved, x.about) = (it.body.clone(), it.hash.clone(), it.needs.clone(), it.uses.clone(), it.saved, it.about.clone());
            d.replaced.push(r(&it.kind, &x.name));
            continue;
        }
        let mut it = Item { shared: false, ..it.clone() };
        match lib.items.iter().find(|i| i.kind == it.kind && same(&i.name, &it.name)) {
            Some(x) if x.hash == it.hash => { d.same.push(r(&it.kind, &it.name)); continue }
            Some(_) => {
                let n = free(|n| lib.items.iter().any(|i| i.kind == it.kind && same(&i.name, n)), &it.name);
                d.renamed.push(Ref { to: n.clone(), ..r(&it.kind, &it.name) });
                it.name = n;
            }
            None => d.added.push(r(&it.kind, &it.name)),
        }
        lib.items.push(it);
    }
    lib.items.truncate(MAX_ITEMS);
    d
}

/// Renames one of the user's own items (the name must be free for its kind).
pub fn rename(lib: &mut Library, id: &str, name: &str) -> Result<(), String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > MAX_NAME { return Err("A name has 1 to 60 characters.".into()) } // i18n
    let k = lib.items.iter().position(|i| i.id == id).ok_or("That item is not in your library.")?; // i18n
    if lib.items.iter().any(|i| i.id != id && i.kind == lib.items[k].kind && same(&i.name, n)) { return Err(format!("Your library already has a {} called {n}.", kind_name(&lib.items[k].kind).to_lowercase())) } // i18n
    lib.items[k].name = n.into();
    Ok(())
}

/// Deletes one of the user's own items (layouts that used it keep working: they name it only).
pub fn delete(lib: &mut Library, id: &str) -> Result<(), String> {
    let k = lib.items.iter().position(|i| i.id == id).ok_or("That item is not in your library.")?; // i18n
    lib.items.remove(k);
    lib.defaults.retain(|d| d != id);
    Ok(())
}

/// Marks an item (own or shared) to be added to new plans, or not.
pub fn set_default(lib: &mut Library, id: &str, on: bool) {
    lib.defaults.retain(|d| d != id);
    if on { lib.defaults.push(id.into()) }
}

// ---------- status ----------

/// A library item with its standing in the open plan: "in" (the plan has it, the same), "differs" (the
/// plan's copy is not the same: `side` says which changed since it was copied, "plan", "library" or
/// "both", when the plan remembers), or "not" (not in this plan); `in_plan` names the plan's copy and
/// `lacks` the fields the plan does not have.
#[derive(Clone, Debug, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub item: Item,
    pub default: bool,
    pub status: &'static str,
    pub side: &'static str,
    pub in_plan: String,
    pub lacks: Vec<String>,
    pub holds: String,
}

/// One of the plan's views and its library item (`id` empty: "not" in the library).
#[derive(Clone, Debug, Serialize)]
pub struct PlanRow { pub kind: &'static str, pub name: String, pub status: &'static str, pub id: String, pub shared: bool, pub summary: String }

#[derive(Clone, Debug, Default, Serialize)]
pub struct View { pub mine: Vec<Row>, pub shared: Vec<Row>, pub plan: Vec<PlanRow> }

/// A few words on what a view holds, for the lists.
pub fn summary(kind: &str, b: &Value) -> String {
    let n = |v: &Value| v.as_array().map_or(0, Vec::len);
    match kind {
        "layout" => {
            let mut s = vec![b["table"].as_str().unwrap_or("Entry").to_string()];
            if n(&b["filter"]["rules"]) > 0 { s.push(b["filter"]["name"].as_str().filter(|x| !x.is_empty()).unwrap_or("filter").into()) }
            if n(&b["group"]) > 0 { s.push(format!("group: {}", b["group"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))) }
            if n(&b["sort"]) > 0 { s.push(format!("{} sort", n(&b["sort"]))) }
            if b["level"].as_u64().is_some_and(|l| l > 0) { s.push(format!("level {}", b["level"])) }
            s.join(" · ")
        }
        "table" => format!("{} columns", n(&b["cols"])),
        "filter" => format!("{} conditions", n(&b["rules"])),
        "group" => b["fields"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", "),
        _ => ["fill", "edge", "crit"].iter().filter_map(|k| b["gantt"][k].as_str()).collect::<Vec<_>>().join(" "),
    }
}

/// Every own and shared item against the plan, and the plan's views against the library.
pub fn view(p: &Project, lib: &Library, shared: &[Item]) -> View {
    let views = plan_views(p);
    let row = |it: &Item| {
        let o = p.library.iter().find(|o| o.id == it.id && find(&views, &o.kind, &o.name).is_some());
        let v = o.and_then(|o| find(&views, &o.kind, &o.name)).or_else(|| if it.kind == "bars" { views.iter().find(|v| v.kind == "bars" && same(&v.name, &it.name)) } else { find(&views, &it.kind, &it.name) });
        let (status, side) = match v {
            None => ("not", ""),
            Some(v) if v.hash == it.hash => ("in", ""),
            Some(v) => ("differs", match o { Some(o) if o.hash == it.hash => "plan", Some(o) if o.hash == v.hash => "library", Some(_) => "both", None => "" }),
        };
        let lacks = keys(&it.kind, &it.body).into_iter().filter(|k| !has(p, k, &it.needs)).map(|k| it.needs.iter().find(|n| n.key == k).map_or(k.clone(), |n| n.name.clone())).collect();
        Row { default: lib.defaults.contains(&it.id), holds: summary(&it.kind, &it.body), status, side, in_plan: v.map(|v| v.name.clone()).unwrap_or_default(), lacks, item: it.clone() }
    };
    let mine: Vec<Row> = lib.items.iter().map(row).collect();
    let shared: Vec<Row> = shared.iter().map(|i| row(&Item { shared: true, ..i.clone() })).collect();
    let plan = views.iter().map(|v| {
        let all = || mine.iter().chain(&shared);
        let o = p.library.iter().find(|o| o.kind == v.kind && same(&o.name, &v.name));
        let it = o.and_then(|o| all().find(|r| r.item.id == o.id)).or_else(|| all().find(|r| r.item.kind == v.kind && same(&r.item.name, &v.name)));
        PlanRow { kind: v.kind, name: v.name.clone(), status: it.map_or("not", |r| if r.item.hash == v.hash { "in" } else { "differs" }), id: it.map(|r| r.item.id.clone()).unwrap_or_default(), shared: it.is_some_and(|r| r.item.shared), summary: summary(v.kind, &v.body) }
    }).collect();
    View { mine, shared, plan }
}

/// The plan's views and their library status, as text (the CLI).
pub fn text(p: &Project, v: Option<&View>) -> String {
    let views = plan_views(p);
    let mut s = format!("{}: {} views\n", p.name, views.len());
    for (k, x) in views.iter().enumerate() {
        let st = v.and_then(|v| v.plan.get(k)).map(|r| match r.status { "in" => "  in the library", "differs" => "  differs from the library", _ => "  not in the library" }).unwrap_or("");
        s += &format!("  {:<10} {}  ({}){st}\n", kind_name(x.kind), x.name, summary(x.kind, &x.body));
    }
    if let Some(v) = v {
        let n = |f: &str| v.mine.iter().chain(&v.shared).filter(|r| r.status == f).count();
        s += &format!("Library: {} items ({} shared): {} in this plan, {} differ, {} not in this plan\n", v.mine.len() + v.shared.len(), v.shared.len(), n("in"), n("differs"), n("not"));
    }
    s
}

#[cfg(test)]
mod t {
    use super::*;
    use crate::doc::{Doc, Op};
    use crate::model::{CodeDef, CustomDef};
    use crate::query::Rule;
    const F: &str = "%Y-%m-%d";
    fn now() -> NaiveDateTime { chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap().and_hms_opt(9, 0, 0).unwrap() }
    fn pk(k: &str, n: &str) -> (String, String) { (k.into(), n.into()) }

    /// A plan with an "Area" code, a "Weight" custom field, a Trade table, a "Critical by trade" filter, a
    /// group by area, and a "Look-ahead 3 weeks" layout using all three; a custom bar style.
    fn plan() -> Project {
        let mut p = Project::new("Views test", chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
        for (n, lv) in [("Phase", 0), ("Design", 1), ("Build", 1)] { let t = p.new_task(n, lv, 480 * 5); p.tasks.push(t) }
        p.codes.push(CodeDef { name: "Area".into(), ..Default::default() });
        p.fields.push(CustomDef { key: "number3".into(), alias: "Weight".into(), ..Default::default() });
        p.ui = json!({
            "tables": { "Trade": [["name", 240], ["code:Area", 90], ["c:number3", 70], ["start", 92]] },
            "filters": [{ "name": "Critical by trade", "rules": [{ "field": "critical", "test": "equals", "value": "Yes" }, { "field": "code:Area", "test": "equals", "value": "North" }], "summaries": true }],
            "groups": [{ "name": "By area", "fields": ["code:Area"] }],
            "gantt": { "name": "Site look", "fill": "#9FD3E8", "edge": "#0072B2", "cfill": "#F5C2A0", "crit": "#D55E00", "sum": "#123A54", "grid": true },
        });
        let f: Filter = serde_json::from_value(p.ui["filters"][0].clone()).unwrap();
        layouts::put(&mut p, None, Some(Layout { name: "Look-ahead 3 weeks".into(), view: "gantt".into(), table: "Trade".into(), filter: f, group: vec!["code:Area".into()], sort: vec![("c:number3".into(), true)], level: 2, zoom: 40.0, ..Default::default() })).unwrap();
        p
    }
    fn blank() -> Project { Project::new("Other", chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()) }
    fn lib_of(p: &Project) -> Library {
        let mut l = Library::default();
        save(&mut l, p, &[pk("layout", "Look-ahead 3 weeks"), pk("bars", "Site look")], Clash::Ask, now()).unwrap();
        l
    }
    fn by<'a>(l: &'a Library, k: &str, n: &str) -> &'a Item { l.items.iter().find(|i| i.kind == k && i.name == n).unwrap() }
    fn use_op(d: &mut Doc, lib: &Library, ids: &[String], on: Clash) -> Result<(), String> {
        let (items, with) = pick(&lib.items, ids);
        d.apply(Op::LibraryUse { items, with, on_clash: on }, F)
    }

    #[test]
    fn a_layout_is_saved_with_the_table_filter_and_group_it_uses() {
        let p = plan();
        let l = lib_of(&p);
        assert_eq!(l.items.len(), 5, "{:?}", l.items.iter().map(|i| (&i.kind, &i.name)).collect::<Vec<_>>());
        let la = by(&l, "layout", "Look-ahead 3 weeks");
        let deps = [by(&l, "table", "Trade").id.clone(), by(&l, "filter", "Critical by trade").id.clone(), by(&l, "group", "By area").id.clone()];
        assert_eq!(la.uses, deps, "the layout knows its table, filter and group");
        assert!(la.needs.iter().any(|n| n.key == "code:Area" && n.name == "Area") && la.needs.iter().any(|n| n.key == "c:number3" && n.name == "Weight"));
        assert!(la.body.get("name").is_none() && la.hash == hash("layout", &la.body) && la.saved == Some(now()));
        assert_eq!(by(&l, "bars", "Site look").body["gantt"]["fill"], "#9FD3E8");
        // Saving again: all the same, nothing new.
        let mut l2 = l.clone();
        let d = save(&mut l2, &p, &[pk("layout", "Look-ahead 3 weeks")], Clash::Ask, now()).unwrap();
        assert_eq!((d.same.len(), l2.items.len()), (4, 5));
        assert!(save(&mut l2, &p, &[pk("filter", "No such")], Clash::Ask, now()).is_err());
    }

    #[test]
    fn using_items_follows_each_clash_rule_in_one_undo_step() {
        let p = plan();
        let lib = lib_of(&p);
        let la = by(&lib, "layout", "Look-ahead 3 weeks").id.clone();
        // Into a blank plan that has the code and the field: everything comes in, in one step.
        let mut q = blank();
        q.codes = p.codes.clone();
        q.fields = p.fields.clone();
        let mut d = Doc::new(q);
        use_op(&mut d, &lib, std::slice::from_ref(&la), Clash::Ask).unwrap();
        assert_eq!(d.history_names(9).0, ["Use from views library"]);
        assert_eq!(names(&d.p).len(), 5, "the Entry table and the four: {:?}", names(&d.p));
        assert_eq!(d.p.layouts.list[0], p.layouts.list[0]);
        assert_eq!(d.p.ui["tables"]["Trade"], p.ui["tables"]["Trade"]);
        assert!(d.p.library.iter().any(|o| o.id == la));
        // A different layout of the same name: Ask refuses, and the preview says which.
        let mut changed = d.p.layouts.list[0].clone();
        changed.zoom = 7.0;
        d.apply(Op::Layout { old: None, layout: Some(changed) }, F).unwrap();
        let (items, with) = pick(&lib.items, std::slice::from_ref(&la));
        assert_eq!(preview(&d.p, &items, &with).unwrap().clashes, vec![r("layout", "Look-ahead 3 weeks")]);
        assert!(use_op(&mut d, &lib, std::slice::from_ref(&la), Clash::Ask).is_err());
        // Skip leaves it, Keep both adds "(2)", Replace puts the library's back.
        use_op(&mut d, &lib, std::slice::from_ref(&la), Clash::Skip).unwrap_or(());
        assert_eq!(d.p.layouts.list[0].zoom, 7.0);
        use_op(&mut d, &lib, std::slice::from_ref(&la), Clash::Both).unwrap();
        assert_eq!(d.p.layouts.list.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Look-ahead 3 weeks", "Look-ahead 3 weeks (2)"]);
        assert_eq!(d.p.layouts.list[1].zoom, 40.0);
        use_op(&mut d, &lib, std::slice::from_ref(&la), Clash::Replace).unwrap();
        assert_eq!((d.p.layouts.list[0].zoom, d.p.layouts.list.len()), (40.0, 2));
        d.undo();
        assert_eq!(d.p.layouts.list[0].zoom, 7.0, "one Undo step takes it back");
        // A dependency the plan has its own of is kept, not replaced.
        let mut q = blank();
        q.ui = json!({ "tables": { "Trade": [["name", 100]] } });
        let mut q2 = q.clone();
        let (items, with) = pick(&lib.items, std::slice::from_ref(&la));
        let done = use_items(&mut q2, &items, &with, Clash::Ask).unwrap();
        assert_eq!(done.kept, vec![r("table", "Trade")]);
        assert_eq!(q2.ui["tables"]["Trade"], json!([["name", 100]]));
        // The bar style replaces the plan's one.
        let bars = by(&lib, "bars", "Site look").id.clone();
        let (items, with) = pick(&lib.items, &[bars]);
        use_items(&mut q, &items, &with, Clash::Ask).unwrap();
        assert_eq!((q.ui["gantt"]["name"].as_str(), q.ui["gantt"]["grid"].as_bool()), (Some("Site look"), Some(true)));
    }

    #[test]
    fn fields_the_plan_lacks_are_listed_and_left_out() {
        let p = plan();
        let lib = lib_of(&p);
        let la = by(&lib, "layout", "Look-ahead 3 weeks").id.clone();
        let mut d = Doc::new(blank());
        let (items, with) = pick(&lib.items, std::slice::from_ref(&la));
        let pv = preview(&d.p, &items, &with).unwrap();
        let mut m: Vec<(String, String)> = pv.missing.iter().filter(|m| m.kind == "layout").map(|m| (m.key.clone(), m.name.clone())).collect();
        m.sort();
        assert_eq!(m, [("c:number3".to_string(), "Weight".to_string()), ("code:Area".into(), "Area".into())]);
        use_op(&mut d, &lib, &[la], Clash::Ask).unwrap();
        let l = &d.p.layouts.list[0];
        assert!(l.group.is_empty() && l.sort.is_empty() && l.filter.rules.len() == 1 && l.filter.rules[0].field == "critical", "{l:?}");
        assert_eq!(d.p.ui["tables"]["Trade"], json!([["name", 240], ["start", 92]]));
        // The group named only Area: nothing is left of it, so it stays out (and says so).
        assert!(d.p.ui.get("groups").is_none() && pv.notes.iter().any(|n| n.starts_with("By area")), "{:?}", pv.notes);
        let v = view(&d.p, &lib, &[]);
        let row = v.mine.iter().find(|r| r.item.kind == "layout").unwrap();
        assert_eq!((row.status, row.lacks.len()), ("differs", 2));
    }

    #[test]
    fn status_is_in_differs_or_not_and_updates_go_both_ways() {
        let p = plan();
        let mut lib = lib_of(&p);
        let filt = by(&lib, "filter", "Critical by trade").id.clone();
        let mut q = blank();
        q.codes = p.codes.clone();
        let st = |q: &Project, lib: &Library| view(q, lib, &[]).mine.iter().find(|r| r.item.id == filt).map(|r| (r.status, r.side)).unwrap();
        assert_eq!(st(&q, &lib), ("not", ""));
        let mut d = Doc::new(q);
        use_op(&mut d, &lib, std::slice::from_ref(&filt), Clash::Ask).unwrap();
        assert_eq!(st(&d.p, &lib), ("in", ""));
        assert_eq!(view(&d.p, &lib, &[]).plan.iter().find(|r| r.kind == "filter").map(|r| (r.status, r.id.clone())), Some(("in", filt.clone())));
        // The plan's copy changes: Differs, changed in the plan.
        let mut f: Vec<Filter> = serde_json::from_value(d.p.ui["filters"].clone()).unwrap();
        f[0].rules.push(Rule { field: "milestone".into(), test: "equals".into(), value: "No".into(), ..Default::default() });
        d.apply(Op::Ui { key: "filters".into(), value: serde_json::to_value(&f).unwrap() }, F).unwrap();
        assert_eq!(st(&d.p, &lib), ("differs", "plan"));
        // Update library from plan: the same item takes the plan's content; In again.
        let done = save(&mut lib, &d.p, &[pk("filter", "Critical by trade")], Clash::Replace, now()).unwrap();
        assert_eq!((done.replaced.len(), lib.items.len()), (1, 5));
        assert_eq!(st(&d.p, &lib), ("in", ""));
        // The library changes: Differs; Update from library puts it in the plan.
        let k = lib.items.iter().position(|i| i.id == filt).unwrap();
        lib.items[k].body["rules"] = json!([{ "field": "critical", "test": "equals", "value": "Yes" }]);
        tidy(&mut lib);
        assert_eq!(st(&d.p, &lib).0, "differs");
        use_op(&mut d, &lib, std::slice::from_ref(&filt), Clash::Replace).unwrap();
        assert_eq!(st(&d.p, &lib), ("in", ""));
        assert_eq!(d.p.ui["filters"][0]["rules"].as_array().map(Vec::len), Some(1));
        // A plan copy deleted: its origin goes with the next edit, and the item is Not in this plan.
        d.apply(Op::Ui { key: "filters".into(), value: json!([]) }, F).unwrap();
        assert!(d.p.library.is_empty());
        assert_eq!(st(&d.p, &lib), ("not", ""));
    }

    #[test]
    fn new_plans_get_the_marked_items_and_opening_a_plan_changes_nothing() {
        let p = plan();
        let mut lib = lib_of(&p);
        let la = by(&lib, "layout", "Look-ahead 3 weeks").id.clone();
        let shared = Item { id: "team-1".into(), kind: "group".into(), name: "By resource".into(), body: json!({ "fields": ["res"] }), shared: true, ..Default::default() };
        set_default(&mut lib, &la, true);
        set_default(&mut lib, "team-1", true);
        set_default(&mut lib, &la, true);
        assert_eq!(lib.defaults.len(), 2);
        let mut q = blank();
        let d = seed(&mut q, &lib, &[shared]);
        assert!(d.added.iter().any(|x| x.name == "Look-ahead 3 weeks") && d.added.iter().any(|x| x.name == "By resource"), "{d:?}");
        assert_eq!(q.layouts.list.len(), 1);
        assert_eq!(q.ui["groups"][0]["name"], "By resource", "the shared group (the layout's group by Area has nothing left in a plan without the code)");
        // A plan read from a file is never seeded.
        let f = std::env::temp_dir().join("viewlib-open.dplan");
        let mut d0 = Doc::new(blank());
        d0.save(&f).unwrap();
        let d1 = Doc::open(&f).unwrap();
        assert!(d1.p.layouts.list.is_empty() && d1.p.library.is_empty());
        let _ = std::fs::remove_file(f);
        set_default(&mut lib, &la, false);
        delete(&mut lib, "nope").unwrap_err();
        assert_eq!(lib.defaults, ["team-1"]);
    }

    #[test]
    fn export_and_import_go_round_and_names_are_kept_apart() {
        let p = plan();
        let mut lib = lib_of(&p);
        let la = by(&lib, "layout", "Look-ahead 3 weeks").id.clone();
        set_default(&mut lib, &la, true);
        let file = export(&lib, std::slice::from_ref(&la));
        assert_eq!((file.items.len(), file.defaults.len()), (4, 0), "the layout and what it uses");
        let back = read(&write(&file)).unwrap();
        assert_eq!(back.items, file.items);
        // Into an empty library: all added; again: all the same; a changed one under the same id: updated.
        let mut other = Library::default();
        assert_eq!(import(&mut other, &back).added.len(), 4);
        assert_eq!(import(&mut other, &back).same.len(), 4);
        let mut b2 = back.clone();
        b2.items[0].body["level"] = json!(3);
        tidy(&mut b2);
        let d = import(&mut other, &b2);
        assert_eq!((d.replaced.len(), other.items.len()), (1, 4));
        // A different item under a taken name comes in as "Name (2)".
        let mut b3 = back.clone();
        b3.items[0].id = "someone-else".into();
        b3.items[0].body["level"] = json!(1);
        tidy(&mut b3);
        let d = import(&mut other, &b3);
        assert_eq!(d.renamed.first().map(|x| x.to.as_str()), Some("Look-ahead 3 weeks (2)"));
        assert!(rename(&mut other, "someone-else", "Look-ahead 3 weeks").is_err());
        rename(&mut other, "someone-else", "Short look-ahead").unwrap();
        // Damaged files: refused whole, or the bad items dropped.
        assert!(read("not json").is_err() && read(r#"{"format":9,"items":[]}"#).is_err());
        let l = read(r#"{"format":1,"items":[{"id":"a","kind":"table","name":"T","body":{"cols":[["name",200]]}},{"id":"a","kind":"filter","name":"F","body":{"rules":[]}},{"kind":"nonsense","name":"X","body":{}},{"kind":"group","name":"","body":{"fields":["res"]}}]}"#).unwrap();
        assert_eq!(l.items.iter().map(|i| (i.id.as_str(), i.kind.as_str())).collect::<Vec<_>>(), [("a", "table"), ("a-2", "filter")]);
    }

    #[test]
    fn the_hash_is_the_same_whatever_the_key_order() {
        let a: Value = serde_json::from_str(r#"{"rules":[{"field":"critical","test":"equals","value":"Yes"}],"summaries":true,"highlight":false}"#).unwrap();
        let b: Value = serde_json::from_str(r#"{"highlight":false,"summaries":true,"rules":[{"value":"Yes","test":"equals","field":"critical"}]}"#).unwrap();
        assert_eq!(hash("filter", &norm("filter", &a).unwrap()), hash("filter", &norm("filter", &b).unwrap()));
        assert_eq!(hash("bars", &json!({"gantt": {"a": 1, "b": [1, {"y": 2, "x": 1}]}})), hash("bars", &json!({"gantt": {"b": [1, {"x": 1, "y": 2}], "a": 1}})));
        assert_ne!(hash("filter", &a), hash("group", &a));
        assert_ne!(hash("table", &json!({"cols": [["name", 200]]})), hash("table", &json!({"cols": [["name", 201]]})));
        // Defaults filled in by the plan's own types: the same content written two ways is one hash.
        assert_eq!(norm("filter", &json!({"rules": [{"field": "pct", "test": "equals", "value": "0"}]})).unwrap(), norm("filter", &json!({"rules": [{"field": "pct", "test": "equals", "value": "0", "value2": "", "or": false}], "summaries": false, "highlight": false, "name": "x"})).unwrap());
    }

    #[test]
    fn a_renamed_layout_keeps_its_library_item() {
        let p = plan();
        let lib = lib_of(&p);
        let la = by(&lib, "layout", "Look-ahead 3 weeks").id.clone();
        let mut d = Doc::new(p);
        use_op(&mut d, &lib, std::slice::from_ref(&la), Clash::Ask).unwrap();
        let mut l = d.p.layouts.list[0].clone();
        l.name = "Three weeks".into();
        d.apply(Op::Layout { old: Some("Look-ahead 3 weeks".into()), layout: Some(l) }, F).unwrap();
        let v = view(&d.p, &lib, &[]);
        let row = v.mine.iter().find(|r| r.item.id == la).unwrap();
        assert_eq!((row.status, row.in_plan.as_str()), ("in", "Three weeks"));
    }
}
