//! `utakata`: the command line, and the resident process that holds the window.
//!
//! Commands read and write the notes' folder themselves, so they work over ssh
//! and without a window; an open window notices the change. Only commands about
//! the window go to the resident process.

mod bell;
mod clocks;
mod commands;
mod finish;
mod ghostty;
mod give;
mod line;
mod notes;
mod picture;
mod region;
mod settings;
mod stay;
mod toml;
mod util;
mod words;

fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if let Err(e) = words::run(args) {
        eprintln!("utakata: {e}");
        std::process::exit(1);
    }
}
