//! Suikin by itself, to try a sound or to write some into a file. The desktop starts it as `watari sounds`.
//!
//!     suikin                           plays each line it reads: SET/KIND VOLUME [SIDE]
//!     suikin SET/KIND VOLUME [SIDE]    plays one
//!     suikin write FILE [RATE]         writes what the lines ask for into a WAV file: SECONDS SET/KIND VOLUME [SIDE]

use std::{env, io, process};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let done = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => {
            suikin::serve();
            Ok(())
        }
        ["write", file] => suikin::write(io::stdin().lock(), file, 48_000),
        ["write", file, rate] => {
            rate.parse().map_err(io::Error::other).and_then(|r| suikin::write(io::stdin().lock(), file, r))
        }
        _ => suikin::once(&args.join(" ")),
    };
    if let Err(e) = done {
        eprintln!("suikin: {e}");
        process::exit(1);
    }
}
