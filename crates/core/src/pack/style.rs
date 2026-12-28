//! Company styles: a pack may take the company's own presentation (.pptx, .potx) and document
//! (.docx, .dotx) as its style. The files are kept in the pack (base64; the window sees only their
//! names) and changed only by `Op::PackStyle`; the writers read them (io/pptx.rs, io/docx.rs
//! `Company`) and fall back to the built-in look for anything a file lacks. `load` says in the
//! preview what each file gives.
use super::*;

/// What a company style file gives: what was used, what the built-in look supplies, the look of its
/// theme and the {placeholders} in its own text.
#[derive(Serialize, Debug, Clone)]
pub struct Uses { pub file: String, pub kind: String, pub used: Vec<String>, pub missing: Vec<String>,
    /// Item placeholders standing alone in a paragraph of the template's own text (placed there).
    #[serde(skip_serializing_if = "Vec::is_empty")] pub alone: Vec<String> }

/// The kind of a style file by its name: "pptx" (.pptx, .potx) or "docx" (.docx, .dotx).
pub fn kind_of(file: &str) -> Option<&'static str> {
    let ext = file.rsplit('.').next()?.to_ascii_lowercase();
    match ext.as_str() { "pptx" | "potx" | "pptm" | "potm" => Some("pptx"), "docx" | "dotx" | "docm" | "dotm" => Some("docx"), _ => None }
}

/// Reads a style file: what it gives, its look and the placeholders in its own text; an error says why it cannot be used.
pub fn inspect(kind: &str, file: &str, b: &[u8]) -> Result<(Uses, &'static Look, Vec<String>), String> {
    let (used, missing, look, names, alone) = match kind {
        "pptx" => { let c = crate::io::pptx::Company::read(b)?; (c.used, c.missing, c.look, c.names, c.alone) }
        "docx" => { let c = crate::io::docx::Company::read(b)?; (c.used, c.missing, c.look, c.names, c.alone) }
        _ => return Err("A company style is a presentation (.pptx, .potx) or a document (.docx, .dotx).".into()),
    };
    Ok((Uses { file: file.into(), kind: kind.into(), used, missing, alone }, look, names))
}

/// Fills in the bytes of style files sent without them (the window's copy) from the pack as saved.
pub(super) fn with_data(st: &mut Vec<StyleFile>, saved: &[StyleFile]) {
    for s in st.iter_mut().filter(|s| s.data.is_empty()) {
        if let Some(x) = saved.iter().find(|x| x.kind == s.kind && x.file == s.file) { s.data = x.data.clone() }
    }
    st.retain(|s| !s.data.is_empty());
}

/// The pack's style files read for the deck: their bytes for the writers, what each gives (or why it
/// cannot be used, then the built-in look) and the placeholders in their own text.
pub(super) fn load(k: &Pack, d: &mut Deck) -> Vec<String> {
    let mut names = vec![];
    for s in &k.styles {
        let got = crate::io::table::unbase64(&s.data).ok_or_else(|| crate::io::ooxml::DAMAGED.to_string()).and_then(|b| inspect(&s.kind, &s.file, &b).map(|i| (b, i)));
        match got {
            Ok((b, (u, look, n))) => {
                if d.own.is_none() || s.kind == "pptx" { d.own = Some(look) }
                d.uses.push(u);
                names.extend(n);
                d.styles.push((s.kind.clone(), b));
            }
            Err(e) => d.notes.push(format!("{}: {e} The built-in look is used instead.", s.file)), // i18n
        }
    }
    names
}

/// Sets (or with empty `data`, removes) the company style of `kind` of pack `pack` (behind `Op::PackStyle`):
/// the file must be one the writers can read.
pub fn set(p: &mut Project, pack: &str, kind: &str, file: &str, data: &str) -> Result<(), String> {
    let k = p.packs.iter_mut().find(|x| same(&x.name, pack)).ok_or("Save the report pack first.")?;
    if !matches!(kind, "pptx" | "docx") { return Err("A company style is a presentation (.pptx, .potx) or a document (.docx, .dotx).".into()) }
    k.styles.retain(|s| s.kind != kind);
    if data.is_empty() { return Ok(()) }
    if data.len() > MAX_STYLE { return Err("That template is too large; choose one under 12 MB.".into()) }
    let b = crate::io::table::unbase64(data).ok_or(crate::io::ooxml::DAMAGED)?;
    inspect(kind, file, &b)?;
    let file: String = file.rsplit(['/', '\\']).next().unwrap_or(file).chars().take(120).collect();
    k.styles.push(StyleFile { kind: kind.into(), file, data: data.into() });
    k.styles.sort_by(|a, b| b.kind.cmp(&a.kind));
    Ok(())
}
