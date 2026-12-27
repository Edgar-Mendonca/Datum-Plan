//! The project budget: an approved budget per cost account (a WBS item: a summary task, or any task),
//! contingency and management reserve as lines of their own, the budget-change log and the funding.
//! Only Approved changes move a line's current budget (original + approved changes); approved and
//! rejected changes are history and never change again (a correction is a new change). Each account is
//! shown against the baseline cost (BAC), the forecast (EAC), the actual cost to date and what is
//! committed (orders placed in the Procurement Register), and adds up through the WBS. Funding sources
//! give the money available by date, checked period by period against the planned and forecast spend.
//! Kept in `Project.budget`, changed only through `Op::BudgetSet`, `Op::BudgetChange`,
//! `Op::BudgetStatus`, `Op::BudgetDelete` and `Op::Funding` (one Undo step each).
use crate::{fields::Calc, model::*};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// The two lines that are not WBS items: contingency and management reserve.
pub const CONTINGENCY: u32 = u32::MAX;
pub const RESERVE: u32 = u32::MAX - 1;
/// A change's status, in the order it moves.
pub const STATUSES: [&str; 4] = ["Draft", "Submitted", "Approved", "Rejected"];
/// Changes and funding sources one plan may hold.
const MAX_CHANGES: usize = 50_000;
const MAX_FUNDS: usize = 500;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Budget {
    /// One per cost account, sorted by task uid (contingency and reserve last).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<Account>,
    /// The change log, by id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub funds: Vec<Fund>,
}

/// A cost account: the WBS item (task uid, or `CONTINGENCY` / `RESERVE`), its original budget and its own code.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub task: u32,
    pub original: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub code: String,
}

/// A budget change: an increase or decrease of one line (`to`, the amount + or −), or a transfer
/// of a positive amount from one line to another (drawing down contingency or reserve is a transfer
/// from that line). Its status moves Draft → Submitted → Approved or Rejected, each step logged.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Change {
    pub id: u32,
    pub number: String,
    pub date: Option<NaiveDate>,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub reason: String,
    /// The line the amount comes from (0: none, an increase or decrease of `to`).
    pub from: u32,
    pub to: u32,
    pub amount: f64,
    pub status: String,
    /// Who raised it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    pub log: Vec<Step>,
    /// Tasks it is about, and a variation of the Contract Register (its id) it comes from.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<u32>,
    #[serde(skip_serializing_if = "is_zero")]
    pub variation: u32,
}
fn is_zero(v: &u32) -> bool { *v == 0 }

/// One step of a change's status: what, who, when.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step { pub status: String, pub by: String, pub on: Option<NaiveDate> }

/// A funding source: its name and the money available from each date (tranches).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fund {
    pub id: u32,
    pub name: String,
    pub tranches: Vec<Tranche>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tranche { pub from: Option<NaiveDate>, pub amount: f64 }

fn r2(v: f64) -> f64 { if v.is_finite() { (v * 100.0).round() / 100.0 } else { 0.0 } }

impl Change {
    pub fn approved(&self) -> bool { self.status == "Approved" }
    /// Approved and rejected changes are history.
    pub fn closed(&self) -> bool { matches!(self.status.as_str(), "Approved" | "Rejected") }
    /// What the change does to a line.
    pub fn effect(&self, line: u32) -> f64 { (if self.to == line { self.amount } else { 0.0 }) - if self.from == line && self.from != 0 { self.amount } else { 0.0 } }
}

impl Budget {
    pub fn is_empty(&self) -> bool { self.accounts.is_empty() && self.changes.is_empty() && self.funds.is_empty() }
    /// Original budgets are fixed once a change is approved: from then on the budget moves only by changes.
    pub fn locked(&self) -> bool { self.changes.iter().any(Change::approved) }
    pub fn account(&self, task: u32) -> Option<&Account> { self.accounts.binary_search_by_key(&task, |a| a.task).ok().map(|k| &self.accounts[k]) }
    pub fn original(&self, line: u32) -> f64 { self.account(line).map_or(0.0, |a| a.original) }
    /// Every line's current budget (original + approved changes), lines named only by a change included.
    pub fn current(&self) -> BTreeMap<u32, f64> {
        let mut m: BTreeMap<u32, f64> = self.accounts.iter().map(|a| (a.task, a.original)).collect();
        for c in self.changes.iter().filter(|c| c.approved()) {
            for l in [c.from, c.to].into_iter().filter(|&l| l != 0) { *m.entry(l).or_default() += c.effect(l) }
        }
        m.values_mut().for_each(|v| *v = r2(*v));
        m
    }
    /// Amounts to two decimals, accounts sorted and once each, ids unique, tranches by date.
    pub fn tidy(&mut self) {
        for a in &mut self.accounts { a.original = r2(a.original).max(0.0); a.code = a.code.trim().chars().take(60).collect(); }
        self.accounts.retain(|a| a.task != 0);
        self.accounts.sort_by_key(|a| a.task);
        let mut k = self.accounts.len();
        while k > 1 { k -= 1; if self.accounts[k].task == self.accounts[k - 1].task { self.accounts.remove(k - 1); } }
        self.changes.truncate(MAX_CHANGES);
        let mut next = self.changes.iter().map(|c| c.id).max().unwrap_or(0);
        let mut seen = std::collections::HashSet::new();
        for c in &mut self.changes {
            if c.id == 0 || !seen.insert(c.id) { next += 1; c.id = next; seen.insert(c.id); }
            c.amount = r2(c.amount);
            if !STATUSES.contains(&c.status.as_str()) { c.status = "Draft".into() }
        }
        self.changes.sort_by_key(|c| c.id);
        self.funds.truncate(MAX_FUNDS);
        let mut next = self.funds.iter().map(|f| f.id).max().unwrap_or(0);
        let mut seen = std::collections::HashSet::new();
        for f in &mut self.funds {
            if f.id == 0 || !seen.insert(f.id) { next += 1; f.id = next; seen.insert(f.id); }
            for t in &mut f.tranches { t.amount = r2(t.amount) }
            f.tranches.sort_by_key(|t| t.from);
        }
    }
}

/// The WBS number of each task (1, 1.1, 1.2 …), as the task sheet shows it.
pub fn wbs(p: &Project) -> Vec<String> {
    let mut stack: Vec<u32> = vec![];
    p.tasks.iter().map(|t| {
        let lv = t.level as usize;
        stack.truncate(lv + 1);
        stack.resize(lv + 1, 0);
        stack[lv] += 1;
        stack.iter().map(u32::to_string).collect::<Vec<_>>().join(".")
    }).collect()
}

/// A line's name: Contingency, Management reserve, or the WBS item's ID and name.
pub fn line_name(p: &Project, line: u32) -> String {
    match line {
        0 => String::new(),
        CONTINGENCY => "Contingency".into(), // i18n
        RESERVE => "Management reserve".into(), // i18n
        u => p.idx(u).map_or_else(|| format!("Deleted WBS item ({u})"), |i| { let t = &p.tasks[i]; if t.code.is_empty() { t.name.clone() } else { format!("{} {}", t.code, t.name) } }), // i18n
    }
}

/// A line named in words: "contingency", "reserve" (or "management reserve"), an Activity ID, a WBS
/// number or a name only one task has.
pub fn find_line(p: &Project, s: &str) -> Option<u32> {
    let s = s.trim();
    let l = s.to_lowercase();
    if l == "contingency" { return Some(CONTINGENCY) }
    if l == "reserve" || l == "management reserve" || l == "mr" { return Some(RESERVE) }
    if s.is_empty() { return None }
    if let Some(t) = p.tasks.iter().find(|t| !t.code.is_empty() && t.code.eq_ignore_ascii_case(s)) { return Some(t.uid) }
    if let Some(k) = wbs(p).iter().position(|w| w == s) { return Some(p.tasks[k].uid) }
    let mut by = p.tasks.iter().filter(|t| t.name.trim().eq_ignore_ascii_case(s));
    match (by.next(), by.next()) { (Some(t), None) => Some(t.uid), _ => None }
}

fn known(p: &Project, line: u32) -> bool { line == CONTINGENCY || line == RESERVE || p.budget.account(line).is_some() || p.idx(line).is_some() }

// ---------- the edits ----------

/// Sets accounts' original budgets and codes, removes accounts `remove`.
pub fn set(p: &mut Project, set: &[Account], remove: &[u32]) -> Result<(), String> {
    let locked = p.budget.locked();
    let fixed = "Original budgets are fixed once a budget change is approved: raise a budget change (an increase, a decrease or a transfer) instead."; // i18n
    for a in set {
        if !known(p, a.task) { return Err("There is no such WBS item in the plan.".into()) } // i18n
        if !a.original.is_finite() || a.original < 0.0 || a.original > 1e15 { return Err("An original budget is an amount of 0 or more.".into()) } // i18n
        let was = p.budget.original(a.task);
        if locked && (r2(a.original) - was).abs() > 0.004 { return Err(fixed.into()) }
        match p.budget.accounts.binary_search_by_key(&a.task, |x| x.task) {
            Ok(k) => p.budget.accounts[k] = Account { task: a.task, original: r2(a.original), code: a.code.clone() },
            Err(k) => p.budget.accounts.insert(k, Account { task: a.task, original: r2(a.original), code: a.code.clone() }),
        }
    }
    for &u in remove {
        if p.budget.changes.iter().any(|c| c.status != "Draft" && (c.from == u || c.to == u)) { return Err("This account is named by budget changes in the log, so it stays (its budget can be moved by a transfer).".into()) } // i18n
        if locked && p.budget.original(u) != 0.0 { return Err(fixed.into()) }
        p.budget.accounts.retain(|a| a.task != u);
    }
    Ok(())
}

/// Adds a change (id 0: always a Draft, numbered BC-001… when no number is given) or edits a Draft
/// or Submitted one (its status and log stay). Returns its id.
pub fn put(p: &mut Project, c: Change) -> Result<u32, String> {
    let mut c = c;
    c.amount = r2(c.amount);
    (c.title, c.number) = (c.title.trim().chars().take(300).collect(), c.number.trim().chars().take(40).collect());
    if c.amount == 0.0 { return Err("A budget change needs an amount.".into()) } // i18n
    if c.to == 0 && c.from == 0 { return Err("Choose the account the change is for.".into()) } // i18n
    if c.from == c.to { return Err("A transfer goes from one account to another.".into()) } // i18n
    if c.from != 0 && c.to != 0 && c.amount < 0.0 { return Err("A transfer moves a positive amount; swap From and To to move it the other way.".into()) } // i18n
    if c.to == 0 { (c.to, c.from, c.amount) = (c.from, 0, -c.amount) }
    if ![c.from, c.to].iter().all(|&l| l == 0 || known(p, l)) { return Err("There is no such WBS item in the plan.".into()) } // i18n
    if c.tasks.iter().any(|&u| p.idx(u).is_none()) { return Err("A task the change names is not in the plan.".into()) } // i18n
    if c.variation != 0 && !p.contract.variations.iter().any(|v| v.id == c.variation) { return Err("The variation is not in the Contract Register.".into()) } // i18n
    let b = &mut p.budget;
    // A line a change names becomes an account (at 0 when new), so the change shows on it.
    for l in [c.from, c.to].into_iter().filter(|&l| l != 0) {
        if let Err(k) = b.accounts.binary_search_by_key(&l, |a| a.task) { b.accounts.insert(k, Account { task: l, original: 0.0, code: String::new() }) }
    }
    if c.id == 0 {
        if b.changes.len() >= MAX_CHANGES { return Err("The budget-change log is full.".into()) } // i18n
        c.id = b.changes.iter().map(|x| x.id).max().unwrap_or(0) + 1;
        if c.number.is_empty() { c.number = next_number(b) }
        let on = c.date;
        (c.status, c.log) = ("Draft".into(), vec![Step { status: "Draft".into(), by: c.by.clone(), on }]);
        if b.changes.iter().any(|x| x.number.eq_ignore_ascii_case(&c.number)) { return Err(format!("{} is already in the budget-change log.", c.number)) } // i18n
        let id = c.id;
        b.changes.push(c);
        return Ok(id);
    }
    let k = b.changes.iter().position(|x| x.id == c.id).ok_or("There is no such budget change.")?; // i18n
    if b.changes[k].closed() { return Err("Approved and rejected changes are history: raise a new change to correct one.".into()) } // i18n
    if c.number.is_empty() { c.number = b.changes[k].number.clone() }
    if b.changes.iter().any(|x| x.id != c.id && x.number.eq_ignore_ascii_case(&c.number)) { return Err(format!("{} is already in the budget-change log.", c.number)) } // i18n
    (c.status, c.log) = (b.changes[k].status.clone(), b.changes[k].log.clone());
    b.changes[k] = c;
    Ok(b.changes[k].id)
}

/// The next free number: BC-001, BC-002…
fn next_number(b: &Budget) -> String {
    (b.changes.len() + 1..).map(|n| format!("BC-{n:03}")).find(|x| !b.changes.iter().any(|c| c.number.eq_ignore_ascii_case(x))).unwrap_or_default()
}

/// Moves a change on: Draft → Submitted → Approved or Rejected, Submitted back to Draft. Approving a
/// transfer needs the money on the line it comes from.
pub fn status(p: &mut Project, id: u32, to: &str, by: &str, on: Option<NaiveDate>) -> Result<(), String> {
    let to = STATUSES.iter().find(|s| s.eq_ignore_ascii_case(to.trim())).ok_or("A change is Draft, Submitted, Approved or Rejected.")?; // i18n
    let cur = p.budget.current();
    let k = p.budget.changes.iter().position(|x| x.id == id).ok_or("There is no such budget change.")?; // i18n
    let c = &p.budget.changes[k];
    if c.closed() { return Err("Approved and rejected changes are history: raise a new change to correct one.".into()) } // i18n
    if c.status == *to { return Ok(()) }
    if *to == "Approved" {
        let line = if c.from != 0 { c.from } else if c.amount < 0.0 { c.to } else { 0 };
        let have = cur.get(&line).copied().unwrap_or(0.0);
        let need = c.amount.abs();
        if line != 0 && have + 0.004 < need { return Err(format!("{} has {} left, less than the change takes.", line_name(p, line), crate::fields::money(have, &p.currency))) } // i18n
    }
    let c = &mut p.budget.changes[k];
    c.status = to.to_string();
    c.log.push(Step { status: to.to_string(), by: by.trim().into(), on });
    Ok(())
}

/// Deletes a Draft change (a submitted one is withdrawn by moving it back to Draft first).
pub fn delete(p: &mut Project, id: u32) -> Result<(), String> {
    let k = p.budget.changes.iter().position(|x| x.id == id).ok_or("There is no such budget change.")?; // i18n
    if p.budget.changes[k].status != "Draft" { return Err("Only a Draft change can be deleted; a submitted, approved or rejected one stays in the log.".into()) } // i18n
    p.budget.changes.remove(k);
    Ok(())
}

/// Replaces the funding sources.
pub fn funding(p: &mut Project, funds: Vec<Fund>) -> Result<(), String> {
    if funds.len() > MAX_FUNDS { return Err("Too many funding sources.".into()) } // i18n
    for f in &funds {
        if f.name.trim().is_empty() { return Err("A funding source needs a name.".into()) } // i18n
        if f.tranches.iter().any(|t| !t.amount.is_finite() || t.from.is_none()) { return Err("Each amount of a funding source needs a date it is available from.".into()) } // i18n
    }
    p.budget.funds = funds;
    Ok(())
}

// ---------- what the budget shows ----------

/// One row of the budget: a WBS item (rolled up through the WBS), a line, or a total.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Row {
    pub uid: u32,
    pub id: String,
    pub wbs: String,
    pub name: String,
    pub level: u8,
    /// The row is an account itself (else it adds up the accounts under it).
    pub own: bool,
    pub code: String,
    /// The WBS item is no longer in the plan (deleted): its budget stays until moved.
    pub gone: bool,
    pub original: f64,
    /// The account's own original budget (the rows under it not counted).
    pub own_original: f64,
    pub approved: f64,
    pub current: f64,
    /// Submitted changes waiting for a decision.
    pub pending: f64,
    pub bac: f64,
    pub eac: f64,
    pub ac: f64,
    pub committed: f64,
    /// Current budget − EAC, and current budget − baseline cost.
    pub var: f64,
    pub var_bl: f64,
    /// "bad" (forecast over budget), "warn" (within 5 % of it), "ok", or "" (nothing to compare).
    pub key: String,
}

/// A change as the log shows it: with its lines' names, each line's budget after it (approved ones,
/// in log order: the running totals) and its decision.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct ChangeRow {
    #[serde(flatten)]
    pub c: Change,
    pub from_name: String,
    pub to_name: String,
    pub after_from: Option<f64>,
    pub after_to: Option<f64>,
    pub decided: Option<NaiveDate>,
    pub decided_by: String,
}

#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Out {
    pub rows: Vec<Row>,
    /// Each account on its own (the tasks it covers that no deeper account does), in plan order:
    /// these add up (sheets read them).
    #[serde(skip)]
    pub own_rows: Vec<Row>,
    /// Cost of tasks under no account.
    pub unallocated: Row,
    pub contingency: Row,
    pub reserve: Row,
    /// The accounts and the unallocated cost.
    pub total: Row,
    /// Accounts + contingency + management reserve: the whole approved budget.
    pub authorised: f64,
    pub locked: bool,
    pub changes: Vec<ChangeRow>,
    /// Changes per status (Draft, Submitted, Approved, Rejected).
    pub counts: [usize; 4],
    pub accounts: usize,
    /// Committed cost comes from the Procurement Register (switched on).
    pub committed_from: bool,
    /// WBS items that could become accounts: summaries in the top three levels without one (uid, WBS, ID, name, level).
    pub free: Vec<(u32, String, String, String, u8)>,
}

fn key(r: &Row) -> String {
    if r.current == 0.0 && r.eac == 0.0 { return String::new() }
    if r.var < -0.004 { "bad" } else if r.var < r.current.abs() * 0.05 { "warn" } else { "ok" }.into()
}

/// The figures of one account on its own (the tasks it covers that no deeper account does).
#[derive(Default, Clone, Copy)]
struct Fig { original: f64, approved: f64, current: f64, pending: f64, bac: f64, eac: f64, ac: f64, committed: f64 }
impl Fig {
    fn add(&mut self, o: &Fig) { self.original += o.original; self.approved += o.approved; self.current += o.current; self.pending += o.pending; self.bac += o.bac; self.eac += o.eac; self.ac += o.ac; self.committed += o.committed; }
    fn row(&self, r: Row) -> Row {
        let mut r = Row { original: r2(self.original), approved: r2(self.approved), current: r2(self.current), pending: r2(self.pending), bac: r2(self.bac), eac: r2(self.eac), ac: r2(self.ac), committed: r2(self.committed), ..r };
        (r.var, r.var_bl) = (r2(r.current - r.eac), r2(r.current - r.bac));
        r.key = key(&r);
        r
    }
}

/// The nearest account at or above each task (an index into `p.budget.accounts`), and each task's parent.
fn owners(p: &Project) -> (Vec<Option<usize>>, Vec<Option<usize>>) {
    let at: HashMap<u32, usize> = p.budget.accounts.iter().enumerate().map(|(k, a)| (a.task, k)).collect();
    let (mut own, mut parent) = (Vec::with_capacity(p.tasks.len()), Vec::with_capacity(p.tasks.len()));
    let mut stack: Vec<(u8, usize, Option<usize>)> = vec![];
    for (i, t) in p.tasks.iter().enumerate() {
        while stack.last().is_some_and(|x| x.0 >= t.level) { stack.pop(); }
        parent.push(stack.last().map(|x| x.1));
        let o = at.get(&t.uid).copied().or_else(|| stack.last().and_then(|x| x.2));
        own.push(o);
        stack.push((t.level, i, o));
    }
    (own, parent)
}

/// The budget against the plan's costs: each account and the WBS items above them, the lines, the totals and the log.
pub fn view(c: &Calc) -> Out {
    let (p, s) = (c.p, &c.s);
    let b = &p.budget;
    let n = b.accounts.len();
    let (own, parent) = owners(p);
    let mut f = vec![Fig::default(); n];
    let mut un = Fig::default();
    let cur = b.current();
    let mut lines = [Fig::default(); 2];
    for (k, a) in b.accounts.iter().enumerate() {
        let fig = if a.task == CONTINGENCY { &mut lines[0] } else if a.task == RESERVE { &mut lines[1] } else { &mut f[k] };
        fig.original = a.original;
    }
    for (k, a) in b.accounts.iter().enumerate() {
        let fig = if a.task == CONTINGENCY { &mut lines[0] } else if a.task == RESERVE { &mut lines[1] } else { &mut f[k] };
        fig.current = cur.get(&a.task).copied().unwrap_or(a.original);
        fig.approved = fig.current - a.original;
    }
    for x in b.changes.iter().filter(|x| x.status == "Submitted") {
        for l in [x.from, x.to].into_iter().filter(|&l| l != 0) {
            let v = x.effect(l);
            if l == CONTINGENCY { lines[0].pending += v } else if l == RESERVE { lines[1].pending += v } else if let Ok(k) = b.accounts.binary_search_by_key(&l, |a| a.task) { f[k].pending += v }
        }
    }
    for i in (0..p.tasks.len()).filter(|&i| !s.summary[i] && !s.off[i]) {
        let x = match own[i] { Some(k) => &mut f[k], None => &mut un };
        (x.bac, x.eac, x.ac) = (x.bac + c.ev.bac[i], x.eac + c.eac(i), x.ac + c.ev.ac[i]);
    }
    let committed_from = p.modules.iter().any(|m| m == "procurement");
    if committed_from {
        let at: HashMap<u32, usize> = p.tasks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect();
        for it in p.procurement.items.iter().filter(|it| it.actual[1].is_some() && p.procurement.counts(it)) {
            match at.get(&it.task).and_then(|&i| own[i]) { Some(k) => f[k].committed += it.value, None => un.committed += it.value }
        }
    }
    // The WBS items shown: every account's task and the summaries above it, in plan order.
    let pos: Vec<Option<usize>> = b.accounts.iter().map(|a| if a.task >= RESERVE { None } else { c.id_of.get(&a.task).map(|&k| k - 1) }).collect();
    let mut shown = vec![false; p.tasks.len()];
    for &i in pos.iter().flatten() { let mut j = Some(i); while let Some(x) = j { if shown[x] && x != i { break } shown[x] = true; j = parent[x]; } }
    // Accounts in plan order, with each one's figures, so a WBS item adds up the range of accounts under it.
    let mut order: Vec<(usize, usize)> = pos.iter().enumerate().filter_map(|(k, i)| i.map(|i| (i, k))).collect();
    order.sort_unstable();
    let mut pre = vec![Fig::default(); order.len() + 1];
    for (j, &(_, k)) in order.iter().enumerate() { let mut x = pre[j]; x.add(&f[k]); pre[j + 1] = x; }
    let sub = |a: usize, z: usize| { let mut x = Fig::default(); let (pa, pz) = (pre[a], pre[z]); x.add(&pz); x.original -= pa.original; x.approved -= pa.approved; x.current -= pa.current; x.pending -= pa.pending; x.bac -= pa.bac; x.eac -= pa.eac; x.ac -= pa.ac; x.committed -= pa.committed; x };
    let ends = |i: usize| { let l = p.tasks[i].level; let mut j = i + 1; while j < p.tasks.len() && p.tasks[j].level > l { j += 1 } j };
    let mut rows = vec![];
    for i in (0..p.tasks.len()).filter(|&i| shown[i]) {
        let t = &p.tasks[i];
        let (a, z) = (order.partition_point(|x| x.0 < i), order.partition_point(|x| x.0 < ends(i)));
        let acct = b.account(t.uid);
        rows.push(sub(a, z).row(Row { uid: t.uid, id: t.code.clone(), wbs: c.wbs[i].clone(), name: t.name.clone(), level: t.level, own: acct.is_some(), own_original: acct.map_or(0.0, |x| x.original), code: acct.map_or(String::new(), |x| x.code.clone()), ..Default::default() }));
    }
    for (k, a) in b.accounts.iter().enumerate().filter(|(k, a)| a.task < RESERVE && pos[*k].is_none()) {
        rows.push(f[k].row(Row { uid: a.task, name: line_name(p, a.task), own: true, gone: true, own_original: a.original, code: a.code.clone(), ..Default::default() }));
    }
    let own_rows: Vec<Row> = order.iter().map(|&(i, k)| f[k].row(Row { uid: p.tasks[i].uid, id: p.tasks[i].code.clone(), wbs: c.wbs[i].clone(), name: p.tasks[i].name.clone(), level: p.tasks[i].level, own: true, own_original: b.accounts[k].original, code: b.accounts[k].code.clone(), ..Default::default() }))
        .chain(rows.iter().filter(|r| r.gone).cloned()).collect();
    let mut tot = un;
    for (k, a) in b.accounts.iter().enumerate() { if a.task < RESERVE { tot.add(&f[k]) } }
    let line = |k: usize, uid: u32| lines[k].row(Row { uid, name: line_name(p, uid), own: true, own_original: b.original(uid), code: b.account(uid).map_or(String::new(), |x| x.code.clone()), ..Default::default() });
    let (contingency, reserve) = (line(0, CONTINGENCY), line(1, RESERVE));
    let total = tot.row(Row { name: "Total".into(), ..Default::default() }); // i18n
    let mut counts = [0; 4];
    for x in &b.changes { if let Some(k) = STATUSES.iter().position(|s| *s == x.status) { counts[k] += 1 } }
    Out {
        rows, own_rows, unallocated: un.row(Row { name: "Unallocated (tasks under no account)".into(), ..Default::default() }), // i18n
        authorised: r2(total.current + contingency.current + reserve.current), contingency, reserve, total, locked: b.locked(), changes: log(p), counts,
        accounts: b.accounts.iter().filter(|a| a.task < RESERVE).count(), committed_from,
        free: (0..p.tasks.len()).filter(|&i| s.summary[i] && p.tasks[i].level < 3 && b.account(p.tasks[i].uid).is_none()).take(1000).map(|i| { let t = &p.tasks[i]; (t.uid, c.wbs[i].clone(), t.code.clone(), t.name.clone(), t.level) }).collect(),
    }
}

/// The change log with names, decisions and each line's running total after every approved change.
pub fn log(p: &Project) -> Vec<ChangeRow> {
    let b = &p.budget;
    let mut run: BTreeMap<u32, f64> = b.accounts.iter().map(|a| (a.task, a.original)).collect();
    b.changes.iter().map(|x| {
        let (mut af, mut at) = (None, None);
        if x.approved() {
            for l in [x.from, x.to].into_iter().filter(|&l| l != 0) { *run.entry(l).or_default() += x.effect(l) }
            (af, at) = ((x.from != 0).then(|| r2(run[&x.from])), Some(r2(run.get(&x.to).copied().unwrap_or(0.0))));
        }
        let d = x.closed().then(|| x.log.last()).flatten();
        ChangeRow { c: x.clone(), from_name: line_name(p, x.from), to_name: line_name(p, x.to), after_from: af, after_to: at, decided: d.and_then(|s| s.on), decided_by: d.map_or(String::new(), |s| s.by.clone()) }
    }).collect()
}

// ---------- funding against spend ----------

/// Cumulative funds available against the cumulative planned (baseline) and forecast spend, per
/// period (week or month); periods where the forecast spend passes the funds are short.
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Funding {
    pub unit: String,
    /// Each period's first and last day (day numbers, as the S-curves give them).
    pub buckets: Vec<i64>,
    pub ends: Vec<i64>,
    pub funds: Vec<f64>,
    pub planned: Vec<f64>,
    pub forecast: Vec<f64>,
    /// Actual cost, cumulative, up to the status date.
    pub actual: Vec<Option<f64>>,
    pub short: Vec<bool>,
    /// Forecast spend − funds where short (else 0).
    pub gap: Vec<f64>,
    pub first_short: Option<i64>,
    pub max_gap: f64,
    pub periods_short: usize,
    pub total_funds: f64,
    pub total_forecast: f64,
    pub total_planned: f64,
    pub status_day: i64,
    pub sources: Vec<Fund>,
    /// Each source's total.
    pub source_totals: Vec<f64>,
}

pub fn funding_view(c: &Calc, unit: &str) -> Funding {
    let unit = if unit == "week" { "week" } else { "month" };
    let k = crate::report::curve(c, unit);
    let b = &c.p.budget;
    let cum = |v: &[f64]| v.iter().scan(0.0, |a, x| { *a += x; Some(r2(*a)) }).collect::<Vec<f64>>();
    let next = |d: i64| crate::load::buckets(d, d + 400, unit).get(1).copied().unwrap_or(d + 7);
    let ends: Vec<i64> = (0..k.buckets.len()).map(|j| k.buckets.get(j + 1).copied().unwrap_or_else(|| next(k.buckets[j])) - 1).collect();
    let tr: Vec<(i64, f64)> = b.funds.iter().flat_map(|f| f.tranches.iter().filter_map(|t| Some((crate::cal::at(t.from?) / crate::cal::DAY, t.amount)))).collect();
    let funds: Vec<f64> = ends.iter().map(|&e| r2(tr.iter().filter(|t| t.0 <= e).map(|t| t.1).sum())).collect();
    let (planned, forecast, act) = (cum(&k.planned), cum(&k.forecast), cum(&k.actual));
    let actual = (0..act.len()).map(|j| (k.buckets[j] <= k.status_day).then_some(act[j])).collect();
    let on = !tr.is_empty();
    let short: Vec<bool> = (0..ends.len()).map(|j| on && forecast[j] > funds[j] + 0.004).collect();
    let gap: Vec<f64> = (0..ends.len()).map(|j| if short[j] { r2(forecast[j] - funds[j]) } else { 0.0 }).collect();
    Funding {
        unit: unit.into(), first_short: short.iter().position(|x| *x).map(|j| k.buckets[j]), max_gap: gap.iter().copied().fold(0.0, f64::max), periods_short: short.iter().filter(|x| **x).count(),
        total_funds: r2(tr.iter().map(|t| t.1).sum()), total_forecast: forecast.last().copied().unwrap_or(0.0), total_planned: planned.last().copied().unwrap_or(0.0), status_day: k.status_day,
        source_totals: b.funds.iter().map(|f| r2(f.tranches.iter().map(|t| t.amount).sum())).collect(), sources: b.funds.clone(),
        buckets: k.buckets, ends, funds, planned, forecast, actual, short, gap,
    }
}

// ---------- export, import, text ----------

pub const HEAD: [&str; 15] = ["WBS", "Activity ID", "Name", "Account", "Original budget", "Approved changes", "Current budget", "Pending changes", "Baseline cost", "Forecast (EAC)", "Actual cost", "Committed", "Budget less EAC", "Budget less baseline", "Level"]; // i18n
pub const LOG_HEAD: [&str; 12] = ["Change", "Date", "Title", "Reason", "From", "To", "Amount", "Status", "Raised by", "Decided", "Decided by", "Current budget after"]; // i18n

/// The accounts table (as the view shows it, the Original budget column holding each account's own
/// figure so the sheet can be filled in and read back) and the change log, as workbook sheets.
pub fn sheets(o: &Out) -> Vec<crate::io::book::Sheet> {
    use crate::io::book::{Cell as C, Sheet};
    let num = C::Num;
    let row = |r: &Row, own: bool| vec![C::from(r.wbs.as_str()), C::from(r.id.as_str()), C::from(r.name.as_str()), C::from(r.code.as_str()), if own { num(r.own_original) } else { C::Empty }, num(r.approved), num(r.current), num(r.pending), num(r.bac), num(r.eac), num(r.ac), num(r.committed), num(r.var), num(r.var_bl), num(r.level as f64 + 1.0)];
    let mut a = vec![HEAD.iter().map(|h| C::from(*h)).collect::<Vec<_>>()];
    a.extend(o.rows.iter().filter(|r| !r.gone).map(|r| row(r, r.own)));
    a.extend([row(&o.unallocated, false), row(&o.contingency, true), row(&o.reserve, true), row(&o.total, false)]);
    let mut l = vec![LOG_HEAD.iter().map(|h| C::from(*h)).collect::<Vec<_>>()];
    l.extend(o.changes.iter().map(|x| vec![C::from(x.c.number.as_str()), C::from(x.c.date), C::from(x.c.title.as_str()), C::from(x.c.reason.as_str()), C::from(x.from_name.as_str()), C::from(x.to_name.as_str()), num(x.c.amount), C::from(x.c.status.as_str()), C::from(x.c.by.as_str()), C::from(x.decided), C::from(x.decided_by.as_str()), x.after_to.map_or(C::Empty, num)]));
    vec![Sheet { name: "Budget".into(), widths: vec![8.0, 12.0, 36.0, 10.0, 14.0, 14.0, 14.0, 14.0, 14.0, 14.0, 14.0, 14.0, 14.0, 14.0, 6.0], rows: a }, // i18n
        Sheet { name: "Budget changes".into(), widths: vec![10.0, 12.0, 30.0, 30.0, 26.0, 26.0, 14.0, 11.0, 16.0, 12.0, 16.0, 16.0], rows: l }] // i18n
}

/// Writes the budget as a workbook (.xlsx, .ods: both sheets) or one sheet as CSV (`what`: "changes" for the log, else the accounts).
pub fn write(path: &std::path::Path, o: &Out, what: &str) -> Result<(), String> {
    use crate::io::book::Cell as C;
    let sh = sheets(o);
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
        let q = |s: &str| if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
        let cell = |c: &C| match c { C::Empty => String::new(), C::Text(s) => q(s), C::Num(v) => v.to_string(), C::Date(d) => d.to_string() };
        let t: String = sh[usize::from(what == "changes")].rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join(",") + "\r\n").collect();
        return std::fs::write(path, t).map_err(|e| e.to_string());
    }
    crate::io::book::write(path, &sh)
}

/// What an import of original budgets would set (nothing is set until the user says so).
#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Import {
    pub set: Vec<Account>,
    /// (line name, original before, original read) for each account that changes or is new.
    pub changes: Vec<(String, f64, f64)>,
    pub lines: usize,
    pub same: usize,
    pub total: f64,
    pub unknown: Vec<String>,
    pub problems: Vec<String>,
}

/// Reads a sheet of original budgets: the line by Activity ID, else WBS number, else a name only one
/// task has (Contingency and Management reserve by name); the amount from the Original budget column
/// (or Budget, Amount); an Account column sets the account's code. A blank amount is left out. Rows
/// for summaries adding up accounts below (exported, no amount) are left as they are.
pub fn import(p: &Project, rows: &[Vec<String>]) -> Result<Import, String> {
    let (head, body) = rows.split_first().ok_or("The file has no rows.")?; // i18n
    let h: Vec<String> = head.iter().map(|x| x.trim().to_lowercase()).collect();
    let col = |names: &[&str]| h.iter().position(|x| names.contains(&x.as_str()));
    let ca = col(&["original budget", "original", "budget", "amount"]).ok_or("The sheet needs an Original budget column.")?; // i18n
    let (cw, ci, cn, cc) = (col(&["wbs"]), col(&["activity id", "id", "task id"]), col(&["name", "wbs item", "task", "task name"]), col(&["account", "cost account", "account code"]));
    let w = wbs(p);
    let mut out = Import::default();
    let mut seen = std::collections::HashSet::new();
    for (n, r) in body.iter().enumerate() {
        let get = |k: Option<usize>| k.and_then(|k| r.get(k)).map(|x| x.trim()).unwrap_or("");
        let v = get(Some(ca));
        if v.is_empty() || r.iter().all(|x| x.trim().is_empty()) { continue }
        out.lines += 1;
        let Ok(amount) = v.replace([',', ' '], "").trim_start_matches(|ch: char| !ch.is_ascii_digit() && ch != '-' && ch != '.').parse::<f64>() else { out.problems.push(format!("Line {}: “{v}” is not an amount.", n + 2)); continue }; // i18n
        if !amount.is_finite() || amount < 0.0 { out.problems.push(format!("Line {}: an original budget is 0 or more.", n + 2)); continue } // i18n
        let name = get(cn);
        let line = match name.to_lowercase().as_str() { "contingency" => Some(CONTINGENCY), "management reserve" | "reserve" => Some(RESERVE), _ => None }
            .or_else(|| { let id = get(ci); (!id.is_empty()).then(|| p.tasks.iter().find(|t| t.code.eq_ignore_ascii_case(id)).map(|t| t.uid)).flatten() })
            .or_else(|| { let x = get(cw); (!x.is_empty()).then(|| w.iter().position(|y| y == x).map(|k| p.tasks[k].uid)).flatten() })
            .or_else(|| find_line(p, name).filter(|&l| l < RESERVE));
        let Some(line) = line else { let x = format!("{} {} {}", get(cw), get(ci), name).trim().to_string(); if !out.unknown.contains(&x) { out.unknown.push(x) } continue };
        if !seen.insert(line) { out.problems.push(format!("Line {}: {} is given twice; the first is kept.", n + 2, line_name(p, line))); continue } // i18n
        let code = cc.map_or_else(|| p.budget.account(line).map_or(String::new(), |a| a.code.clone()), |_| get(cc).to_string());
        let was = p.budget.account(line);
        if was.is_none() && amount == 0.0 && code.is_empty() { continue }
        let a = Account { task: line, original: r2(amount), code };
        out.total += a.original;
        if was.is_some_and(|x| *x == a) { out.same += 1; continue }
        out.changes.push((line_name(p, line), was.map_or(0.0, |x| x.original), a.original));
        out.set.push(a);
    }
    out.total = r2(out.total);
    if p.budget.locked() && out.changes.iter().any(|x| (x.1 - x.2).abs() > 0.004) { out.problems.push("Original budgets are fixed once a budget change is approved: raise a budget change (an increase, a decrease or a transfer) instead.".into()) } // i18n
    Ok(out)
}

/// The budget in words, for the command line.
pub fn text(p: &Project, o: &Out, f: Option<&Funding>) -> String {
    let m = |v: f64| crate::fields::money(v, &p.currency);
    let mut s = format!("Budget of {}: {} authorised ({} in {} accounts, contingency {}, management reserve {})\n", p.name, m(o.authorised), m(o.total.current), o.accounts, m(o.contingency.current), m(o.reserve.current));
    s += &format!("{:<10} {:<40} {:>16} {:>16} {:>16} {:>16} {:>16} {:>16}\n", "WBS", "Name", "Current budget", "Baseline", "Forecast (EAC)", "Actual", "Committed", "Budget - EAC");
    for r in o.rows.iter().chain([&o.unallocated, &o.contingency, &o.reserve, &o.total]) {
        let name = format!("{}{}", "  ".repeat(r.level as usize), r.name);
        s += &format!("{:<10} {:<40} {:>16} {:>16} {:>16} {:>16} {:>16} {:>16}{}\n", r.wbs, name.chars().take(40).collect::<String>(), m(r.current), m(r.bac), m(r.eac), m(r.ac), m(r.committed), m(r.var), if r.key == "bad" { "  over" } else { "" });
    }
    s += &format!("Changes: {} draft, {} submitted ({} pending), {} approved, {} rejected\n", o.counts[0], o.counts[1], m(o.changes.iter().filter(|x| x.c.status == "Submitted").map(|x| x.c.amount).sum()), o.counts[2], o.counts[3]);
    if let Some(f) = f.filter(|f| !f.sources.is_empty()) {
        s += &format!("Funding: {} from {} sources against {} forecast spend; ", m(f.total_funds), f.sources.len(), m(f.total_forecast));
        s += &match f.first_short { Some(d) => format!("short in {} periods from {} (at most {})\n", f.periods_short, crate::cal::date_of(d * crate::cal::DAY), m(f.max_gap)), None => "enough in every period\n".into() };
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::{Doc, Op};
    const F: &str = "%Y-%m-%d";
    fn d(m: u32, dd: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2026, m, dd).unwrap() }
    /// Two phases of two tasks each (cost by fixed cost), baselined.
    fn plan() -> Doc {
        let mut p = Project::new("Budget test", d(11, 2));
        for (n, lv, cost) in [("Engineering", 0, 0.0), ("Design", 1, 1000.0), ("Drawings", 1, 2000.0), ("Construction", 0, 0.0), ("Civil", 1, 5000.0), ("Steel", 1, 3000.0)] {
            let mut t = p.new_task(n, lv, if lv == 1 { 4800 } else { 0 });
            t.fixed_cost = cost;
            p.tasks.push(t);
        }
        let mut doc = Doc::new(p);
        doc.apply(Op::Baseline { uids: vec![], clear: false, n: 0 }, F).unwrap();
        doc
    }
    fn uid(p: &Project, n: &str) -> u32 { p.tasks.iter().find(|t| t.name == n).unwrap().uid }
    fn acc(task: u32, original: f64) -> Account { Account { task, original, code: String::new() } }
    fn ch(from: u32, to: u32, amount: f64, title: &str) -> Change { Change { from, to, amount, title: title.into(), date: Some(d(11, 10)), by: "PM".into(), ..Default::default() } }
    fn view_of(p: &Project) -> Out { view(&Calc::new(p, F, d(11, 20))) }
    fn row<'a>(o: &'a Out, n: &str) -> &'a Row { o.rows.iter().find(|r| r.name == n).unwrap() }

    #[test]
    fn accounts_roll_up_through_the_wbs_against_baseline_forecast_and_actual() {
        let mut doc = plan();
        let (eng, des, con) = (uid(&doc.p, "Engineering"), uid(&doc.p, "Design"), uid(&doc.p, "Construction"));
        let steps = doc.undo_steps();
        doc.apply(Op::BudgetSet { set: vec![acc(des, 1200.0), Account { task: eng, original: 1800.0, code: "CA-1".into() }, acc(con, 7000.0), acc(CONTINGENCY, 500.0), acc(RESERVE, 250.0)], remove: vec![] }, F).unwrap();
        assert_eq!(doc.undo_steps(), steps + 1, "one Undo step for the whole edit");
        let o = view_of(&doc.p);
        // Engineering holds its own 1800 (covering Drawings) and Design's 1200 below it.
        let e = row(&o, "Engineering");
        assert_eq!((e.own, e.code.as_str(), e.current, e.bac, e.eac, e.var), (true, "CA-1", 3000.0, 3000.0, 3000.0, 0.0));
        assert_eq!((row(&o, "Design").current, row(&o, "Design").bac), (1200.0, 1000.0));
        let c = row(&o, "Construction");
        assert_eq!((c.current, c.bac, c.var_bl, c.key.as_str()), (7000.0, 8000.0, -1000.0, "bad"));
        assert_eq!((o.total.current, o.total.bac, o.unallocated.bac, o.contingency.current, o.reserve.current, o.authorised), (10_000.0, 11_000.0, 0.0, 500.0, 250.0, 10_750.0));
        assert_eq!(o.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Engineering", "Design", "Construction"]);
        // Cost of a task under no account is unallocated; the totals still reconcile with the plan.
        doc.apply(Op::BudgetSet { set: vec![], remove: vec![con] }, F).unwrap();
        let o = view_of(&doc.p);
        assert_eq!((o.unallocated.bac, o.total.bac, o.total.current), (8000.0, 11_000.0, 3000.0));
        // Actual cost to date: Civil half done.
        let civil = uid(&doc.p, "Civil");
        doc.apply(Op::BudgetSet { set: vec![acc(con, 7000.0)], remove: vec![] }, F).unwrap();
        doc.apply(Op::Set { uid: civil, field: "pct".into(), value: "50".into() }, F).unwrap();
        let o = view_of(&doc.p);
        let c = row(&o, "Construction");
        assert_eq!((c.ac, c.eac, c.var), (2500.0, 8000.0, -1000.0));
    }

    #[test]
    fn only_approved_changes_move_the_current_budget_and_history_is_never_rewritten() {
        let mut doc = plan();
        let des = uid(&doc.p, "Design");
        doc.apply(Op::BudgetSet { set: vec![acc(des, 1000.0)], remove: vec![] }, F).unwrap();
        doc.apply(Op::BudgetChange(ch(0, des, 400.0, "Extra design reviews")), F).unwrap();
        let o = view_of(&doc.p);
        let id = o.changes[0].c.id;
        assert_eq!((o.changes[0].c.number.as_str(), o.changes[0].c.status.as_str(), row(&o, "Design").current), ("BC-001", "Draft", 1000.0));
        doc.apply(Op::BudgetStatus { id, status: "Submitted".into(), by: "PM".into(), on: Some(d(11, 11)) }, F).unwrap();
        let o = view_of(&doc.p);
        assert_eq!((row(&o, "Design").current, row(&o, "Design").pending), (1000.0, 400.0), "a submitted change is pending, not in the budget");
        // A draft or submitted change can be edited; its status and log stay.
        let mut e = o.changes[0].c.clone();
        e.amount = 450.0;
        e.status = "Approved".into();
        doc.apply(Op::BudgetChange(e), F).unwrap();
        assert_eq!(doc.p.budget.changes[0].status, "Submitted");
        doc.apply(Op::BudgetStatus { id, status: "Approved".into(), by: "Sponsor".into(), on: Some(d(11, 12)) }, F).unwrap();
        let o = view_of(&doc.p);
        assert_eq!((row(&o, "Design").current, row(&o, "Design").approved, row(&o, "Design").original, o.locked), (1450.0, 450.0, 1000.0, true));
        assert_eq!((o.changes[0].decided, o.changes[0].decided_by.as_str(), o.changes[0].after_to, o.changes[0].c.log.len()), (Some(d(11, 12)), "Sponsor", Some(1450.0), 3));
        // History: no edit, no status change, no delete of an approved change; originals are fixed.
        let mut e = o.changes[0].c.clone();
        e.amount = 1.0;
        assert!(doc.apply(Op::BudgetChange(e), F).is_err());
        assert!(doc.apply(Op::BudgetStatus { id, status: "Rejected".into(), by: "X".into(), on: None }, F).is_err());
        assert!(doc.apply(Op::BudgetDelete { id }, F).is_err());
        assert!(doc.apply(Op::BudgetSet { set: vec![acc(des, 2000.0)], remove: vec![] }, F).is_err());
        assert!(doc.apply(Op::BudgetSet { set: vec![], remove: vec![des] }, F).is_err());
        // A correction is a new change; a rejected one moves nothing.
        doc.apply(Op::BudgetChange(ch(0, des, -50.0, "Correct BC-001")), F).unwrap();
        doc.apply(Op::BudgetChange(ch(0, des, 9999.0, "Gold plating")), F).unwrap();
        let ids: Vec<u32> = doc.p.budget.changes.iter().map(|c| c.id).collect();
        doc.apply(Op::BudgetStatus { id: ids[1], status: "Approved".into(), by: "Sponsor".into(), on: Some(d(11, 13)) }, F).unwrap();
        doc.apply(Op::BudgetStatus { id: ids[2], status: "Rejected".into(), by: "Sponsor".into(), on: Some(d(11, 13)) }, F).unwrap();
        let o = view_of(&doc.p);
        assert_eq!((row(&o, "Design").current, o.counts, o.changes[1].after_to), (1400.0, [0, 0, 2, 1], Some(1400.0)));
        // A draft can be deleted; Undo brings it back.
        doc.apply(Op::BudgetChange(ch(0, des, 10.0, "Draft only")), F).unwrap();
        let last = doc.p.budget.changes.last().unwrap().id;
        doc.apply(Op::BudgetDelete { id: last }, F).unwrap();
        assert_eq!(doc.p.budget.changes.len(), 3);
        doc.undo();
        assert_eq!(doc.p.budget.changes.len(), 4);
    }

    #[test]
    fn transfers_conserve_the_total_and_contingency_draws_down() {
        let mut doc = plan();
        let (des, dra) = (uid(&doc.p, "Design"), uid(&doc.p, "Drawings"));
        doc.apply(Op::BudgetSet { set: vec![acc(des, 1000.0), acc(dra, 2000.0), acc(CONTINGENCY, 600.0), acc(RESERVE, 300.0)], remove: vec![] }, F).unwrap();
        let before = view_of(&doc.p).authorised;
        for c in [ch(des, dra, 250.0, "Move to drawings"), ch(CONTINGENCY, des, 400.0, "Draw down contingency"), ch(RESERVE, CONTINGENCY, 100.0, "Top up contingency")] {
            doc.apply(Op::BudgetChange(c), F).unwrap();
            let id = doc.p.budget.changes.last().unwrap().id;
            doc.apply(Op::BudgetStatus { id, status: "Approved".into(), by: "Sponsor".into(), on: Some(d(11, 12)) }, F).unwrap();
        }
        let o = view_of(&doc.p);
        assert_eq!((row(&o, "Design").current, row(&o, "Drawings").current, o.contingency.current, o.reserve.current), (1150.0, 2250.0, 300.0, 200.0));
        assert_eq!(o.authorised, before, "transfers move money, they never make it");
        assert_eq!((o.changes[1].after_from, o.changes[1].after_to), (Some(200.0), Some(1150.0)), "running totals of both lines");
        // Drawing down more than is left is refused at approval.
        doc.apply(Op::BudgetChange(ch(CONTINGENCY, dra, 301.0, "Too much")), F).unwrap();
        let id = doc.p.budget.changes.last().unwrap().id;
        let e = doc.apply(Op::BudgetStatus { id, status: "Approved".into(), by: "Sponsor".into(), on: None }, F).unwrap_err();
        assert!(e.contains("Contingency has $300.00 left"), "{e}");
        // An increase changes the total; a bad change is refused.
        doc.apply(Op::BudgetChange(ch(0, dra, 1000.0, "Client variation")), F).unwrap();
        let id = doc.p.budget.changes.last().unwrap().id;
        doc.apply(Op::BudgetStatus { id, status: "Approved".into(), by: "Sponsor".into(), on: None }, F).unwrap();
        assert_eq!(view_of(&doc.p).authorised, before + 1000.0);
        for bad in [ch(des, des, 1.0, "Same"), ch(0, 0, 1.0, "None"), ch(des, dra, -5.0, "Negative transfer"), ch(0, des, 0.0, "Nothing"), ch(0, 999, 1.0, "No such")] {
            assert!(doc.apply(Op::BudgetChange(bad.clone()), F).is_err(), "{}", bad.title);
        }
    }

    #[test]
    fn funding_shortfall_periods_are_flagged() {
        let mut doc = plan();
        let civil = uid(&doc.p, "Civil");
        let o = Calc::new(&doc.p, F, d(11, 20));
        assert!(funding_view(&o, "week").short.iter().all(|x| !x), "no sources: no check");
        // Enough to start with, the rest late: the forecast passes the funds in between.
        let fund = Fund { name: "Owner equity".into(), tranches: vec![Tranche { from: Some(d(10, 1)), amount: 3000.0 }, Tranche { from: Some(d(11, 9)), amount: 20_000.0 }], ..Default::default() };
        doc.apply(Op::Funding { funds: vec![fund] }, F).unwrap();
        let _ = civil;
        let f = funding_view(&Calc::new(&doc.p, F, d(11, 20)), "week");
        assert_eq!((f.total_funds, f.total_forecast, f.total_planned), (23_000.0, 11_000.0, 11_000.0));
        assert!(f.periods_short > 0 && f.first_short.is_some(), "{f:?}");
        let j = f.short.iter().position(|x| *x).unwrap();
        assert!(f.forecast[j] > f.funds[j] && f.gap[j] == f.forecast[j] - f.funds[j]);
        assert!(!*f.short.last().unwrap(), "covered once the second tranche comes");
        assert_eq!(f.funds.len(), f.buckets.len());
        assert!(f.buckets.iter().zip(&f.ends).all(|(a, z)| z >= a));
        // A source without dates is refused.
        assert!(doc.apply(Op::Funding { funds: vec![Fund { name: "Loan".into(), tranches: vec![Tranche { from: None, amount: 1.0 }], ..Default::default() }] }, F).is_err());
        assert!(doc.apply(Op::Funding { funds: vec![Fund { name: " ".into(), ..Default::default() }] }, F).is_err());
    }

    #[test]
    fn a_deleted_wbs_item_keeps_its_budget_until_it_is_moved() {
        let mut doc = plan();
        let dra = uid(&doc.p, "Drawings");
        doc.apply(Op::BudgetSet { set: vec![acc(dra, 2000.0)], remove: vec![] }, F).unwrap();
        doc.apply(Op::Delete { uids: vec![dra] }, F).unwrap();
        let o = view_of(&doc.p);
        assert_eq!(doc.p.budget.accounts.len(), 1);
        let g = o.rows.iter().find(|r| r.gone).unwrap();
        assert_eq!((g.current, g.name.starts_with("Deleted WBS item"), o.total.current), (2000.0, true, 2000.0));
        // It can be moved to another account by a transfer.
        let des = uid(&doc.p, "Design");
        doc.apply(Op::BudgetChange(ch(dra, des, 2000.0, "Drawings merged into design")), F).unwrap();
        let id = doc.p.budget.changes.last().unwrap().id;
        doc.apply(Op::BudgetStatus { id, status: "Approved".into(), by: "PM".into(), on: None }, F).unwrap();
        assert_eq!(row(&view_of(&doc.p), "Design").current, 2000.0);
    }

    #[test]
    fn the_budget_goes_out_as_a_sheet_and_comes_back() {
        let mut doc = plan();
        let (eng, des, con) = (uid(&doc.p, "Engineering"), uid(&doc.p, "Design"), uid(&doc.p, "Construction"));
        doc.apply(Op::BudgetSet { set: vec![Account { task: eng, original: 1800.0, code: "CA-1".into() }, acc(des, 1200.5), acc(con, 7000.0), acc(CONTINGENCY, 500.0)], remove: vec![] }, F).unwrap();
        doc.apply(Op::BudgetChange(ch(CONTINGENCY, des, 100.0, "Draw down")), F).unwrap();
        let o = view_of(&doc.p);
        let dir = std::env::temp_dir().join(format!("datum-budget-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for ext in ["xlsx", "csv"] {
            let f = dir.join(format!("b.{ext}"));
            write(&f, &o, "accounts").unwrap();
            let (_, rows) = crate::io::table::read_sheet(&f, Some("Budget")).or_else(|_| crate::io::table::read_sheet(&f, None)).unwrap();
            assert_eq!(rows[0][4], "Original budget");
            // Read back into the same plan: nothing changes.
            let im = import(&doc.p, &rows).unwrap();
            assert!(im.set.is_empty() && im.unknown.is_empty() && im.problems.is_empty(), "{ext}: {im:?}");
            assert_eq!((im.same, im.total), (4, 10_500.5));
            // Into a plan without a budget: the same accounts, the codes too.
            let mut q = doc.p.clone();
            q.budget = Budget::default();
            let im = import(&q, &rows).unwrap();
            let mut got = im.set.clone();
            got.sort_by_key(|a| a.task);
            assert_eq!(got, doc.p.budget.accounts, "{ext}");
        }
        write(&dir.join("log.csv"), &o, "changes").unwrap();
        assert!(std::fs::read_to_string(dir.join("log.csv")).unwrap().contains("BC-001"));
        // Unknown rows and bad amounts are listed, not guessed.
        let rows: Vec<Vec<String>> = [["Activity ID", "Name", "Original budget"], ["", "No such thing", "10"], ["", "Construction", "abc"], ["", "Construction", "7500"]].iter().map(|r| r.iter().map(|x| x.to_string()).collect()).collect();
        let im = import(&doc.p, &rows).unwrap();
        assert_eq!((im.unknown.len(), im.problems.len(), im.set.len(), im.changes[0].1, im.changes[0].2), (1, 1, 1, 7000.0, 7500.0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn assistants_and_report_packs_see_the_budget_but_never_approve() {
        let mut doc = plan();
        let des = uid(&doc.p, "Design");
        doc.apply(Op::BudgetSet { set: vec![acc(des, 1000.0), acc(CONTINGENCY, 500.0)], remove: vec![] }, F).unwrap();
        doc.apply(Op::Funding { funds: vec![Fund { name: "Loan".into(), tranches: vec![Tranche { from: Some(d(11, 1)), amount: 4000.0 }], ..Default::default() }] }, F).unwrap();
        let today = d(11, 20);
        let r = crate::assist::call(&mut doc, F, today, "add_budget_change", &serde_json::json!({ "title": "Extra review", "amount": 150, "from": "contingency", "to": "Design", "reason": "Client comments" })).unwrap();
        assert_eq!((r[0]["status"].as_str(), r[0]["number"].as_str(), r[0]["from_name"].as_str()), (Some("Draft"), Some("BC-001"), Some("Contingency")));
        let id = doc.p.budget.changes[0].id;
        for st in ["Approved", "rejected"] {
            let op = serde_json::json!({ "operation": { "BudgetStatus": { "id": id, "status": st } } });
            assert!(crate::assist::call(&mut doc, F, today, "apply_operation", &op).is_err_and(|e| e.contains("in the window")), "{st}");
        }
        assert!(crate::assist::call(&mut doc, F, today, "apply_operation", &serde_json::json!({ "operation": { "BudgetStatus": { "id": id, "status": "Submitted" } } })).is_ok());
        let g = crate::assist::call(&mut doc, F, today, "get_budget", &serde_json::json!({})).unwrap();
        assert_eq!((g["rows"][0]["pending"].as_f64(), g["contingency"]["current"].as_f64(), g["funding"]["total_funds"].as_f64()), (Some(150.0), Some(500.0), Some(4000.0)));
        assert!(g["funding"]["periods_short"].as_u64().unwrap() > 0);
        let l = crate::assist::call(&mut doc, F, today, "list_budget_changes", &serde_json::json!({ "status": "submitted" })).unwrap();
        assert_eq!(l.as_array().map(Vec::len), Some(1));
        // The three report pack items.
        let c = Calc::new(&doc.p, F, today);
        let mut k = crate::pack::from_template("monthly", "M");
        k.items = ["budget", "budgetchanges", "funding"].iter().map(|x| crate::pack::Item { kind: x.to_string(), ..Default::default() }).collect();
        let deck = crate::pack::build(&c, &k);
        let kinds: Vec<&str> = deck.slides.iter().map(|s| s.kind.as_str()).collect();
        assert_eq!(kinds, ["budget", "budgetchanges", "funding"]);
        assert!(matches!(&deck.slides[0].blocks[0], crate::pack::Block::Table(t) if t.rows.iter().any(|r| r[0].contains("Design")) && t.marks.last().map(String::as_str) == Some("sum")));
        assert!(matches!(&deck.slides[2].blocks[0], crate::pack::Block::Chart(ch) if ch.series.len() == 3) && deck.slides[2].sub.starts_with("Short in"));
        // The command line's words.
        let t = text(&doc.p, &view(&c), Some(&funding_view(&c, "week")));
        assert!(t.contains("Contingency") && t.contains("1 submitted") && t.contains("short in"), "{t}");
    }
}
