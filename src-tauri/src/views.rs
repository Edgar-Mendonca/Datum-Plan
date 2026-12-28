//! The views library on this computer: the user's own items in one file in the settings folder
//! (`views.json`), the shared team folder's `.dviews` files beside them (read-only), and the commands
//! the Views Library dialog and the AI Link use. The rules are `datum_core::viewlib`'s.
use super::{dir, guard, options_file, out, now, App, Out, St, R};
use datum_core::doc::{self, Op};
use datum_core::viewlib::{self as vl, Clash, Done, Item, Library};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::OnceLock;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

/// The library file, known from start-up (new plans read it without a window command).
static FILE: OnceLock<PathBuf> = OnceLock::new();
pub fn init(app: &AppHandle) { if let Some(d) = dir(app, false) { let _ = FILE.set(d.join("views.json")); } }

fn file() -> R<&'static PathBuf> { FILE.get().ok_or_else(|| "The settings folder cannot be found.".to_string()) }

/// The user's library (empty when there is none yet); a file that cannot be read is an error, so it is
/// never written over.
pub fn read() -> R<Library> {
    let f = file()?;
    match std::fs::read_to_string(f) {
        Ok(t) => vl::read(&t).map_err(|e| format!("{e} ({})", f.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Library::default()),
        Err(e) => Err(format!("Could not read {}: {e}", f.display())),
    }
}
fn write(lib: &Library) -> R<()> { let f = file()?; doc::write_atomic(f, vl::write(lib).as_bytes()).map_err(|e| format!("Could not save {}: {e}", f.display())) }

/// The shared folder's items (marked shared), and a quiet note when it cannot be read (never an error).
pub fn shared(folder: &str) -> (Vec<Item>, String) {
    if folder.is_empty() { return (vec![], String::new()) }
    let Ok(rd) = std::fs::read_dir(folder) else { return (vec![], format!("The shared views folder cannot be reached now: {folder}")) }; // i18n
    let mut v: Vec<Item> = vec![];
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case(vl::EXT))).collect();
    files.sort();
    for f in files.into_iter().take(200) {
        let Ok(l) = std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| vl::read(&t)) else { continue };
        for it in l.items { if !v.iter().any(|x| x.id == it.id) && v.len() < vl::MAX_ITEMS { v.push(Item { shared: true, ..it }) } }
    }
    (v, String::new())
}

/// A new plan (blank or from a template) gets the items marked "Add to new plans".
pub fn seed(a: &App, mut p: datum_core::Project) -> datum_core::Project {
    if let Ok(lib) = read() {
        if !lib.defaults.is_empty() {
            let (sh, _) = shared(&a.opts.views_shared);
            vl::seed(&mut p, &lib, &sh);
            p.normalize();
        }
    }
    p
}

/// The library against the open plan, the shared folder and a note when it cannot be read.
#[derive(Serialize)]
pub struct Lib { #[serde(flatten)] view: vl::View, file: String, shared_dir: String, note: String }

fn lib_of(a: &App) -> R<Lib> {
    let lib = read()?;
    let (sh, note) = shared(&a.opts.views_shared);
    Ok(Lib { view: vl::view(&a.doc.p, &lib, &sh), file: file().map(|f| f.display().to_string()).unwrap_or_default(), shared_dir: a.opts.views_shared.clone(), note })
}

#[tauri::command(async)]
pub fn views_library(st: State<St>) -> R<Lib> { lib_of(&st.lock()) }

/// Saves the plan's views `picks` (kind, name) in the library (a layout with what it uses). With
/// `on_clash` ask and a name holding something different, nothing is saved and the answer lists them.
#[tauri::command]
pub fn views_save(st: State<St>, picks: Vec<(String, String)>, on_clash: Clash) -> R<(Done, Lib)> {
    let a = st.lock();
    let mut lib = read()?;
    let d = vl::save(&mut lib, &a.doc.p, &picks, on_clash, now())?;
    if d.clashes.is_empty() || on_clash != Clash::Ask { write(&lib)? }
    Ok((d, lib_of(&a)?))
}

/// Uses library items `ids` (own or shared) in the plan, one Undo step; with `preview`, says what it
/// would do (clashes, fields the plan lacks) and changes nothing.
#[tauri::command]
pub fn views_use(st: State<St>, ids: Vec<String>, on_clash: Clash, preview: bool) -> R<(Done, Option<Out>)> {
    let mut a = st.lock();
    let lib = read()?;
    let (sh, _) = shared(&a.opts.views_shared);
    let all: Vec<Item> = lib.items.iter().chain(&sh).cloned().collect();
    let (items, with) = vl::pick(&all, &ids);
    if items.is_empty() { return Err("Those items are no longer in the library.".into()) } // i18n
    if preview { return Ok((vl::preview(&a.doc.p, &items, &with)?, None)) }
    let mut q = a.doc.p.clone();
    let d = vl::use_items(&mut q, &items, &with, on_clash)?;
    let fmt = a.opts.date_fmt.clone();
    guard(|| a.doc.apply(Op::LibraryUse { items, with, on_clash }, &fmt))?;
    Ok((d, Some(out(&a))))
}

/// Renames (with `name`) or deletes one of the user's own items; shared ones are not changed here.
#[tauri::command]
pub fn views_edit(st: State<St>, id: String, name: Option<String>) -> R<Lib> {
    let mut lib = read()?;
    match name { Some(n) => vl::rename(&mut lib, &id, &n)?, None => vl::delete(&mut lib, &id)? }
    write(&lib)?;
    lib_of(&st.lock())
}

/// Marks an item (own or shared) "Add to new plans", or not.
#[tauri::command]
pub fn views_default(st: State<St>, id: String, on: bool) -> R<Lib> {
    let mut lib = read()?;
    vl::set_default(&mut lib, &id, on);
    write(&lib)?;
    lib_of(&st.lock())
}

/// Writes items `ids` (all own items when empty) and what their layouts use to a .dviews file.
#[tauri::command]
pub async fn views_export(app: AppHandle, st: State<'_, St>, ids: Vec<String>) -> R<Option<String>> {
    let lib = read()?;
    let (sh, _) = shared(&st.lock().opts.views_shared);
    let all = Library { items: lib.items.iter().chain(&sh).cloned().collect(), ..lib };
    let x = vl::export(&all, &ids);
    if x.items.is_empty() { return Err("The library has nothing to export yet.".into()) } // i18n
    let Some(path) = app.dialog().file().add_filter("Views library", &[vl::EXT]).set_file_name(format!("Views.{}", vl::EXT)).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    doc::write_atomic(&path, vl::write(&x).as_bytes()).map_err(|e| format!("Could not save {}: {e}", path.display()))?;
    Ok(Some(path.display().to_string()))
}

/// Takes a .dviews file's items into the user's library.
#[tauri::command]
pub async fn views_import(app: AppHandle, st: State<'_, St>, path: Option<String>) -> R<Option<(Done, Lib)>> {
    let Some(path) = path.map(PathBuf::from).or_else(|| app.dialog().file().add_filter("Views library", &[vl::EXT, "json"]).blocking_pick_file().and_then(|f| f.into_path().ok())) else { return Ok(None) };
    let from = std::fs::read_to_string(&path).map_err(|e| format!("Could not read {}: {e}", path.display())).and_then(|t| vl::read(&t))?;
    let mut lib = read()?;
    let d = vl::import(&mut lib, &from);
    write(&lib)?;
    Ok(Some((d, lib_of(&st.lock())?)))
}

/// Chooses (or with `clear`, forgets) the shared views folder.
#[tauri::command]
pub async fn views_shared_folder(app: AppHandle, st: State<'_, St>, clear: bool) -> R<String> {
    let folder = if clear { String::new() } else {
        let Some(d) = app.dialog().file().blocking_pick_folder().and_then(|f| f.into_path().ok()) else { return Ok(st.lock().opts.views_shared.clone()) };
        d.display().to_string()
    };
    let mut a = st.lock();
    a.opts.views_shared = folder.clone();
    if let Some(f) = options_file(&app) { let _ = doc::write_atomic(&f, serde_json::to_string(&a.opts).unwrap_or_default().as_bytes()); }
    Ok(folder)
}

/// The AI Link's tools: list_view_library and use_library_item (never a delete).
pub fn ai(a: &mut App, name: &str, args: &serde_json::Value) -> R<serde_json::Value> {
    let lib = read()?;
    let (sh, _) = shared(&a.opts.views_shared);
    if name == "list_view_library" { return Ok(datum_core::assist::view_library(&a.doc.p, &lib, &sh, args)) }
    let fmt = a.opts.date_fmt.clone();
    datum_core::assist::use_library(&mut a.doc, &fmt, &lib, &sh, args)
}
