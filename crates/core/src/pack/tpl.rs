//! Saved templates: a pack saved as a template is one file (.dpack) any plan can start from, kept
//! in the user's own template folder or a shared one (a network or synced folder; no server). The
//! file is a zip holding `template.json` (format, name, about and the pack) and the company style
//! files as they were chosen (`style.pptx`, `style.docx`). It keeps the pack's content, options,
//! narrative boxes (their places and topics, never their text) and style; sources that belong to one
//! plan (its own layouts, dashboards, sheet ranges and reports, its pictures and dates) are left out.
use super::*;
use std::io::{Read, Seek, Write as _};

/// The extension of a saved template.
pub const EXT: &str = "dpack";

/// A saved template: its name, what it is for, and the pack it makes.
#[derive(Serialize, Deserialize, Default, Debug, Clone)]
#[serde(default)]
pub struct Saved { pub format: u32, pub name: String, pub about: String, pub pack: Pack }

/// A template in the gallery: its file, name, about, look, items, style files and whether it is in the shared folder.
#[derive(Serialize, Debug, Clone, Default)]
pub struct Entry { pub path: String, pub name: String, pub about: String, pub look: String, pub items: usize, pub styles: Vec<String>, pub shared: bool }

/// Layouts every plan has (the built-in ones), so a Gantt item keeps them.
const BUILT_IN: [&str; 6] = ["", "Critical", "3-Week Look-ahead", "Late Against Baseline", "Milestones", "This Period"];

/// The pack as a template for any plan: without its narrative text, pictures, dates and the sources of this plan only.
pub fn generic(k: &Pack) -> Pack {
    let mut k = k.clone();
    k.narr.clear();
    k.logos.clear();
    for i in &mut k.items {
        (i.from, i.to) = (None, None);
        let keep = match i.kind.as_str() {
            "gantt" => BUILT_IN.iter().any(|b| same(b, &i.src)),
            "dashboard" | "sheet" | "report" => false,
            _ => true,
        };
        if !keep { i.src.clear() }
    }
    k
}

/// The template file's bytes.
pub fn write(name: &str, about: &str, k: &Pack) -> Result<Vec<u8>, String> {
    let mut pack = generic(k);
    let styles = std::mem::take(&mut pack.styles);
    pack.styles = styles.iter().map(|s| StyleFile { kind: s.kind.clone(), file: s.file.clone(), data: String::new() }).collect();
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 80 { return Err("A template's name has 1 to 80 characters.".into()) }
    let saved = Saved { format: 1, name: n.into(), about: about.trim().chars().take(400).collect(), pack };
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let er = |x: zip::result::ZipError| x.to_string();
    z.start_file("template.json", opt).map_err(er)?;
    z.write_all(serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?.as_bytes()).map_err(|e| e.to_string())?;
    for s in &styles {
        let b = crate::io::table::unbase64(&s.data).ok_or(crate::io::ooxml::DAMAGED)?;
        z.start_file(format!("style.{}", s.kind), opt).map_err(er)?;
        z.write_all(&b).map_err(|e| e.to_string())?;
    }
    Ok(z.finish().map_err(er)?.into_inner())
}

/// Reads a template file; `styles` also reads the style files' bytes (the gallery needs only the rest).
pub fn read<R: Read + Seek>(r: R, styles: bool) -> Result<Saved, String> {
    let bad = "That file is not a Datum Plan report template, or it is damaged.";
    let mut z = zip::ZipArchive::new(r).map_err(|_| bad.to_string())?;
    let mut s = String::new();
    z.by_name("template.json").map_err(|_| bad.to_string())?.take(4 << 20).read_to_string(&mut s).map_err(|_| bad.to_string())?;
    let mut t: Saved = serde_json::from_str(&s).map_err(|_| bad.to_string())?;
    if t.name.trim().is_empty() { t.name = t.pack.name.clone() }
    t.pack.narr.clear();
    t.pack.items.retain(|i| CATALOGUE.iter().any(|c| c.key == i.kind));
    t.pack.items.truncate(MAX_ITEMS);
    t.pack.styles.retain(|s| matches!(s.kind.as_str(), "pptx" | "docx"));
    if styles {
        for st in &mut t.pack.styles {
            let mut b = vec![];
            let Ok(f) = z.by_name(&format!("style.{}", st.kind)) else { continue };
            f.take((MAX_STYLE / 4 * 3 + 16) as u64).read_to_end(&mut b).map_err(|_| bad.to_string())?;
            st.data = crate::io::sheetbook::base64(&b);
        }
        t.pack.styles.retain(|s| !s.data.is_empty() && s.data.len() <= MAX_STYLE);
    }
    Ok(t)
}

/// A file name for a template's name (letters, digits, spaces and - _ . kept).
pub fn file_name(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() || " -_.()".contains(c) { c } else { '-' }).take(80).collect();
    format!("{}.{EXT}", if s.trim_matches(['.', ' ']).is_empty() { "Template".into() } else { s.trim_matches(['.', ' ']).to_string() })
}

/// A new pack named `name` from a saved template.
pub fn pack_of(t: &Saved, name: &str) -> Pack { Pack { name: name.into(), template: String::new(), ..t.pack.clone() } }
