//! The window alone, over a folder of notes: `window FOLDER`. A line on stdin is an order:
//! show, hide, toggle, new, changed, quit.
use std::{io::BufRead, path::Path, sync::mpsc::channel};
use utakata_face::{Order, Taste, run_with};
use utakata_keep::Keep;

fn main() -> std::io::Result<()> {
    let folder = std::env::args().nth(1).ok_or_else(|| std::io::Error::other("window FOLDER"))?;
    let mut keep = Keep::open(Path::new(&folder))?;
    if let Some(n) = std::env::var("UTAKATA_LINES").ok().and_then(|n| n.parse::<usize>().ok()) {
        let text: String = (0..n)
            .map(|i| format!("line {i} of a long note, with words enough to be a line and {} more\n", i % 97))
            .collect();
        keep.make(&text, 1)?;
    }
    let (to, orders) = channel();
    let (wishes, said) = channel();
    to.send(Order::Show).map_err(std::io::Error::other)?;
    std::thread::spawn(move || {
        for w in said {
            eprintln!("wish {w:?}");
        }
    });
    run_with(
        keep,
        orders,
        wishes,
        move |wake| {
            std::thread::spawn(move || {
                for l in std::io::stdin().lock().lines().map_while(Result::ok) {
                    let o = match l.trim() {
                        "show" => Order::Show,
                        "hide" => Order::Hide,
                        "toggle" => Order::Toggle,
                        "new" => Order::New(String::new()),
                        "changed" => Order::Changed,
                        "quit" => Order::Quit,
                        _ => continue,
                    };
                    if to.send(o).is_err() {
                        break;
                    }
                    wake.wake();
                }
            });
        },
        Box::new(Taste::default),
    )
}
