//! Datum Plan core: everything except the window. No UI or OS code lives here.
pub mod assist;
pub mod board;
pub mod budget;
pub mod cal;
pub mod carry;
pub mod chartx;
pub mod ccpm;
pub mod check;
pub mod cli;
pub mod delay;
pub mod doc;
pub mod fields;
pub mod figures;
pub mod formula;
pub mod io;
pub mod layouts;
pub mod ledger;
pub mod level;
pub mod linear;
pub mod link4d;
pub mod lob;
pub mod links;
pub mod load;
pub mod milestones;
pub mod mcpfile;
pub mod merge;
pub mod model;
pub mod network;
pub mod pack;
pub mod packsvg;
pub mod ops;
pub mod optimise;
pub mod parse;
pub mod period;
pub mod progin;
pub mod progress;
pub mod protect;
pub mod quality;
pub mod query;
pub mod record;
pub mod report;
pub mod risk;
pub mod roles;
pub mod scenario;
pub mod sched;
pub mod sheet;
pub mod shared;
pub mod contract;
pub mod controls;
pub mod docreg;
pub mod regtable;
pub mod portfolio;
pub mod procure;
pub mod hse;
pub mod impact;
pub mod issues;
pub mod verify;
pub mod viewlib;
pub mod setupshare;
pub mod sheetedit;
pub mod sheetlive;
pub mod sheetmove;
pub mod sheetstart;
pub mod sheetvis;
pub mod samples;
pub mod sheetx;
pub mod spell;
pub mod takt;
pub mod templates;
pub mod tsld;
pub mod wbsmap;
pub mod tutorial;
pub mod timesheet;
pub mod workload;

pub use model::*;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod hardening;
#[cfg(test)]
mod sheet_cases;
#[cfg(test)]
mod sheet_calc_cases;
#[cfg(test)]
mod sheet_live_cases;
#[cfg(test)]
mod cases;
#[cfg(test)]
mod exchange_cases;
#[cfg(test)]
mod carry_cases;
#[cfg(test)]
mod wbsmap_cases;
#[cfg(test)]
mod quality_cases;
#[cfg(test)]
mod delay_cases;
#[cfg(test)]
mod scenario_cases;
#[cfg(test)]
mod sched_cases;
#[cfg(test)]
mod formula_cases;
#[cfg(test)]
mod parity;
#[cfg(test)]
mod report_cases;
#[cfg(test)]
mod plan_cases;
#[cfg(test)]
mod controls_cases;
#[cfg(test)]
mod optimise_cases;
#[cfg(test)]
mod lob_cases;
#[cfg(test)]
mod takt_cases;
#[cfg(test)]
mod link4d_cases;
