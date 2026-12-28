//! The sounds of the desktop. The engine is Suikin, in a folder of its own beside this one; this is its command.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static ENOUGH: AtomicBool = AtomicBool::new(false);
extern "C" fn enough(_: libc::c_int) {
    ENOUGH.store(true, Relaxed);
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        [] => {
            suikin::serve();
            Ok(())
        }
        ["ring"] => {
            // The island ends it like any program, and the bell then fades. If the island itself is gone, nobody could end it.
            unsafe {
                libc::signal(libc::SIGTERM, enough as extern "C" fn(libc::c_int) as libc::sighandler_t);
                libc::signal(libc::SIGINT, enough as extern "C" fn(libc::c_int) as libc::sighandler_t);
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            }
            suikin::ring(|| ENOUGH.load(Relaxed)).map_err(|e| e.to_string())
        }
        [_, _] | [_, _, _] => suikin::once(&args.join(" ")).map_err(|e| e.to_string()),
        _ => Err(crate::commands::misused()),
    }
}
