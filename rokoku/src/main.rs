use rokoku::{
    NAME, TITLE,
    run::{Now, Run, written},
    stay,
};
use std::{env, process::ExitCode};

const HELP: &str = "how long something has been running

rokoku            opens the clock, and starts it if it has never run
rokoku show       only opens it
rokoku start      starts it, or goes on after a stop
rokoku stop
rokoku toggle
rokoku restart    from 00:00:00
rokoku time       prints the time
rokoku quit       ends it; the time is kept, and goes on if it was running
rokoku version    prints the version

In the window: Space or a click stops it and goes on, R starts anew.";

fn main() -> ExitCode {
    let words: Vec<String> = env::args().skip(1).collect();
    let done = match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => stay::ask("open"),
        ["stay"] => stay::stay(),
        ["time"] => {
            let now = Now::read();
            println!("{}", written(Run::read(&now).time(&now)));
            Ok(())
        }
        ["version" | "--version"] => {
            println!("{NAME} {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["help" | "--help" | "-h"] => {
            println!("{TITLE}: {HELP}");
            Ok(())
        }
        [word] if stay::is_word(word) => stay::ask(word),
        _ => Err(format!("Rokoku does not know \"{}\". \"rokoku help\" lists what it does", words.join(" "))),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
