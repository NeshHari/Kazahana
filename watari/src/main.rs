//! Watari: move from one Wayland desktop to another without logging out, and what
//! goes with it. This is the table of its commands; commands.rs says how to add one.

mod commands;

// What the commands are made of.
mod accent;
mod act;
mod back;
mod choice;
mod compiled;
mod first;
mod hold;
mod leftovers;
mod live;
mod parts;
mod places;
mod put;
mod qt;
mod repaint;
mod resume;
mod session;
mod still;
mod util;
mod wire;
mod wm;

use std::{env, process};
use util::words;

commands::commands! {
    "Desktops" {
        "run", "[DESKTOP]", "start the session, on this desktop or the one used last
xmonad runs on Minato. If the desktop is not installed, Watari says so and starts no other." => session::start_here;
        "to", "DESKTOP [now]", "move the whole session there, windows included
Every program is asked to close first, and opens again on the other desktop. If one
objects, you stay, and what did close opens again. \"now\" goes without asking: what is
not saved may be lost." => session::go;
        "show", "DESKTOP|back", "run it live over this one, or put it away again
From inside a live desktop, \"back\" returns to the one around it." => live::command;
        "list", "", "the desktops, and which one is running" => session::list;
        mod without: "without", "[NAME...]", "leave out what you do not want: a desktop, a widget or a program
Without a name it lists every part, and which are left out. What is left out is gone from the
island and takes no memory; it stays on the disk until \"./setup.sh without NAME\". The names are
kept in ~/.config/watari/without, which no update changes." => without::without;
        "with", "NAME...", "bring back what was left out" => without::with;
        "quit", "", "log out" => session::quit;
        "status", "", "what the session is doing, as JSON" => session::status;
        mod keyboard: "keyboard", "[run PROGRAM...]", "the keyboard layout, and which file it comes from
It is the one localectl shows, at the login and on every desktop. \"run\" starts a program
with that layout; the login screen is started this way." => keyboard::run;
        mod hyper: "hyper", "[now]", "Caps Lock as Hyper: held it is Ctrl, Super, Alt and Shift together
It says whether that is on, and if not, why. The settings are in
~/.config/keys/hyper, which the island writes; \"now\" puts them to use at once. Its letters are keys
like all others, in keys/keys.toml." => hyper::run;
        mod keep: "keep", "[PROGRAM...]", "a shell or program that keeps running when you change desktops
Ghostty's config and scripts/terminal.sh start every terminal this way. If you close the
window yourself, what runs in it ends as usual. \"--list\" shows all that are kept, as JSON." => keep::run;
        mod timeline: "timeline", "", "where the time went when you last changed desktop or theme" => timeline::show;
        mod yutori: "yutori", "", "how much memory and processor time is free, and what is kept ready because of it" => yutori::run;
        mod doctor: "doctor", "", "what is missing or wrong on this machine, and how to put it right" => doctor::run;
        mod update: "update", "[look|back|steady|newest|daily on|daily off]", "bring the desktop to the next version, or back to the one before
It is built beside the one you have, and is on when you log out and in again. \"look\" only says
what is new. \"steady\" goes from one version to the next, \"newest\" follows every change.
\"daily on\" asks once a day by itself and tells you; nothing is installed without you." => update::run;
        "version", "", "the version of the desktop" => |_| { println!("watari {}", update::NUMBER); Ok(()) };
    }
    "Looks" {
        mod theme: "theme", "[NAME|toggle|next|list]", "the colours of every program at once: Catppuccin, Ukiyo, Rosé Pine or Gruvbox, dark or light
Without a name it says which one is on. \"watari theme follow on\" changes it with the
time of day, \"follow off\" stops that. \"watari theme accent NAME\" sets the main colour." => theme::run;
        mod fonts: "fonts", "[NAME|next|code NAME|list|json]", "the fonts of the theme and of the terminal
Without a name it lists them. Each theme and its light or dark pair has its own set; the
font for code is the same in all. Running programs change at once." => fonts::run;
        mod pointer: "pointer", "[arrow|drop|feather|glass|yours|next|previous|list]", "the mouse pointer, everywhere at once
Without a word it says which one is on. It has the theme's colours and the accent. \"yours\"
is the one you had before. Super+Ctrl+Shift+P does the same as \"next\"." => pointer::run;
        mod wallpaper: "wallpaper", "[next|previous|random|FILE]", "change the wallpaper; without a word, say which one it is" => wallpaper::run;
        mod screens: "screens", "[NAME SCALE|NAME auto|try NAME SCALE|fit|changed|json]", "how large everything is on each screen
Watari picks a scale from the screen's size and resolution. \"watari screens DP-1 1.25\"
sets your own, kept in ~/.config/watari/screens; \"auto\" goes back to Watari's.
\"try\" goes back by itself after 12 seconds, unless it reads \"keep\" before. \"fit\" sets every
screen, \"changed\" only those that are new or changed their resolution." => screens::run;
        "shell", "[fish|nu|zsh|bash]", "the shell for new terminals" => wallpaper::shell;
        mod typing: "typing", "[on|off|strength WORD]", "the fluid the cursor leaves behind while you type, in every terminal
Without a word it says whether it is on. The island remembers it, and pauses it on battery
and with less motion. Super+Ctrl+Shift+T turns it on and off too.
The strength is quiet, clear or strong." => typing::run;
        "water", "[on|off]", "the old name of \"watari typing\"" => typing::water;
        mod calm: "calm", "[on|off]", "less motion: windows go to their places without animation
Without a word it says whether it is on. The setting is the island's, so change it there." => calm::run;
        mod focus: "focus", "[toggle|in|out|reset]", "deep focus: one window, nothing else
\"watari focus size N\", \"blur N\" and \"grain N\" set how it looks.
The size is 40 to 100, blur and grain 0 to 100; +N and -N change it by that much." => focus::run;
    }
    "For keys: what niri or Hyprland cannot do in one step" {
        "close", "workspace", "close every window on this workspace" => act::close;
        "free", "[take]", "go to the next empty workspace; \"take\" brings the window along" => act::free;
        "urgent", "", "go to the window that asks for attention" => |_| words(act::urgent());
        "untab", "", "niri: take the window out of its column, whichever in it that is" => |_| words(act::untab());
        "scratch", "NAME", "show or hide a scratchpad; the only one is quick.commands" => act::scratch;
        mod browser: "browser", "[ADDRESS|name]", "open your default browser; \"name\" says which one it is" => browser::run;
        "go", "browser|editor|terminal|files", "go to that program's window, or start it; again for its next one, or back" => act::go;
        "reload", "", "reload the desktop's settings" => |_| words(act::reload());
    }
    "What the island asks for" {
        mod weather: "weather", "LAT LON", "the weather at a place, from Open-Meteo
\"watari weather find CITY\" lists the places with that name." => weather::run;
        mod agenda: "agenda", "FROM TO", "the events in this machine's calendars, as JSON
\"add\", \"change\" and \"remove\" write to them, \"watch\" says when they change,
\"cities\" and \"zones\" are for the clocks." => agenda::run;
        mod rates: "rates", "", "exchange rates, from the European Central Bank" => rates::run;
        mod cover: "cover", "ADDRESS FILE", "fetch a song's cover from the internet, never from your own network" => cover::run;
        mod record: "record", "screen NAME|part \"X,Y WxH\" none|computer|microphone, or mend", "record the screen until told to stop
\"mend\" repairs recordings that were cut short." => record::run;
        mod sounds: "sounds", "[SET/KIND VOLUME [SIDE]|bell VOLUME|ring]", "the sounds of the desktop, computed by Suikin
Without a word it plays one for each line it reads. \"watari sounds cream/press 0.6\" plays
one. \"ring\" rings for an alarm, louder each time, until it is ended." => sounds::run;
        mod fade: "fade", "[mend]", "let a music player go quiet for a moment while it stops, starts or jumps
It reads \"down MS BUS NAME ENTRY\", with a tab between those three, and \"up MS\",
and never changes a volume. \"mend\" brings back a player that was left quiet because this was killed." => fade::run;
        mod shelf: "shelf", "list|watch|bin FILE|back FILE|copy [--file] FILE|sheet FILE WxH OUT", "the newest screenshots, recordings and downloads" => shelf::run;
        mod picture: "picture", "see FILE SCALE [HIDDEN]|words FILE X,Y,W,H", "where text and edges are in a screenshot, or the words in a part
Tesseract reads the words on this machine, and they are copied." => picture::run;
        mod smaller: "smaller", "[--as KIND] [--fit PIXELS] FILE", "a smaller image or video beside the original
KIND is webp, avif, jpeg or png. \"watari smaller --batch FILES\" does up to 32 in order." => smaller::run;
        mod monitor: "monitor", "", "readings of this machine, one sample for each line read" => |_| words(monitor::run());
        mod hear: "hear", "[share]", "the spectrum of what is playing, sixty lines a second
\"share\" gives it to all who connect to hear.sock, and ends with the last of them." => hear::run;
        mod search: "search", "", "search files and windows; questions and answers are lines of JSON" => |_| words(search::run());
        "preview", "FILE", "the first lines of a file" => |a| match a { [path] => words(search::preview(path)), _ => Err(commands::misused()) };
        mod clipboard: "clipboard", "[never APP|keep APP|forget ID...|forget from APP|forget everything]", "the programs whose copies are never kept, and what is kept
\"never\" leaves a program out from now on, \"keep\" takes it back in. APP is the name of its
.desktop file or of its window. \"forget\" deletes copies for good: by number, all from one
program, or everything. \"list N\" shows the numbers, and where each copy came from." => clipboard::run;
        "compact-copy", "ID", "a smaller copy of a picture in the clipboard's history" => |a| match a { [id] => smaller::clipboard(id), _ => Err(commands::misused()) };
        "thumbnail", "WIDTHxHEIGHT", "make a picture from standard input smaller" => |a| match a { [size] => smaller::thumbnail(size), _ => Err(commands::misused()) };
        "smaller-image", "KIND PIXELS", "one step of \"watari smaller\", in its own process" => |a| match a { [kind, fit] => smaller::image(kind, fit), _ => Err(commands::misused()) };
        mod shot: "shot", "lines FILE|make FILE WIDTH HEIGHT OUT", "the straight edges in a screenshot, or its PNG" => shot::run;
        "trim", "FILE WIDTH HEIGHT", "cut a screenshot to its size" => |a| match a { [file, w, h] => smaller::trim(file, w, h), _ => Err(commands::misused()) };
    }
    "Called by the desktops themselves" {
        "parts", "", "keep the island, the clipboard and the other parts running" => |_| words(parts::run());
        "live", "DESKTOP", "run that desktop in a window of this one" => live::become_it;
        "ui", "WORDS", "pass on to the island what a key asks for" => bridge::ui_command;
        mod bridge: "bridge", "", "tell the island what niri or Hyprland is doing" => |_| words(bridge::run());
        mod seat: "seat", "", "hold the graphics card and the keyboards for each desktop in turn" => seat::run;
        "remember", "", "keep what was just copied, unless it is a secret" => |_| clipboard::remember();
    }
}

/// `watari doctor | head -3` closes stdout early. That is no error, so end quietly instead of
/// panicking. Any other panic is shown as usual.
fn enough() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |why| {
        let said = why.payload().downcast_ref::<String>().map_or("", String::as_str);
        if said.starts_with("failed printing to stdout") && said.contains("Broken pipe") {
            process::exit(0);
        }
        usual(why);
    }));
}

/// After a key press there is no terminal to show an error, so it goes into a notice. This is its title.
fn title(command: &str) -> &'static str {
    match command {
        "to" | "show" | "live" => "Stayed here",
        "browser" => "No browser",
        "focus" => "Deep focus",
        "theme" => "Theme",
        "wallpaper" => "Wallpaper",
        "typing" => "Fluid while typing",
        "scratch" => "Terminal",
        _ => "",
    }
}

fn main() {
    enough();
    // A file name need not be UTF-8, but everything here takes text.
    let args: Result<Vec<String>, _> = env::args_os().skip(1).map(|a| a.into_string()).collect();
    let mut args = args.unwrap_or_else(|odd| {
        eprintln!("watari: {}: this file name has characters that are not text. Rename it first.", odd.display());
        process::exit(1)
    });
    keep::in_order(&mut args);
    let mut asked: Vec<&str> = args.iter().map(String::as_str).collect();
    if asked == ["--version"] {
        asked = vec!["version"];
    }
    update::first(&asked);
    if let Err(e) = commands::run(COMMANDS, &asked) {
        eprintln!("{}", util::lay(&format!("watari: {e}"), util::wide(2), 0));
        let said = title(asked.first().unwrap_or(&""));
        if !said.is_empty() && unsafe { libc::isatty(2) } == 0 {
            // Not waited for: while the desktop hangs nobody takes it, and it is shown once that is over.
            let _ =
                util::let_go(util::mute(process::Command::new("notify-send").args(["-a", "Watari", "--", said, &e])));
        }
        process::exit(1);
    }
}
