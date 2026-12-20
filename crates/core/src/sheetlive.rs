//! The plan's workbook kept between calls: built once, then brought up to date from what changed (a
//! cell, a paste, the plan's data, a name) and worked out again only where that reaches. Each
//! recalculation runs on a worker with a time budget: when it runs past it, the formulas that take
//! too long are found and stopped (they show #CALC!), and the rest of the sheet stays usable.
use crate::fields::Calc;
use crate::model::SheetData;
use crate::sheet::{self, ChartData, SheetOut, Shown, BUILT_IN};
use gridcraft_core::{CellRef, Value};
use gridcraft_formula::Expr;
use gridcraft_model::Workbook;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{mpsc, Arc};
use std::time::Duration;

type Key = (usize, CellRef);

/// The workbook and what it was built from.
struct State {
    wb: Workbook,
    calc: gridcraft_calc::Calc,
    /// What a full rebuild follows: the date format, the currency and every sheet's name, in order.
    shape: Vec<String>,
    /// What formulas with a table reference are written against: the Tasks columns and the tables' rows.
    tables: String,
    /// Each tab's cells and formats as built.
    inputs: Vec<(BTreeMap<String, String>, BTreeMap<String, String>)>,
}

pub struct Live {
    st: Option<State>,
    /// Formulas stopped for taking too long: (tab name in lower case, cell) → the input that was stopped.
    stopped: HashMap<(String, String), String>,
    /// Dashboard formulas stopped, as the workbook reads them.
    stopped_eval: HashSet<String>,
    /// Time one recalculation may take before its slow formulas are looked for and stopped.
    pub budget: Duration,
    /// Formulas worked out by the last recalculation (0 when nothing changed).
    pub last_cells: usize,
}

impl Default for Live {
    fn default() -> Self { Live { st: None, stopped: HashMap::new(), stopped_eval: HashSet::new(), budget: Duration::from_secs(3), last_cells: 0 } }
}

/// Stack for the worker: formulas nest and call each other.
const STACK: usize = 32 << 20;

/// Runs `f` on a worker and waits at most `budget` for it: None when it takes longer (it is left to
/// finish on its own; the engine bounds every formula, so it does). A panic comes back as a panic.
fn timed<T: Send + 'static>(budget: Duration, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new().name("sheets".into()).stack_size(STACK)
        .spawn(move || { let _ = tx.send(std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))); }).ok()?;
    match rx.recv_timeout(budget) {
        Ok(Ok(t)) => Some(t),
        Ok(Err(e)) => std::panic::resume_unwind(e),
        Err(_) => None,
    }
}

/// A formula as written for any cell (its relative references counted from the cell), so the same
/// formula filled down or across reads the same.
fn shape_of(e: &Expr, at: CellRef) -> String {
    gridcraft_formula::printer::print(&gridcraft_formula::adjust::shift_relative(e.clone(), 500_000 - at.row as i64, 8_000 - at.col as i64))
}

/// Works out the formulas of sheets `tabs` one at a time, in order, each on a worker with `per` to
/// do it; one that takes longer is stopped, and so is every other cell with the same formula. Each
/// value goes back into the workbook for the formulas after it. Gives the stopped cells and the
/// workbook with every value found.
fn triage(mut wb: Workbook, tabs: std::ops::Range<usize>, per: Duration) -> (Vec<Key>, Workbook) {
    let mut keys: Vec<(Key, Arc<Expr>)> = tabs.flat_map(|i| wb.sheets[i].cells.iter().filter_map(|(at, x)| Some(((i, at), x.formula.as_ref()?.expr_arc()?))).collect::<Vec<_>>()).collect();
    keys.sort_by_key(|((s, c), _)| (*s, c.row, c.col));
    let (mut slow, mut shapes) = (vec![], HashSet::new());
    while !keys.is_empty() {
        let (tx, rx) = mpsc::channel::<(usize, Option<Value>)>();
        let (w, ks) = (wb.clone(), keys.clone());
        let go = std::thread::Builder::new().name("sheets".into()).stack_size(STACK).spawn(move || {
            let mut w = w;
            for (i, ((s, at), e)) in ks.iter().enumerate() {
                if tx.send((i, None)).is_err() { return }
                let v = gridcraft_calc::recalc::evaluate_expr(&w, *s, *at, e);
                if let Some(x) = w.sheet_mut(*s).and_then(|sh| sh.cells.get_mut(*at)) { x.value = v.clone() }
                if tx.send((i, Some(v))).is_err() { return }
            }
        });
        if go.is_err() { break }
        let mut cur = None;
        let stuck = loop {
            match rx.recv_timeout(per) {
                Ok((i, None)) => cur = Some(i),
                Ok((i, Some(v))) => {
                    let ((s, at), _) = &keys[i];
                    if let Some(x) = wb.sheet_mut(*s).and_then(|sh| sh.cells.get_mut(*at)) { x.value = v }
                    cur = None;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => if let Some(i) = cur { break Some(i) },
                Err(mpsc::RecvTimeoutError::Disconnected) => break None,
            }
        };
        let Some(i) = stuck else { break };
        let ((s, at), e) = keys[i].clone();
        shapes.insert(shape_of(&e, at));
        slow.push((s, at));
        let rest = keys.split_off(i + 1);
        keys = rest.into_iter().filter(|(k, e)| !shapes.contains(&shape_of(e, k.1)) || { slow.push(*k); false }).collect();
    }
    for &(s, at) in &slow {
        if let Some(x) = wb.sheet_mut(s).and_then(|sh| sh.cells.get_mut(at)) { x.value = Value::Error(gridcraft_core::CellError::Calc) }
    }
    (slow, wb)
}

impl Live {
    /// Whether cell `a1` of tab `s` holds a formula that was stopped.
    fn is_stopped(&self, s: &SheetData, a1: &str) -> bool {
        self.stopped.get(&(s.name.to_lowercase(), a1.to_string())).is_some_and(|x| s.cells.get(a1) == Some(x))
    }

    /// Brings the workbook up to date with the plan and works out what changed.
    fn sync(&mut self, c: &Calc) {
        let p = c.p;
        let cols = sheet::task_columns(c);
        let regs = sheet::reg_sheets(c);
        let shape: Vec<String> = [c.fmt.clone(), p.currency.symbol.clone()].into_iter().chain(p.sheets.iter().map(|s| s.name.clone())).chain(regs.iter().map(|s| s.name.clone())).collect();
        let tables = format!("{cols:?}/{}/{}", p.tasks.len().max(1), p.resources.len().max(1));
        let mut st = match self.st.take() {
            Some(st) if st.shape == shape => st,
            _ => return self.full(c, regs, shape, tables),
        };
        let mut changed: Vec<Key> = vec![];
        // The plan's sheets and the registers' hold values only: compared cell by cell.
        let fixed = [(0, Arc::new(sheet::plan_sheet(c, &cols))), (1, Arc::new(sheet::res_sheet(c)))].into_iter()
            .chain(regs.into_iter().enumerate().map(|(j, s)| (BUILT_IN + p.sheets.len() + j, s)));
        for (i, new) in fixed {
            let old = &st.wb.sheets[i];
            if **old == *new { continue }
            changed.extend(new.cells.iter().filter(|(at, x)| old.cell(*at).map(|o| &o.value) != Some(&x.value)).map(|(at, _)| (i, at)));
            changed.extend(old.cells.iter().filter(|(at, _)| new.cell(*at).is_none()).map(|(at, _)| (i, at)));
            st.wb.sheets[i] = new;
        }
        // Names that read the plan are worked out at every recalculation; a new value only needs one.
        let names = sheet::book_names(c, &cols);
        let renamed = st.wb.names != names;
        if renamed { st.wb.names = names }
        // The tabs: the cells typed or formatted since, and every formula with a table reference
        // when the tables changed size or columns.
        let retable = st.tables != tables;
        for (k, s) in p.sheets.iter().enumerate() {
            let (was, fmts) = &st.inputs[k];
            if !retable && *was == s.cells && *fmts == s.fmt { continue }
            let keys: BTreeSet<&String> = s.cells.keys().chain(was.keys()).chain(s.fmt.keys()).chain(fmts.keys())
                .filter(|a| s.cells.get(*a) != was.get(*a) || s.fmt.get(*a) != fmts.get(*a) || retable && s.cells.get(*a).is_some_and(|x| x.contains('['))).collect();
            let Some(sh) = st.wb.sheet_mut(k + BUILT_IN) else { continue };
            for a1 in keys {
                let Some(at) = CellRef::parse(a1) else { continue };
                match s.cells.get(a1) {
                    Some(_) if self.is_stopped(s, a1) => sh.set_cell(at, gridcraft_model::Cell::value(Value::Error(gridcraft_core::CellError::Calc))),
                    Some(input) => sh.set_cell(at, sheet::user_cell(c, &cols, s, a1, input)),
                    None => { sh.remove_cell(at); }
                }
                changed.push((k + BUILT_IN, at));
            }
            st.inputs[k] = (s.cells.clone(), s.fmt.clone());
        }
        st.tables = tables;
        if changed.is_empty() && !renamed { self.last_cells = 0; self.st = Some(st); return }
        let budget = self.budget;
        match timed(budget, move || { st.calc.cells_changed(&mut st.wb, &changed); st }) {
            Some(st) => self.keep(st),
            None => self.rescue(c),
        }
    }

    fn keep(&mut self, st: State) {
        self.last_cells = st.calc.last_recalc_cells;
        self.st = Some(st);
    }

    /// The workbook built from scratch, not yet worked out.
    fn build(&self, c: &Calc, regs: Vec<Arc<gridcraft_model::Sheet>>, shape: Vec<String>, tables: String) -> State {
        let cols = sheet::task_columns(c);
        let mut wb = Workbook::new();
        wb.sheets = vec![Arc::new(sheet::plan_sheet(c, &cols)), Arc::new(sheet::res_sheet(c))];
        wb.names = sheet::book_names(c, &cols);
        for s in &c.p.sheets { wb.sheets.push(Arc::new(sheet::user_sheet(c, &cols, s, &|a1| self.is_stopped(s, a1)))) }
        wb.sheets.extend(regs);
        let inputs = c.p.sheets.iter().map(|s| (s.cells.clone(), s.fmt.clone())).collect();
        State { wb, calc: gridcraft_calc::Calc::new(), shape, tables, inputs }
    }

    fn full(&mut self, c: &Calc, regs: Vec<Arc<gridcraft_model::Sheet>>, shape: Vec<String>, tables: String) {
        let st = self.build(c, regs, shape, tables);
        match timed(self.budget, move || { let mut st = st; st.calc.recalc_all(&mut st.wb); st }) {
            Some(st) => self.keep(st),
            None => self.rescue(c),
        }
    }

    /// After a recalculation that ran past the budget: finds the formulas that take too long, stops
    /// them and works the workbook out again. Should that still run past it (a formula that is slow
    /// only with the values of others), the values found one by one stay, without spilled results.
    fn rescue(&mut self, c: &Calc) {
        let regs = sheet::reg_sheets(c);
        let shape: Vec<String> = [c.fmt.clone(), c.p.currency.symbol.clone()].into_iter().chain(c.p.sheets.iter().map(|s| s.name.clone())).chain(regs.iter().map(|s| s.name.clone())).collect();
        let tables = format!("{:?}/{}/{}", sheet::task_columns(c), c.p.tasks.len().max(1), c.p.resources.len().max(1));
        let mut st = self.build(c, regs.clone(), shape.clone(), tables.clone());
        let (slow, wb) = triage(st.wb, BUILT_IN..BUILT_IN + c.p.sheets.len(), (self.budget / 2).max(Duration::from_millis(20)));
        for (s, at) in &slow {
            let sd = &c.p.sheets[s - BUILT_IN];
            let a1 = format!("{}{}", sheet::col_name(at.col), at.row + 1);
            if let Some(x) = sd.cells.get(&a1) { self.stopped.insert((sd.name.to_lowercase(), a1), x.clone()); }
        }
        if !slow.is_empty() {
            let st = self.build(c, regs, shape, tables);
            if let Some(st) = timed(self.budget, move || { let mut st = st; st.calc.recalc_all(&mut st.wb); st }) { return self.keep(st) }
        }
        st.wb = wb;
        st.calc.rebuild(&st.wb);
        self.last_cells = 0;
        self.st = Some(st);
    }

    /// The workbook as worked out now (built on first use).
    pub fn book(&mut self, c: &Calc) -> Option<&Workbook> {
        self.sync(c);
        self.st.as_ref().map(|s| &s.wb)
    }

    /// One tab as shown (see [`sheet::sheet_view`]).
    pub fn view(&mut self, c: &Calc, k: usize) -> Option<SheetOut> {
        self.sync(c);
        let s = c.p.sheets.get(k)?;
        let stopped = s.cells.keys().filter(|a1| self.is_stopped(s, a1)).cloned().collect();
        match &self.st { Some(st) => sheet::view_in(c, &st.wb, k, stopped), None => sheet::sheet_view(c, k) }
    }

    /// Dashboard formulas (see [`sheet::eval`]), worked out against the workbook as it is; one that
    /// takes too long shows #CALC!.
    pub fn eval(&mut self, c: &Calc, items: &[(String, String)]) -> Vec<Vec<Vec<Shown>>> {
        self.sync(c);
        let Some(st) = &self.st else { return sheet::eval(c, items) };
        let cols = sheet::task_columns(c);
        let (base, budget) = (st.wb.sheets.len(), self.budget);
        let run = |live: &Live, items: &[(String, String)], budget: Duration| {
            let mut wb = st.wb.clone();
            let forms: Vec<String> = items.iter().map(|x| x.0.clone()).collect();
            wb.sheets.extend(sheet::eval_sheets(c, &cols, &forms, 0, &|f| live.stopped_eval.contains(f)));
            let keys: Vec<Key> = (base..wb.sheets.len()).map(|i| (i, CellRef::new(0, 0))).collect();
            timed(budget, move || { gridcraft_calc::Calc::new().cells_changed(&mut wb, &keys); wb })
        };
        if let Some(wb) = run(self, items, budget) { return sheet::eval_in(c, &wb, base, items) }
        // Too long: each formula on its own; the slow ones are stopped.
        let mut out = vec![];
        for it in items {
            let one = std::slice::from_ref(it);
            let wb = match run(self, one, budget / 2) {
                Some(wb) => wb,
                None => {
                    self.stopped_eval.insert(sheet::engine_formula(c, &cols, &if it.0.starts_with('=') { it.0.clone() } else { format!("={}", it.0) }));
                    match run(self, one, budget) { Some(wb) => wb, None => { out.push(vec![vec![("#CALC!".into(), None, it.1.clone())]]); continue } }
                }
            };
            out.extend(sheet::eval_in(c, &wb, base, one));
        }
        out
    }

    /// The data of every chart on tab `k` (see [`sheet::chart_data`]).
    pub fn charts(&mut self, c: &Calc, k: usize) -> Vec<ChartData> {
        sheet::charts_with(c, k, &mut |items| self.eval(c, items))
    }

    /// A value typed into a cell against its data validation (see [`sheet::check_input`]).
    pub fn check(&mut self, c: &Calc, k: usize, a1: &str, input: &str) -> Option<(String, bool)> {
        sheet::check_in(c, k, a1, input, &mut || {
            self.sync(c);
            match &self.st { Some(st) => (st.wb.clone(), Some(st.calc.clone())), None => (sheet::book(c), None) }
        })
    }
}
