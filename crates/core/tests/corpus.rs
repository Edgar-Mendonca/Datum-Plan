//! The reference corpus (tests/corpus, see docs/quality/README.md): every case must pass, CI gates
//! on it. Also: a case without its reference is "not run", never "pass"; and the same figure reads
//! the same in every output (the window, the summary, Sheets, the workbook, the pack, the CLI).
use chrono::NaiveDate;
use datum_core::verify;
use std::path::Path;

fn corpus() -> std::path::PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus") }

#[test]
fn every_corpus_case_passes() {
    let r = verify::run(&corpus(), None).unwrap();
    assert!(r.cases.len() >= 30, "{} cases", r.cases.len());
    let bad: Vec<String> = r.cases.iter().filter(|c| c.state != "pass").map(|c| format!("{} {}: {} {}", c.id, c.state, c.error, c.values.iter().filter(|v| v.pass != Some(true)).map(|v| format!("[{}: expected {}, got {}]", v.what, v.expect, v.got)).collect::<String>())).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    for s in verify::SUITES { assert!(r.cases.iter().any(|c| c.suite == s), "no case in suite {s}") }
    // every value says how it was worked out
    assert!(r.cases.iter().flat_map(|c| &c.values).all(|v| !v.why.trim().is_empty()));
    assert_eq!(r.code(), 0);
}

#[test]
fn a_case_without_its_reference_is_not_run_and_a_changed_input_fails() {
    let dir = std::env::temp_dir().join(format!("datum-corpus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let src = corpus().join("cpm/cpm-01-fs-chain");
    for (name, keep) in [("no-reference", false), ("changed", true)] {
        let d = dir.join(name);
        std::fs::create_dir_all(&d).unwrap();
        for f in ["plan.dplan", "case.json", "expected.json"] { if f != "expected.json" || keep { std::fs::copy(src.join(f), d.join(f)).unwrap(); } }
        if keep { let t = std::fs::read_to_string(d.join("plan.dplan")).unwrap().replace("\"A\"", "\"A2\""); std::fs::write(d.join("plan.dplan"), t).unwrap(); }
    }
    // an independent case whose expected values were not supplied yet
    let d = dir.join("independent");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::copy(src.join("plan.dplan"), d.join("plan.dplan")).unwrap();
    let case = std::fs::read_to_string(src.join("case.json")).unwrap().replace("self-authored", "independent").replace("cpm-01-fs-chain", "ind-01");
    std::fs::write(d.join("case.json"), case).unwrap();
    std::fs::write(d.join("expected.json"), r#"{"values": [{"what": "A finish", "probe": {"task": "A", "f": "ef"}, "why": "To be supplied by the reviewer."}]}"#).unwrap();
    let r = verify::run(&dir, None).unwrap();
    let st = |id: &str, src: &str| r.cases.iter().find(|c| c.dir.ends_with(id) && c.source == src).map(|c| c.state.clone()).unwrap();
    assert_eq!((st("no-reference", "self-authored"), st("changed", "self-authored"), st("independent", "independent")), ("not run".to_string(), "fail".to_string(), "not run".to_string()));
    assert!(r.cases.iter().any(|c| c.error.contains("checksum")));
    // self-authored and independent are counted apart, never together
    assert_eq!(r.totals.iter().map(|t| (t.source.as_str(), t.cases)).collect::<Vec<_>>(), [("self-authored", 2), ("independent", 1)]);
    assert_eq!(r.code(), 1);
    let md = verify::markdown(&r, NaiveDate::from_ymd_opt(2026, 12, 28).unwrap(), "test", "datum-cli verify");
    assert!(md.contains("## Independent cases") && md.contains("not run"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each figure equal in the window's figures, the per-edit summary, a Figures[…] sheet formula, the
/// exported workbook read back, the pack (key figures, placeholders, the presentation's text) and the
/// CLI's --json; for a plan with costs, the master's packages, and the edge cases.
#[test]
fn every_output_shows_the_same_figures() {
    let today = NaiveDate::from_ymd_opt(2026, 11, 6).unwrap();
    let mut plans: Vec<(String, datum_core::Project)> = vec![];
    for case in ["reporting/rep-01-every-output-agrees", "reporting/rep-02-empty-plan", "reporting/rep-03-milestones-only", "reporting/rep-04-everything-inactive", "evm/evm-04-no-baseline", "evm/evm-03-no-costs", "resources/res-02-two-people", "multiplan/mp-01-master-and-four-packages"] {
        let d = corpus().join(case);
        for f in std::fs::read_dir(&d).unwrap().flatten().map(|e| e.path()).filter(|f| f.extension().is_some_and(|e| e == "dplan")) {
            plans.push((f.display().to_string(), datum_core::doc::Doc::open(&f).unwrap().p));
        }
    }
    let mut bad = vec![];
    for (name, p) in &plans {
        let o = verify::outputs(p, Path::new(name), today).unwrap();
        for (k, row) in &o {
            let shown: Vec<&(String, String)> = row.iter().filter(|x| !x.1.is_empty()).collect();
            if shown.iter().any(|x| x.1 != shown[0].1) { bad.push(format!("{name} {k}: {shown:?}")) }
            // the figures the pack shows are in it
            if ["finish", "variance", "spi", "cpi", "float"].contains(&k.as_str()) && !row.iter().any(|x| x.0 == "deck") { bad.push(format!("{name} {k}: not in the pack")) }
        }
        for k in ["finish", "pct", "spi", "cpi", "eac", "float"] { for out in ["window", "summary", "sheets", "xlsx", "cli"] { if !o[k].iter().any(|x| x.0 == out) { bad.push(format!("{name} {k}: not in {out}")) } } }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_windows_checkout_with_crlf_lines_is_the_same_input() {
    assert_eq!(verify::checksum(b"{\r\n \"a\": 1\r\n}\r\n"), verify::checksum(b"{\n \"a\": 1\n}\n"));
    assert_ne!(verify::checksum(b"a\rb"), verify::checksum(b"ab"), "a lone CR is still a byte");
}
