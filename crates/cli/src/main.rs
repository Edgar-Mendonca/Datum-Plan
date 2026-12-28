//! datum-cli: Datum Plan without the window. The commands live in the engine (`datum_core::cli`), so
//! `Datum Plan.exe --cli …` runs the same ones; `datum-cli --help` lists them and their exit codes.
fn main() { std::process::exit(datum_core::cli::main(std::env::args().skip(1).collect())) }
