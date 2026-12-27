//! .mpp files: the binary plan files of other scheduling programs, as their 2007 and later releases
//! save them. Read only: Datum Plan never writes .mpp; a plan read from one is saved as a .dplan and
//! goes back out as Project XML, XER or another open format.
//!
//! The container is a compound file (see `cfb`). The layout of the streams inside it is not
//! published; what is read here was learned by comparing files with the Project XML the same
//! program saves of the same plan:
//! - The project storage is named "   1NN" (NN the file format: 14 for the 2010 and later releases).
//!   Its "Props" stream holds the project's properties, and one field map per table.
//! - A property block: u32 size, u32 size, u32, u32 count, then per entry u32 length, u32 key, u32
//!   (a type hint) and the bytes.
//! - A field map (property 0x03000000 + n): 28-byte entries, u32 bit mask, u16 offset in the fixed
//!   record, u16, u32 where the value lives (0x0A: the fixed record; 0x04, 0x06: the variable data;
//!   others: bits of the record's meta item), u32 field ID (the same numbers Project XML uses as
//!   FieldID: 0x0B4… task, 0x0C4… resource, 0x0D4… calendar, 0x0E4… link, 0x0F4… assignment),
//!   u32, u16 type, u16 size, u32.
//! - Each table ("TBkndTask", "TBkndRsc", "TBkndCal", "TBkndAssn", "TBkndCons") has FixedMeta and
//!   FixedData (u32 magic 0xFADFADBA, u32, u32 count, u32 data size, then one item per record: u16
//!   flags (4: deleted), u16, u32 offset of the record in FixedData, then one bit per field map
//!   entry) and VarMeta and Var2Data (magic, u32, u32 count, three u32, then 12-byte entries: u32
//!   unique ID, u32 offset in Var2Data, u32 field ID; at the offset a u32 length and the value).
//! - Dates are u32: the low 16 bits the time in tenths of a minute, the high 16 bits days after
//!   1983-12-31; 0xFFFFFFFF is no date. Durations are tenths of a minute, work is thousandths of a
//!   minute (f64), units and maximum units are hundredths of a percent (f64: 10000 = 100%), text
//!   is UTF-16 ending in 0 and notes are rich text.
use super::cfb::Cfb;
use crate::cal::{at, date_of};
use crate::model::*;
use chrono::NaiveDate;
use std::collections::HashMap;

pub const PROTECTED: &str = "This file is protected. Open it in the program that made it and save it as XML, then import the XML."; // i18n
pub const OLDER: &str = "This .mpp file is from an older version. Save it as XML in the program that made it, then import the XML."; // i18n
const MAGIC: u32 = 0xFADF_ADBA;
/// The file format the layout below was checked on.
const CHECKED: u32 = 14;

fn u16_at(d: &[u8], o: usize) -> Option<u16> { Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?)) }
fn u32_at(d: &[u8], o: usize) -> Option<u32> { Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?)) }
fn f64_at(d: &[u8], o: usize) -> Option<f64> { Some(f64::from_le_bytes(d.get(o..o + 8)?.try_into().ok()?)).filter(|x| x.is_finite()) }

/// A property block: key → bytes (the first entry of a key wins).
pub(crate) fn props(b: &[u8]) -> Option<HashMap<u32, &[u8]>> {
    let n = u32_at(b, 12)? as usize;
    if n > b.len() / 12 { return None }
    let (mut o, mut out) = (16usize, HashMap::new());
    for _ in 0..n {
        let len = u32_at(b, o)? as usize;
        let key = u32_at(b, o + 4)?;
        let v = b.get(o + 12..(o + 12).checked_add(len)?)?;
        out.entry(key).or_insert(v);
        o += 12 + len;
    }
    Some(out)
}

/// Where a field is: in the fixed record (offset, size) or in the variable data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Loc { Fixed(usize, usize), Var }

/// A table's field map: field ID → where it is.
pub(crate) fn field_map(b: &[u8]) -> HashMap<u32, Loc> {
    b.as_chunks::<28>().0.iter().filter_map(|e| {
        let (off, cat, fid, size) = (u16_at(e, 4)? as usize, u32_at(e, 8)?, u32_at(e, 12)?, u16_at(e, 22)? as usize);
        Some((fid, match cat { 0x0A => Loc::Fixed(off, size), 0x04 | 0x06 => Loc::Var, _ => return None }))
    }).collect()
}

/// One table: its records (fixed part) and the variable data by (unique ID, field ID).
#[derive(Default)]
pub(crate) struct Table { pub recs: Vec<Vec<u8>>, pub var: HashMap<(u32, u32), Vec<u8>>, pub map: HashMap<u32, Loc> }

impl Table {
    /// From the streams FixedMeta, FixedData, VarMeta and Var2Data (missing ones are empty).
    pub fn read(fmeta: &[u8], fdata: &[u8], vmeta: &[u8], vdata: &[u8], map: HashMap<u32, Loc>) -> Result<Table, String> {
        let bad = || "The .mpp file is damaged: a table cannot be read.".to_string(); // i18n
        let mut t = Table { map, ..Default::default() };
        if !fmeta.is_empty() {
            if u32_at(fmeta, 0) != Some(MAGIC) { return Err(bad()) }
            let n = u32_at(fmeta, 8).ok_or_else(bad)? as usize;
            if let Some(isz) = fmeta.len().saturating_sub(16).checked_div(n) {
                if isz < 8 { return Err(bad()) }
                let items: Vec<(u16, usize)> = (0..n).filter_map(|k| Some((u16_at(fmeta, 16 + k * isz)?, u32_at(fmeta, 20 + k * isz)? as usize))).collect();
                let mut offs: Vec<usize> = items.iter().map(|x| x.1).collect();
                offs.sort_unstable();
                offs.dedup();
                for &(flags, off) in &items {
                    if flags & 4 != 0 || off >= fdata.len() { continue }
                    let end = offs.iter().copied().find(|&x| x > off).unwrap_or(fdata.len()).min(fdata.len());
                    t.recs.push(fdata[off..end].to_vec());
                }
            }
        }
        if !vmeta.is_empty() {
            if u32_at(vmeta, 0) != Some(MAGIC) { return Err(bad()) }
            let n = (u32_at(vmeta, 8).ok_or_else(bad)? as usize).min(vmeta.len() / 12);
            for k in 0..n {
                let (Some(uid), Some(off), Some(fid)) = (u32_at(vmeta, 24 + 12 * k), u32_at(vmeta, 28 + 12 * k), u32_at(vmeta, 32 + 12 * k)) else { break };
                let Some(len) = u32_at(vdata, off as usize) else { continue };
                let Some(v) = vdata.get(off as usize + 4..(off as usize + 4).saturating_add(len as usize)) else { continue };
                t.var.entry((uid, fid)).or_insert_with(|| v.to_vec());
            }
        }
        Ok(t)
    }

    /// A field's bytes for a record with unique ID `uid`.
    pub fn get<'a>(&'a self, rec: &'a [u8], uid: u32, fid: u32) -> Option<&'a [u8]> {
        match self.map.get(&fid) {
            Some(Loc::Fixed(o, n)) => rec.get(*o..o + n),
            _ => self.var.get(&(uid, fid)).map(Vec::as_slice),
        }
    }
    pub fn u32(&self, rec: &[u8], uid: u32, fid: u32) -> Option<u32> { self.get(rec, uid, fid).and_then(|b| u32_at(b, 0)) }
    pub fn u16(&self, rec: &[u8], uid: u32, fid: u32) -> Option<u16> { self.get(rec, uid, fid).and_then(|b| u16_at(b, 0)) }
    pub fn f64(&self, rec: &[u8], uid: u32, fid: u32) -> Option<f64> { self.get(rec, uid, fid).and_then(|b| f64_at(b, 0)) }
    pub fn text(&self, rec: &[u8], uid: u32, fid: u32) -> Option<String> { self.get(rec, uid, fid).map(utf16).filter(|s| !s.is_empty()) }
    pub fn when(&self, rec: &[u8], uid: u32, fid: u32) -> Option<i64> { self.u32(rec, uid, fid).and_then(instant) }
}

/// UTF-16 text up to its first 0.
pub(crate) fn utf16(b: &[u8]) -> String {
    let w: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&w)
}

/// A date and time (see the module notes) as minutes since 1970; None for no date.
pub(crate) fn instant(v: u32) -> Option<i64> {
    let (time, day) = ((v & 0xFFFF) as i64, (v >> 16) as i64);
    if v == u32::MAX || day == 0xFFFF || time > 14400 { return None }
    Some(at(NaiveDate::from_ymd_opt(1983, 12, 31)?) + day * 1440 + time / 10)
}

/// Rich text as plain text: groups that are not text (fonts, colours, generator…) are skipped.
pub(crate) fn rtf_text(r: &[u8]) -> String {
    if !r.starts_with(b"{\\rtf") { return utf16(r) }
    let (mut out, mut i, mut skip, mut stack, mut uc, mut pending) = (String::new(), 0usize, false, vec![], 1usize, 0usize);
    while i < r.len() {
        let c = r[i];
        i += 1;
        match c {
            b'{' => stack.push(skip),
            b'}' => skip = stack.pop().unwrap_or(false),
            0..=0x1F => {}
            b'\\' => {
                let Some(&n) = r.get(i) else { break };
                if n == b'\'' {
                    let hex = r.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
                    i += 3;
                    if let Some(h) = hex.filter(|_| !skip) { if pending > 0 { pending -= 1 } else { out.push_str(&crate::doc::decode_text(vec![h])) } }
                    continue;
                }
                if !n.is_ascii_alphabetic() {
                    i += 1;
                    match n { b'*' => skip = true, b'\\' | b'{' | b'}' if !skip => out.push(n as char), b'~' if !skip => out.push(' '), _ => {} }
                    continue;
                }
                let s = i;
                while r.get(i).is_some_and(|x| x.is_ascii_alphabetic()) { i += 1 }
                let word = std::str::from_utf8(&r[s..i]).unwrap_or("");
                let p0 = i;
                if r.get(i) == Some(&b'-') { i += 1 }
                while r.get(i).is_some_and(|x| x.is_ascii_digit()) { i += 1 }
                let param: Option<i64> = std::str::from_utf8(&r[p0..i]).ok().and_then(|x| x.parse().ok());
                if r.get(i) == Some(&b' ') { i += 1 }
                match word {
                    "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "header" | "footer" | "listtable" | "listoverridetable" | "themedata" | "datastore" | "latentstyles" | "object" => skip = true,
                    "par" | "line" if !skip => out.push('\n'),
                    "tab" if !skip => out.push('\t'),
                    "uc" => uc = param.unwrap_or(1).clamp(0, 8) as usize,
                    "u" if !skip => {
                        let v = param.unwrap_or(0);
                        out.extend(char::from_u32((if v < 0 { v + 65536 } else { v }) as u32));
                        pending = uc;
                    }
                    _ => {}
                }
            }
            _ if skip => {}
            _ if pending > 0 => pending -= 1,
            _ => out.push_str(&crate::doc::decode_text(vec![c])),
        }
    }
    out.trim_end_matches(['\n', '\r']).to_string()
}

/// A Project XML duration format code (the files use the same codes) as the unit Datum Plan shows
/// and whether the duration is elapsed. Codes from 35 are the same units, marked estimated.
pub(crate) fn unit(code: u16) -> (Unit, bool) {
    let c = if code >= 35 { code - 32 } else { code };
    let u = match c { 3 | 4 => Unit::M, 5 | 6 => Unit::H, 9 | 10 => Unit::W, 11 | 12 => Unit::Mo, _ => Unit::D };
    (u, matches!(code, 4 | 6 | 8 | 10 | 12))
}

// Field IDs (Project XML numbering).
const T_ID: u32 = 0x0B40_0017;
const T_UID: u32 = 0x0B40_0056;
const T_NAME: u32 = 0x0B40_000E;
const T_NOTES: u32 = 0x0B40_000F;
const T_LEVEL: u32 = 0x0B40_00F9;
const T_DUR: u32 = 0x0B40_001D;
const T_DURFMT: u32 = 0x0B40_00B5;
const T_START: u32 = 0x0B40_0023;
const T_FINISH: u32 = 0x0B40_0024;
const T_CTYPE: u32 = 0x0B40_0011;
const T_CDATE: u32 = 0x0B40_0012;
const T_PCT: u32 = 0x0B40_0020;
const T_ASTART: u32 = 0x0B40_0029;
const T_AFINISH: u32 = 0x0B40_002A;
const T_DEADLINE: u32 = 0x0B40_01B5;
const T_ACCRUAL: u32 = 0x0B40_00C8;
/// Baseline 0: work, duration, start, finish; Baselines 1–10: the first field of each (start,
/// then finish, two values, duration five on).
const T_BL0: (u32, u32, u32, u32) = (0x0B40_0001, 0x0B40_001B, 0x0B40_002B, 0x0B40_002C);
const T_BL: [u32; 10] = [0x0B40_01E2, 0x0B40_01ED, 0x0B40_01F8, 0x0B40_0203, 0x0B40_020E, 0x0B40_0220, 0x0B40_022B, 0x0B40_0236, 0x0B40_0241, 0x0B40_024C];
const R_UID: u32 = 0x0C40_001B;
const R_NAME: u32 = 0x0C40_0001;
const R_INITIALS: u32 = 0x0C40_0002;
const R_MAX: u32 = 0x0C40_0004;
const R_CAL: u32 = 0x0C40_0038;
const C_UID: u32 = 0x0D40_0009;
const C_BASE: u32 = 0x0D40_0006;
const C_NAME: u32 = 0x0D40_0001;
const C_HOURS: u32 = 0x0D40_0008;
const L_UID: u32 = 0x0E40_0000;
const L_PRED: u32 = 0x0E40_0002;
const L_SUCC: u32 = 0x0E40_0005;
const L_TYPE: u32 = 0x0E40_0007;
const L_LAG: u32 = 0x0E40_0009;
const L_LAGFMT: u32 = 0x0E40_000A;
const A_UID: u32 = 0x0F40_0000;
const A_TASK: u32 = 0x0F40_0001;
const A_RES: u32 = 0x0F40_0002;
const A_UNITS: u32 = 0x0F40_0007;
// Project properties.
const P_START: u32 = 0x0240_0002;
const P_TITLE: u32 = 0x0240_0008;
const P_CAL: u32 = 0x0240_000E;
const P_SYMBOL: u32 = 0x0240_0010;
const P_AFTER: u32 = 0x0240_0011;
const P_DIGITS: u32 = 0x0240_0012;
const P_DAYMIN: u32 = 0x0240_001D;
const P_GUID: u32 = 0x0240_0029;
const P_CODE: u32 = 0x0240_13BB;

/// Custom task fields by kind: (key prefix, field IDs of 1, 2, …).
fn custom_ids() -> Vec<(&'static str, Vec<u32>)> {
    let t = 0x0B40_0000;
    let r = |a: u32, b: u32| (a..=b).map(|x| t + x).collect::<Vec<u32>>();
    let mut text: Vec<u32> = [0x33, 0x36, 0x39, 0x3C, 0x3F, 0x42, 0x43, 0x44, 0x45, 0x46].map(|x| t + x).to_vec();
    text.extend(r(0x13D, 0x150));
    let mut num = r(0x57, 0x5B);
    num.extend(r(0x12E, 0x13C));
    let mut dur = r(0x67, 0x69);
    dur.extend(r(0x113, 0x119));
    vec![("text", text), ("number", num), ("duration", dur), ("date", r(0x109, 0x112)),
        ("start", [0x34, 0x37, 0x3A, 0x3D, 0x40].map(|x| t + x).to_vec()), ("finish", [0x35, 0x38, 0x3B, 0x3E, 0x41].map(|x| t + x).to_vec())]
}

/// The file format of the project storage ("   114" → 14) and the storage's name.
fn format_of(c: &Cfb) -> Option<(u32, String)> {
    c.entries.iter().filter(|e| !e.stream && !e.path.contains('/')).find_map(|e| Some((e.path.strip_prefix("   1")?.parse().ok()?, e.path.clone())))
}

/// What a .mpp file gave: the plan, the import notes and each task's start and finish as the file
/// states them (uid → "YYYY-MM-DD HH:MM"), to compare with Datum Plan's.
pub type Read = (Project, Vec<String>, HashMap<u32, (String, String)>);

/// Reads a .mpp file. `file` is its name (the plan's name when it has no title).
pub fn read(bytes: &[u8], file: &str) -> Result<Read, String> {
    let c = Cfb::open(bytes).map_err(|e| format!("This is not a .mpp file Datum Plan can read: {e}"))?;
    if ["EncryptedPackage", "EncryptionInfo", "\u{6}DataSpaces"].iter().any(|s| c.has(s)) { return Err(PROTECTED.into()) }
    let Some((ver, store)) = format_of(&c) else {
        return Err(if c.entries.iter().any(|e| e.path.starts_with("   ")) { OLDER.into() } else { "This file holds no plan Datum Plan can read.".into() }); // i18n
    };
    if ver < 12 { return Err(OLDER.into()) }
    let mut notes = vec![];
    if ver != CHECKED { notes.push(format!("The file is in .mpp format {ver}; Datum Plan was checked on format {CHECKED}. Compare a few dates with the program that made it.")) } // i18n
    let s = |p: &str| c.read(&format!("{store}/{p}")).unwrap_or_default();
    let props_raw = s("Props");
    let pr = props(&props_raw).ok_or(PROTECTED)?;
    // The field maps, by the table their field IDs belong to.
    let mut maps: HashMap<u32, HashMap<u32, Loc>> = HashMap::new();
    for (k, v) in &pr {
        if k >> 24 != 3 { continue }
        let m = field_map(v);
        if let Some(cls) = m.keys().next().map(|f| f >> 20) { maps.entry(cls).or_insert(m); }
    }
    let table = |name: &str, cls: u32| Table::read(&s(&format!("{name}/FixedMeta")), &s(&format!("{name}/FixedData")), &s(&format!("{name}/VarMeta")), &s(&format!("{name}/Var2Data")), maps.get(&cls).cloned().unwrap_or_default());
    let tasks = table("TBkndTask", 0xB4)?;
    if !tasks.map.contains_key(&T_UID) { return Err("This .mpp file cannot be read: its task table is laid out in a way Datum Plan does not know. Save it as XML in the program that made it, then import the XML.".into()) }
    let (res, cals, links, asn) = (table("TBkndRsc", 0xC4)?, table("TBkndCal", 0xD4)?, table("TBkndCons", 0xE4)?, table("TBkndAssn", 0xF4)?);

    // The project.
    let pget = |k: u32| pr.get(&k).copied();
    let title = pget(P_TITLE).map(utf16).filter(|s| !s.is_empty()).unwrap_or_else(|| file.trim_end_matches(".mpp").trim_end_matches(".MPP").to_string());
    let start = pget(P_START).and_then(|b| u32_at(b, 0)).and_then(instant).map(date_of).unwrap_or_else(|| chrono::Local::now().date_naive());
    let mut p = Project::new(if title.is_empty() { "Imported project" } else { &title }, start);
    (p.opts.keep_started, p.opts.keep_unstarted) = (true, true);
    if let Some(m) = pget(P_DAYMIN).and_then(|b| u32_at(b, 0)).filter(|m| (60..=1440).contains(m)) { p.day_min = m as i64 }
    if let Some(sym) = pget(P_SYMBOL).map(utf16).filter(|s| !s.is_empty()) { p.currency.symbol = sym }
    if let Some(code) = pget(P_CODE).map(utf16).filter(|s| s.len() == 3) { p.currency.code = code }
    if let Some(d) = pget(P_DIGITS).and_then(|b| u16_at(b, 0)).filter(|d| *d <= 4) { p.currency.decimals = d as u8 }
    if let Some(a) = pget(P_AFTER).and_then(|b| u16_at(b, 0)) { p.currency.after = a == 1 || a == 3 }

    // Calendars: base calendars by name; a resource's calendar names its base calendar.
    let mut cal_name: HashMap<u32, String> = HashMap::new();
    let mut base_of: HashMap<u32, u32> = HashMap::new();
    let mut list: Vec<Calendar> = vec![];
    let mut own_hours = 0;
    for r in &cals.recs {
        let Some(uid) = cals.u32(r, 0, C_UID) else { continue };
        let base = cals.u32(r, uid, C_BASE).unwrap_or(u32::MAX);
        if base != u32::MAX { base_of.insert(uid, base); continue }
        let mut name = cals.text(r, uid, C_NAME).unwrap_or_default();
        if name.is_empty() || list.iter().any(|x| x.name == name) { name = format!("Calendar {uid}") }
        own_hours += cals.get(r, uid, C_HOURS).is_some_and(|b| !b.is_empty()) as usize;
        cal_name.insert(uid, name.clone());
        list.push(Calendar::standard(&name));
    }
    if !list.is_empty() {
        p.calendars = list;
        if let Some(n) = pget(P_CAL).map(utf16).filter(|n| p.calendars.iter().any(|c| c.name == *n)) { p.calendar = n } else { p.calendar = p.calendars[0].name.clone() }
    }
    let cal_of = |uid: u32| cal_name.get(&uid).or_else(|| base_of.get(&uid).and_then(|b| cal_name.get(b))).cloned();

    // Tasks, in ID order; the project's own summary task (outline level 0) is left out.
    let customs = custom_ids();
    let mut rows: Vec<(u32, Task)> = vec![];
    let mut want = HashMap::new();
    let mut late_bl = 0usize;
    let txt = |t: i64| format!("{} {:02}:{:02}", date_of(t).format("%Y-%m-%d"), t.rem_euclid(1440) / 60, t.rem_euclid(60));
    for r in &tasks.recs {
        let Some(uid) = tasks.u32(r, 0, T_UID) else { continue };
        let level = tasks.u16(r, uid, T_LEVEL).unwrap_or(1);
        if uid == 0 || level == 0 { continue }
        let (u, elapsed) = unit(tasks.u16(r, uid, T_DURFMT).unwrap_or(7));
        let date = |f| tasks.when(r, uid, f).map(date_of);
        let constraint = tasks.u16(r, uid, T_CTYPE).and_then(|k| super::mspdi::CONS.get(k as usize).copied()).unwrap_or_default();
        let mut k = Task {
            uid, name: tasks.text(r, uid, T_NAME).unwrap_or_default(), level: level.saturating_sub(1).min(250) as u8,
            dur: tasks.u32(r, uid, T_DUR).map_or(0, |d| (d as i32).max(0) as i64 / 10), unit: u, elapsed,
            constraint, deadline: date(T_DEADLINE),
            pct: tasks.u16(r, uid, T_PCT).map_or(0.0, |x| x.min(100) as f64),
            act_start: date(T_ASTART), act_finish: date(T_AFINISH),
            accrual: match tasks.u16(r, uid, T_ACCRUAL) { Some(1) => Accrual::Start, Some(3) => Accrual::End, _ => Accrual::Prorated },
            notes: tasks.get(r, uid, T_NOTES).map(rtf_text).unwrap_or_default(),
            ..Default::default()
        };
        // A constraint date: a finish constraint at 00:00 is the end of the day before (as in Project XML).
        if !matches!(constraint, Constraint::ASAP | Constraint::ALAP) {
            if let Some(t) = tasks.when(r, uid, T_CDATE) {
                let fin = matches!(constraint, Constraint::MFO | Constraint::FNET | Constraint::FNLT) && t.rem_euclid(1440) == 0;
                k.cdate = Some(date_of(if fin { t - 1 } else { t }));
            }
        }
        for (pre, ids) in &customs {
            for (n, &f) in ids.iter().enumerate() {
                let Some(b) = tasks.var.get(&(uid, f)) else { continue };
                let v = match *pre {
                    "text" => Some(utf16(b).trim().to_string()).filter(|s| !s.is_empty()).map(serde_json::Value::from),
                    "number" => f64_at(b, 0).map(serde_json::Value::from),
                    "duration" => u32_at(b, 0).map(|d| serde_json::Value::from((d as i32 / 10) as i64)),
                    _ => u32_at(b, 0).and_then(instant).map(|t| serde_json::Value::from(date_of(t).to_string())),
                };
                if let Some(v) = v { k.custom.insert(format!("{pre}{}", n + 1), v); }
            }
        }
        // Baselines: dates, duration and (Baseline 0) work.
        let bl = |s: u32, f: u32, d: u32, w: Option<u32>| -> Option<Baseline> {
            let (start, finish) = (tasks.when(r, uid, s)?, tasks.when(r, uid, f)?);
            Some(Baseline { start, finish, dur: tasks.u32(r, uid, d).map_or(0, |x| (x as i32).max(0) as i64 / 10), cost: 0.0, work: w.and_then(|w| tasks.f64(r, uid, w)).map(|x| x / 1000.0), res: vec![] })
        };
        if let Some(b) = bl(T_BL0.2, T_BL0.3, T_BL0.1, Some(T_BL0.0)) { k.bls.insert(0, b); }
        for (n, &f) in T_BL.iter().enumerate() {
            if let Some(b) = bl(f, f + 1, f + 5, None) { k.bls.insert(n as u8 + 1, b); late_bl += 1; }
        }
        if let (Some(s), Some(f)) = (tasks.when(r, uid, T_START), tasks.when(r, uid, T_FINISH)) { want.insert(uid, (txt(s), txt(f))); }
        rows.push((tasks.u32(r, uid, T_ID).unwrap_or(u32::MAX), k));
    }
    rows.sort_by_key(|x| x.0);
    p.tasks = rows.into_iter().map(|x| x.1).collect();

    // Links: the successor holds them.
    let idx: HashMap<u32, usize> = p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect();
    let mut missing = 0;
    for r in &links.recs {
        let Some(lu) = links.u32(r, 0, L_UID) else { continue };
        let (Some(pred), Some(succ)) = (links.u32(r, lu, L_PRED), links.u32(r, lu, L_SUCC)) else { continue };
        let (Some(&i), true) = (idx.get(&succ), idx.contains_key(&pred)) else { missing += 1; continue };
        let fmt = links.u16(r, lu, L_LAGFMT).unwrap_or(7);
        let kind = links.u16(r, lu, L_TYPE).and_then(|k| super::mspdi::LINKS.get(k as usize).copied()).unwrap_or(LinkType::FS);
        let lag = links.u32(r, lu, L_LAG).map_or(0, |l| l as i32 as i64 / 10);
        p.tasks[i].preds.push(Link { pred, kind, lag, pct: matches!(fmt, 19 | 20 | 51 | 52), elapsed: matches!(fmt, 4 | 6 | 8 | 10 | 12 | 36 | 38 | 40 | 42 | 44) });
    }
    // Resources and assignments.
    for r in &res.recs {
        let Some(uid) = res.u32(r, 0, R_UID) else { continue };
        let Some(name) = res.text(r, uid, R_NAME).filter(|_| uid != 0) else { continue };
        p.resources.push(Resource {
            uid, name, initials: res.text(r, uid, R_INITIALS).unwrap_or_default(),
            max: res.f64(r, uid, R_MAX).map_or(1.0, |m| m / 10000.0),
            cal: res.u32(r, uid, R_CAL).and_then(cal_of).filter(|c| *c != p.calendar),
            ..Default::default()
        });
    }
    if p.resources.iter().any(|r| r.cal.is_some()) { p.opts.res_cals = true }
    for r in &asn.recs {
        let Some(au) = asn.u32(r, 0, A_UID) else { continue };
        let (Some(tu), Some(ru)) = (asn.u32(r, au, A_TASK), asn.u32(r, au, A_RES)) else { continue };
        let Some(&i) = idx.get(&tu) else { continue };
        p.tasks[i].res.push(Assign { res: ru, units: asn.f64(r, au, A_UNITS).map_or(1.0, |u| u / 10000.0), ..Default::default() });
    }
    if missing > 0 { notes.push(format!("{missing} links point to tasks that are not in the file; they were left out.")) } // i18n
    if own_hours > 0 { notes.push(format!("{own_hours} calendars have working times of their own, which Datum Plan does not read from .mpp files yet: they use the standard week (Monday to Friday, 8:00 to 17:00).")) } // i18n
    if late_bl > 0 { notes.push(format!("{late_bl} values of Baselines 1 to 10 were read with their dates and durations; their work and cost were not.")) } // i18n
    notes.push("Not read from .mpp files yet: calendar exceptions, task calendars, resource types and rates, work contours, custom field names, flag and cost fields, manually scheduled and inactive tasks, and the status date. If the plan uses them, save it as XML in the program that made it and import the XML.".into()); // i18n
    notes.push("Datum Plan reads .mpp files but never writes them: the plan is saved as a .dplan, and goes back as Project XML, XER or another format (File › Export).".into()); // i18n
    p.normalize();
    // The project's GUID (as Project XML writes it), else its title: how a newer file from the same source is known.
    let guid = pget(P_GUID).filter(|g| g.len() == 16 && g.iter().any(|&b| b != 0)).map(|g| {
        let h = |r: std::ops::Range<usize>, rev: bool| { let mut v = g[r].to_vec(); if rev { v.reverse() } v.iter().map(|b| format!("{b:02X}")).collect::<String>() };
        format!("{}-{}-{}-{}-{}", h(0..4, true), h(4..6, true), h(6..8, true), h(8..10, false), h(10..16, false))
    });
    p.carry = crate::carry::Shared::new(crate::carry::Carry { id: guid.unwrap_or(title), ..Default::default() });
    Ok((p, notes, want))
}

#[cfg(test)]
pub(crate) mod t {
    use super::*;

    /// A property block of `(key, bytes)`.
    pub fn props_block(v: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut b = vec![0u8; 16];
        b[12..16].copy_from_slice(&(v.len() as u32).to_le_bytes());
        for (k, d) in v { b.extend((d.len() as u32).to_le_bytes()); b.extend(k.to_le_bytes()); b.extend(0u32.to_le_bytes()); b.extend(d) }
        let n = (b.len() as u32 - 4).to_le_bytes();
        b[..4].copy_from_slice(&n);
        b[4..8].copy_from_slice(&n);
        b
    }
    /// A field map: (field ID, Some((offset, size)) in the fixed record, or None: variable data).
    pub fn map_block(v: &[(u32, Option<(u16, u16)>)]) -> Vec<u8> {
        v.iter().flat_map(|(f, loc)| {
            let mut e = vec![0u8; 28];
            let (off, cat, sz) = match loc { Some((o, s)) => (*o, 0x0Au32, *s), None => (0xFFFF, 0x06, 4) };
            e[4..6].copy_from_slice(&off.to_le_bytes());
            e[8..12].copy_from_slice(&cat.to_le_bytes());
            e[12..16].copy_from_slice(&f.to_le_bytes());
            e[22..24].copy_from_slice(&sz.to_le_bytes());
            e
        }).collect()
    }
    /// FixedMeta and FixedData for records (a deleted one where `None`).
    pub fn fixed_block(recs: &[Option<Vec<u8>>]) -> (Vec<u8>, Vec<u8>) {
        let (mut meta, mut data) = (vec![], vec![]);
        for x in [MAGIC, 4, recs.len() as u32, 0] { meta.extend(x.to_le_bytes()) }
        for r in recs {
            let mut item = vec![0u8; 12];
            item[0] = if r.is_some() { 0 } else { 4 };
            item[4..8].copy_from_slice(&(data.len() as u32).to_le_bytes());
            meta.extend(item);
            data.extend(r.clone().unwrap_or_else(|| vec![0xFF; 16]));
        }
        let n = (data.len() as u32).to_le_bytes();
        meta[12..16].copy_from_slice(&n);
        (meta, data)
    }
    /// VarMeta and Var2Data for (unique ID, field ID, value).
    pub fn var_block(v: &[(u32, u32, Vec<u8>)]) -> (Vec<u8>, Vec<u8>) {
        let (mut meta, mut data) = (vec![], vec![]);
        for x in [MAGIC, 0, v.len() as u32, 0, 0, 0] { meta.extend(x.to_le_bytes()) }
        for (u, f, b) in v {
            for x in [*u, data.len() as u32, *f] { meta.extend(x.to_le_bytes()) }
            data.extend((b.len() as u32).to_le_bytes());
            data.extend(b);
        }
        (meta, data)
    }
    pub fn w16(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect() }
    /// A packed date: days after 1983-12-31 and the time in minutes.
    pub fn when(y: i32, m: u32, d: u32, min: u32) -> u32 {
        let days = (NaiveDate::from_ymd_opt(y, m, d).unwrap() - NaiveDate::from_ymd_opt(1983, 12, 31).unwrap()).num_days() as u32;
        (days << 16) | (min * 10)
    }
    fn rec(fields: &[(usize, Vec<u8>)], len: usize) -> Vec<u8> {
        let mut r = vec![0u8; len];
        for (o, b) in fields { r[*o..*o + b.len()].copy_from_slice(b) }
        r
    }

    /// A small .mpp-like compound file: a summary with two linked tasks, a resource and a calendar.
    pub fn sample() -> Vec<u8> {
        let le = |x: u32| x.to_le_bytes().to_vec();
        let l16 = |x: u16| x.to_le_bytes().to_vec();
        let tmap = map_block(&[(T_ID, Some((0, 4))), (T_UID, Some((4, 4))), (T_CTYPE, Some((8, 2))), (T_CDATE, Some((10, 4))), (T_DUR, Some((14, 4))), (T_PCT, Some((18, 2))),
            (T_START, Some((20, 4))), (T_FINISH, Some((24, 4))), (T_DURFMT, Some((28, 2))), (T_LEVEL, Some((30, 2))), (T_DEADLINE, Some((32, 4))), (T_NAME, None)]);
        let task = |id: u32, uid: u32, lvl: u16, dur_min: u32, start: u32, finish: u32| rec(&[(0, le(id)), (4, le(uid)), (14, le(dur_min * 10)), (20, le(start)), (24, le(finish)), (28, l16(7)), (30, l16(lvl)), (10, le(u32::MAX)), (32, le(u32::MAX))], 36);
        let mut t2 = task(2, 7, 2, 480, when(2027, 1, 4, 480), when(2027, 1, 4, 1020));
        t2[8..10].copy_from_slice(&4u16.to_le_bytes()); // SNET
        t2[10..14].copy_from_slice(&when(2027, 1, 4, 480).to_le_bytes());
        t2[32..36].copy_from_slice(&when(2027, 1, 8, 1020).to_le_bytes());
        let (tfm, tfd) = fixed_block(&[Some(task(0, 0, 0, 960, 0, 0)), None, Some(task(1, 5, 1, 960, when(2027, 1, 4, 480), when(2027, 1, 5, 1020))), Some(t2), Some(task(3, 9, 2, 480, when(2027, 1, 5, 480), when(2027, 1, 5, 1020)))]);
        let rtf = b"{\\rtf1\\ansi{\\fonttbl{\\f0 Arial;}}{\\*\\generator x;}\\pard Line one\\par Caf\\'e9 \\u8364? end\\par\n}".to_vec();
        let (tvm, tvd) = var_block(&[(5, T_NAME, w16("Phase")), (7, T_NAME, w16("Dig")), (9, T_NAME, w16("Pour")), (9, T_NOTES, rtf), (7, 0x0B40_0033, w16("Civil")), (7, 0x0B40_0057, 2.5f64.to_le_bytes().to_vec()),
            (7, T_BL0.2, le(when(2027, 1, 4, 480))), (7, T_BL0.3, le(when(2027, 1, 4, 1020))), (7, T_BL0.1, le(4800)), (7, T_BL0.0, 480_000f64.to_le_bytes().to_vec())]);
        let lmap = map_block(&[(L_UID, Some((0, 4))), (L_PRED, Some((4, 4))), (L_SUCC, Some((8, 4))), (L_TYPE, Some((12, 2))), (L_LAG, Some((14, 4))), (L_LAGFMT, Some((18, 2)))]);
        let link = |u: u32, pr: u32, su: u32, ty: u16, lag: i32| rec(&[(0, le(u)), (4, le(pr)), (8, le(su)), (12, l16(ty)), (14, le(lag as u32)), (18, l16(7))], 20);
        let (lfm, lfd) = fixed_block(&[Some(link(1, 7, 9, 1, 4800)), Some(link(2, 99, 9, 1, 0))]);
        let rmap = map_block(&[(R_UID, Some((0, 4))), (R_MAX, Some((4, 8))), (R_CAL, Some((12, 4))), (R_NAME, None)]);
        let (rfm, rfd) = fixed_block(&[Some(rec(&[(0, le(1)), (4, 5000f64.to_le_bytes().to_vec()), (12, le(2))], 16))]);
        let (rvm, rvd) = var_block(&[(1, R_NAME, w16("Crew"))]);
        let cmap = map_block(&[(C_BASE, Some((0, 4))), (0x0D40_0007, Some((4, 4))), (C_UID, Some((8, 4))), (C_NAME, None)]);
        let (cfm, cfd) = fixed_block(&[Some(rec(&[(0, le(u32::MAX)), (4, le(u32::MAX)), (8, le(1))], 12)), Some(rec(&[(0, le(1)), (4, le(1)), (8, le(2))], 12))]);
        let (cvm, cvd) = var_block(&[(1, C_NAME, w16("Site week"))]);
        let amap = map_block(&[(A_UID, Some((0, 4))), (A_TASK, Some((4, 4))), (A_RES, Some((8, 4))), (A_UNITS, Some((12, 8)))]);
        let (afm, afd) = fixed_block(&[Some(rec(&[(0, le(1)), (4, le(7)), (8, le(1)), (12, 10000f64.to_le_bytes().to_vec())], 20))]);
        let props = props_block(&[(P_TITLE, w16("Pier works")), (P_START, le(when(2027, 1, 4, 480))), (P_CAL, w16("Site week")), (P_DAYMIN, le(480)), (P_SYMBOL, w16("€")), (P_CODE, w16("EUR")),
            (P_GUID, (1..=16).collect()), (0x0300_0014, tmap), (0x0300_0015, rmap), (0x0300_0016, cmap), (0x0300_0017, amap), (0x0300_0018, lmap)]);
        let st = |s: &str| format!("   114/{s}");
        let names: Vec<(String, Vec<u8>)> = vec![(st("Props"), props), (st("TBkndTask/FixedMeta"), tfm), (st("TBkndTask/FixedData"), tfd), (st("TBkndTask/VarMeta"), tvm), (st("TBkndTask/Var2Data"), tvd),
            (st("TBkndCons/FixedMeta"), lfm), (st("TBkndCons/FixedData"), lfd), (st("TBkndRsc/FixedMeta"), rfm), (st("TBkndRsc/FixedData"), rfd), (st("TBkndRsc/VarMeta"), rvm), (st("TBkndRsc/Var2Data"), rvd),
            (st("TBkndCal/FixedMeta"), cfm), (st("TBkndCal/FixedData"), cfd), (st("TBkndCal/VarMeta"), cvm), (st("TBkndCal/Var2Data"), cvd), (st("TBkndAssn/FixedMeta"), afm), (st("TBkndAssn/FixedData"), afd)];
        let refs: Vec<(&str, &[u8])> = names.iter().map(|(a, b)| (a.as_str(), b.as_slice())).collect();
        super::super::cfb::t::build(&refs)
    }

    #[test]
    fn reads_a_small_file_built_to_the_layout() {
        let (p, notes, want) = read(&sample(), "pier.mpp").unwrap();
        assert_eq!(p.name, "Pier works");
        assert_eq!((p.calendar.as_str(), p.calendars.len(), p.day_min), ("Site week", 1, 480));
        assert_eq!((p.currency.symbol.as_str(), p.currency.code.as_str()), ("€", "EUR"));
        assert_eq!(p.carry.id, "04030201-0605-0807-090A-0B0C0D0E0F10");
        let names: Vec<&str> = p.tasks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Phase", "Dig", "Pour"], "ID order, the project's own summary and the deleted record left out");
        assert_eq!(p.tasks.iter().map(|t| t.level).collect::<Vec<_>>(), [0, 1, 1]);
        let (dig, pour) = (&p.tasks[1], &p.tasks[2]);
        assert_eq!((dig.dur, dig.constraint, dig.cdate, dig.deadline), (480, Constraint::SNET, NaiveDate::from_ymd_opt(2027, 1, 4), NaiveDate::from_ymd_opt(2027, 1, 8)));
        assert_eq!(dig.custom["text1"], "Civil");
        assert_eq!(dig.custom["number1"], 2.5);
        let b = dig.bls[&0].clone();
        assert_eq!((b.finish - b.start, b.dur, b.work), (540, 480, Some(480.0)));
        assert_eq!(pour.preds, vec![Link { pred: 7, kind: LinkType::FS, lag: 480, pct: false, elapsed: false }]);
        assert_eq!(pour.notes, "Line one\nCafé € end");
        assert_eq!(p.resources.len(), 1);
        assert_eq!((p.resources[0].name.as_str(), p.resources[0].max, p.resources[0].cal.as_deref()), ("Crew", 0.5, None));
        assert_eq!((dig.res.len(), dig.res[0].units), (1, 1.0));
        assert_eq!(want[&9], ("2027-01-05 08:00".to_string(), "2027-01-05 17:00".to_string()));
        assert!(notes.iter().any(|n| n.starts_with("1 links point")), "{notes:?}");
    }

    #[test]
    fn decoders() {
        assert_eq!(instant(u32::MAX), None);
        assert_eq!(instant(when(2026, 12, 28, 480)).map(|t| (date_of(t), t.rem_euclid(1440))), Some((NaiveDate::from_ymd_opt(2026, 12, 28).unwrap(), 480)));
        assert_eq!(utf16(&w16("abc")), "abc");
        assert_eq!(rtf_text(b"{\\rtf1{\\colortbl;\\red0;}\\b bold\\b0 \\{x\\}\\tab y}"), "bold{x}\ty");
        assert_eq!(unit(39), (Unit::D, false));
        assert_eq!(unit(6), (Unit::H, true));
        assert_eq!(props(&props_block(&[(1, vec![1, 2]), (2, vec![])])).map(|m| m.len()), Some(2));
        assert!(props(&[0xFF; 20]).is_none());
        let m = field_map(&map_block(&[(T_UID, Some((4, 4))), (T_NAME, None)]));
        assert_eq!((m[&T_UID], m[&T_NAME]), (Loc::Fixed(4, 4), Loc::Var));
    }

    #[test]
    fn refuses_protected_older_and_other_files() {
        let enc = super::super::cfb::t::build(&[("EncryptionInfo", b"x"), ("EncryptedPackage", b"y")]);
        assert_eq!(read(&enc, "a.mpp").err().as_deref(), Some(PROTECTED));
        let old = super::super::cfb::t::build(&[("   19/Props", b"x")]);
        assert_eq!(read(&old, "a.mpp").err().as_deref(), Some(OLDER));
        let scrambled = super::super::cfb::t::build(&[("   114/Props", &[0xA5; 64])]);
        assert_eq!(read(&scrambled, "a.mpp").err().as_deref(), Some(PROTECTED));
        assert!(read(b"plain text", "a.mpp").is_err());
    }

    /// Compares each .mpp file in the folder `DATUM_MPP_SAMPLES` names with the Project XML of the
    /// same plan beside it (same name, .xml). Ignored (reported as such) unless run with `--ignored`;
    /// then the variable must name a folder with samples. Prints counts and unique IDs only, never the plans' contents.
    #[test]
    #[ignore = "needs DATUM_MPP_SAMPLES (a folder of .mpp files with their .xml); run with --ignored"]
    fn private_samples_match_their_xml() {
        let dir = std::env::var_os("DATUM_MPP_SAMPLES").expect("DATUM_MPP_SAMPLES is not set: name a folder of .mpp samples with their .xml");
        let files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mpp")) && p.with_extension("xml").is_file()).collect()).unwrap_or_default();
        assert!(!files.is_empty(), "no .mpp files with an .xml beside them in DATUM_MPP_SAMPLES");
        for (k, f) in files.iter().enumerate() {
            let bytes = std::fs::read(f).unwrap();
            let t0 = std::time::Instant::now();
            let (m, _, want) = read(&bytes, "sample.mpp").unwrap();
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            let text = std::fs::read_to_string(f.with_extension("xml")).unwrap();
            let x = super::super::mspdi::read(&text).unwrap();
            let mut bad: Vec<String> = vec![];
            let mut check = |what: &str, ok: bool, uid: u32| if !ok { bad.push(format!("{what} (uid {uid})")) };
            check("task count", m.tasks.len() == x.tasks.len(), 0);
            check("resource count", m.resources.len() == x.resources.len(), 0);
            check("calendars", m.calendars == x.calendars && m.calendar == x.calendar, 0);
            check("day length", m.day_min == x.day_min, 0);
            check("start", m.start == x.start && m.status == x.status, 0);
            let (sm, sx) = (crate::sched::schedule(&m).unwrap(), crate::sched::schedule(&x).unwrap());
            for (i, (a, b)) in m.tasks.iter().zip(&x.tasks).enumerate() {
                let u = b.uid;
                check("order", a.uid == b.uid, u);
                check("name", a.name == b.name, u);
                check("outline", a.level == b.level, u);
                check("duration", (a.dur, a.unit, a.elapsed) == (b.dur, b.unit, b.elapsed), u);
                check("links", a.preds == b.preds, u);
                check("constraint", (a.constraint, a.cdate, a.deadline) == (b.constraint, b.cdate, b.deadline), u);
                check("progress", (a.pct, a.act_start, a.act_finish) == (b.pct, b.act_start, b.act_finish), u);
                check("assignments", a.res == b.res, u);
                check("baselines", a.bls == b.bls, u);
                check("notes", a.notes == b.notes, u);
                check("manual, inactive, calendar", (a.manual, a.inactive, &a.cal, a.accrual) == (b.manual, b.inactive, &b.cal, b.accrual), u);
                check("scheduled dates", (sm.es[i], sm.ef[i]) == (sx.es[i], sx.ef[i]), u);
            }
            for (a, b) in m.resources.iter().zip(&x.resources) { check("resource", (a.uid, &a.name, &a.initials, a.max, &a.cal, &a.exceptions) == (b.uid, &b.name, &b.initials, b.max, &b.cal, &b.exceptions), b.uid) }
            // Custom field values as the XML states them (its extended attributes).
            let root = super::super::xml::parse(&text).unwrap();
            let key: HashMap<u32, String> = custom_ids().into_iter().flat_map(|(pre, ids)| ids.into_iter().enumerate().map(move |(n, f)| (f, format!("{pre}{}", n + 1)))).collect();
            let mut values = 0;
            for t in root.get("Tasks").into_iter().flat_map(|t| t.all("Task")) {
                let Ok(uid) = t.val("UID").parse::<u32>() else { continue };
                let Some(task) = m.tasks.iter().find(|k| k.uid == uid) else { continue };
                for a in t.all("ExtendedAttribute") {
                    let Some(k) = a.val("FieldID").parse::<u32>().ok().and_then(|f| key.get(&f)) else { continue };
                    values += 1;
                    let got = task.custom.get(k).map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string()));
                    check("custom value", got.as_deref() == Some(a.val("Value")), uid);
                }
                let n = task.custom.len();
                check("custom count", n == t.all("ExtendedAttribute").filter(|a| a.val("FieldID").parse::<u32>().ok().is_some_and(|f| key.contains_key(&f))).count(), uid);
            }
            let same = m.tasks.iter().enumerate().filter(|(i, t)| want.get(&t.uid).is_some_and(|w| { let f = |v: i64| format!("{} {:02}:{:02}", date_of(v).format("%Y-%m-%d"), v.rem_euclid(1440) / 60, v.rem_euclid(60)); (f(sm.es[*i]), f(sm.ef[*i])) == *w })).count();
            eprintln!("sample {k}: {} tasks, {} links, {} resources, {} assignments, {} calendars, {values} custom values; read in {ms:.1} ms; {same} of {} tasks get the file's dates; {} mismatches",
                m.tasks.len(), m.tasks.iter().map(|t| t.preds.len()).sum::<usize>(), m.resources.len(), m.tasks.iter().map(|t| t.res.len()).sum::<usize>(), m.calendars.len(), want.len(), bad.len());
            for b in bad.iter().take(20) { eprintln!("  {b}") }
            assert!(bad.is_empty(), "sample {k}: {} mismatches", bad.len());
        }
    }

    #[test]
    fn imports_through_the_same_path_as_other_files() {
        use super::super::{import_project, Imported};
        let dir = std::env::temp_dir().join(format!("datum-mpp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("pier.mpp");
        std::fs::write(&f, sample()).unwrap();
        let Ok(Imported::Plan(p, notes)) = import_project(&f, None) else { panic!("not imported") };
        assert_eq!((p.carry.fmt.as_str(), p.carry.file.as_str(), p.carry.count()), ("mpp", "pier.mpp", 0), "known as an .mpp import, with no parts kept for saving back");
        assert!(notes[0].starts_with("Read 3 tasks (1 summaries), 1 links, 1 resources and 1 calendars."), "{notes:?}");
        assert!(notes.iter().any(|n| n.contains("never writes them")) && p.import.as_ref().is_some_and(|r| r.checked == 3));
        assert!(p.revisions.base.is_some(), "kept as the starting point of a newer file's Compare");
        let Ok(Imported::Plan(q, _)) = import_project(&f, None) else { panic!() };
        assert!(crate::carry::same_source(&p.carry, &q.carry));
        assert!(super::super::export_notes(&p, std::path::Path::new("x.xml")).iter().all(|n| !n.contains("Written back")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file of `n` tasks in a chain.
    fn many(n: u32) -> Vec<u8> {
        let le = |x: u32| x.to_le_bytes().to_vec();
        let tmap = map_block(&[(T_ID, Some((0, 4))), (T_UID, Some((4, 4))), (T_DUR, Some((8, 4))), (T_LEVEL, Some((12, 2))), (T_NAME, None)]);
        let recs: Vec<Option<Vec<u8>>> = (1..=n).map(|k| Some(rec(&[(0, le(k)), (4, le(k)), (8, le(4800)), (12, 1u16.to_le_bytes().to_vec())], 14))).collect();
        let (tfm, tfd) = fixed_block(&recs);
        let names: Vec<(u32, u32, Vec<u8>)> = (1..=n).map(|k| (k, T_NAME, w16(&format!("Task {k}")))).collect();
        let (tvm, tvd) = var_block(&names);
        let lmap = map_block(&[(L_UID, Some((0, 4))), (L_PRED, Some((4, 4))), (L_SUCC, Some((8, 4)))]);
        let (lfm, lfd) = fixed_block(&(2..=n).map(|k| Some(rec(&[(0, le(k)), (4, le(k - 1)), (8, le(k))], 12))).collect::<Vec<_>>());
        let props = props_block(&[(P_TITLE, w16("Big")), (P_START, le(when(2027, 1, 4, 480))), (0x0300_0014, tmap), (0x0300_0018, lmap)]);
        let names: Vec<(&str, Vec<u8>)> = vec![("   114/Props", props), ("   114/TBkndTask/FixedMeta", tfm), ("   114/TBkndTask/FixedData", tfd), ("   114/TBkndTask/VarMeta", tvm), ("   114/TBkndTask/Var2Data", tvd),
            ("   114/TBkndCons/FixedMeta", lfm), ("   114/TBkndCons/FixedData", lfd)];
        super::super::cfb::t::build(&names.iter().map(|(a, b)| (*a, b.as_slice())).collect::<Vec<_>>())
    }

    #[test]
    fn two_thousand_tasks_read_fast() {
        let f = many(2000);
        let t0 = std::time::Instant::now();
        let (p, _, _) = read(&f, "big.mpp").unwrap();
        let ms = t0.elapsed().as_millis();
        assert_eq!((p.tasks.len(), p.tasks.iter().map(|t| t.preds.len()).sum::<usize>()), (2000, 1999));
        eprintln!("2,000 tasks read in {ms} ms");
        assert!(ms < 1000, "2,000 tasks took {ms} ms");
    }

    #[test]
    fn damaged_files_never_panic() {
        let good = sample();
        let mut r = 0x9E37_79B9_7F4A_7C15u64;
        for n in (0..good.len()).step_by(61) { let _ = std::panic::catch_unwind(|| read(&good[..n], "f.mpp")).expect("truncated"); }
        for _ in 0..3000 {
            let mut f = good.clone();
            for _ in 0..1 + r % 6 { r ^= r << 13; r ^= r >> 7; r ^= r << 17; let i = (r % f.len() as u64) as usize; f[i] = [0, 0xFF, 0x7F, 1, (r >> 40) as u8][(r % 5) as usize] }
            let res = std::panic::catch_unwind(|| read(&f, "f.mpp").map(|x| { let _ = crate::sched::schedule(&x.0); }));
            assert!(res.is_ok(), "the .mpp reader panicked");
        }
    }
}
