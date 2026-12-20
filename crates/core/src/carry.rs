//! Save back for exchange formats: what an imported file holds that Datum Plan does not use (its own
//! elements, fields, columns, tables and records) is kept with the plan, by the object it belongs to,
//! and written back unchanged with the plan's current data when the plan is exported to the same
//! format. Each format's reader fills the store and its writer reads it (see `io`); objects deleted
//! since drop their parts, new objects have none, and the plan's own fields always win.
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// A part of the plan shared by its copies (every edit copies the plan for Undo): copied by
/// reference, compared by reference first, saved as its value.
#[derive(Debug, Default)]
pub struct Shared<T>(pub Arc<T>);
impl<T> Clone for Shared<T> { fn clone(&self) -> Self { Shared(self.0.clone()) } }
impl<T> Shared<T> { pub fn new(v: T) -> Self { Shared(Arc::new(v)) } }
impl<T> std::ops::Deref for Shared<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
impl<T: PartialEq> PartialEq for Shared<T> { fn eq(&self, o: &Self) -> bool { Arc::ptr_eq(&self.0, &o.0) || *self.0 == *o.0 } }
impl<T: Serialize> Serialize for Shared<T> { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { self.0.serialize(s) } }
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Shared<T> { fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> { T::deserialize(d).map(Shared::new) } }

/// The parts of an imported file Datum Plan does not use. `fmt` is the format ("xml" Project XML,
/// "xer", "pmxml", "mpx", "table" for CSV and workbooks); `file` the file's name and `id` the project
/// in it (how a newer file from the same source is known). `head` holds file-level parts by name;
/// `objs` the parts of each object by key: "t:<uid>" task, "w:<uid>" summary task as a WBS node,
/// "r:<uid>" resource, "n:<uid>" a file-level part that belongs to one task, "a:<task>:<resource>" assignment, "l:<successor>:<predecessor>" link,
/// "c:<calendar name>" calendar, "p" the project. `ids` keeps the file's own IDs of objects whose IDs
/// the plan does not hold, so parts that refer to them still do.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Carry {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fmt: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub head: BTreeMap<String, Vec<String>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub objs: BTreeMap<String, Vec<String>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ids: BTreeMap<String, String>,
}

impl Carry {
    pub fn is_empty(&self) -> bool { self.fmt.is_empty() && self.head.is_empty() && self.objs.is_empty() }
    /// Where the plan came from, without the parts (sent to the window).
    pub fn head(&self) -> Carry { Carry { fmt: self.fmt.clone(), file: self.file.clone(), id: self.id.clone(), ..Default::default() } }
    /// The parts of one object (none for an object the file did not have).
    pub fn of(&self, key: &str) -> &[String] { self.objs.get(key).map_or(&[], Vec::as_slice) }
    /// A file-level part.
    pub fn top(&self, key: &str) -> &[String] { self.head.get(key).map_or(&[], Vec::as_slice) }
    /// How many parts are kept.
    pub fn count(&self) -> usize { self.head.values().chain(self.objs.values()).flatten().filter(|x| !x.is_empty()).count() }
    /// Keeps an object's parts (nothing when there are none).
    pub fn put(&mut self, key: String, v: Vec<String>) { if !v.is_empty() { self.objs.insert(key, v); } }

    /// The same parts with the tasks' and resources' unique IDs given new ones (their uid → ours), as
    /// when a newer file from the source is taken in. Objects not mapped are left out.
    pub fn remap(&self, tasks: &HashMap<u32, u32>, res: &HashMap<u32, u32>) -> Carry {
        let t = |x: &str| x.parse::<u32>().ok().and_then(|u| tasks.get(&u)).map(u32::to_string);
        let r = |x: &str| x.parse::<u32>().ok().and_then(|u| res.get(&u)).map(u32::to_string);
        let key = |k: &str| -> Option<String> {
            let v: Vec<&str> = k.splitn(3, ':').collect();
            Some(match (v[0], v.len()) {
                ("t" | "w" | "n", 2) => format!("{}:{}", v[0], t(v[1])?),
                ("r", 2) => format!("r:{}", r(v[1])?),
                ("a", 3) => format!("a:{}:{}", t(v[1])?, r(v[2])?),
                ("l", 3) => format!("l:{}:{}", t(v[1])?, t(v[2])?),
                _ => k.to_string(),
            })
        };
        let objs = self.objs.iter().filter_map(|(k, v)| Some((key(k)?, v.clone()))).collect();
        // IDs of WBS nodes name the summary task they became ("wbs:<id>" → uid).
        let ids = self.ids.iter().filter_map(|(k, v)| Some(if k.starts_with("wbs:") { (k.clone(), if v == "p" { v.clone() } else { t(v)? }) } else { (key(k)?, v.clone()) })).collect();
        Carry { objs, ids, ..self.clone() }
    }
}

/// Whether two plans came from the same source: the same format and the same project (its ID or
/// title in the file), or the same file name.
pub fn same_source(a: &Carry, b: &Carry) -> bool {
    !a.fmt.is_empty() && a.fmt == b.fmt && ((!a.id.is_empty() && a.id.eq_ignore_ascii_case(&b.id)) || (!a.file.is_empty() && a.file.eq_ignore_ascii_case(&b.file)))
}

/// Marks a plan just imported: where it came from, and the plan as imported kept as the starting point
/// of the next revision from the same source (Bring in a Revision, or importing a newer file).
pub fn start(p: &mut crate::model::Project, fmt: &str, file: &str, id: &str) {
    let mut c = (*p.carry).clone();
    (c.fmt, c.file, c.id) = (fmt.into(), file.into(), id.into());
    p.carry = Shared::new(c);
    p.revisions.base = Some(Shared::new(crate::merge::strip(p)));
    p.revisions.map = vec![];
}

/// The name of an element in raw XML text ("<ns:Name …>" → "Name").
pub fn tag(raw: &str) -> &str {
    let s = raw.trim_start().trim_start_matches('<');
    let n = s.split(|c: char| c.is_whitespace() || c == '>' || c == '/').next().unwrap_or("");
    n.rsplit(':').next().unwrap_or(n)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn remap_moves_parts_to_the_plans_ids_and_drops_the_rest() {
        let mut c = Carry { fmt: "xer".into(), ..Default::default() };
        for k in ["t:1", "t:2", "w:3", "r:7", "a:1:7", "l:2:1", "c:Standard", "p"] { c.put(k.into(), vec![k.into()]) }
        c.ids.insert("wbs:55".into(), "3".into());
        c.ids.insert("wbs:50".into(), "p".into());
        let tasks: HashMap<u32, u32> = [(1, 10), (2, 20), (3, 30)].into();
        let res: HashMap<u32, u32> = [(7, 70)].into();
        let m = c.remap(&tasks, &res);
        let keys: Vec<&str> = m.objs.keys().map(String::as_str).collect();
        assert_eq!(keys, ["a:10:70", "c:Standard", "l:20:10", "p", "r:70", "t:10", "t:20", "w:30"]);
        assert_eq!(m.of("t:10"), ["t:1"]);
        assert_eq!((m.ids["wbs:55"].as_str(), m.ids["wbs:50"].as_str()), ("30", "p"));
        let none = c.remap(&HashMap::new(), &HashMap::new());
        assert_eq!(none.objs.keys().map(String::as_str).collect::<Vec<_>>(), ["c:Standard", "p"], "objects not mapped are left out");
        assert_eq!(tag("<ns:Hyperlink a=\"1\">x</ns:Hyperlink>"), "Hyperlink");
        assert_eq!(tag("<GUID/>"), "GUID");
    }
}
