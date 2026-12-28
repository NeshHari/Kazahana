//! The whole window, driven by keys: what is shown is what is saved, and painting only what
//! changed gives the same frame as painting all of it.
//!
//! This file holds the window to try things with. What is tried is in `tests/`.
use crate::{
    Choice, Order, Setting, Taste, Wish,
    app::{App, FOOT, HEAD, Hot},
    keys::{Do, Key},
    look::Look,
    paint::{Pixels, Rect, Scene, add},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc::{Receiver, channel},
    },
};
use utakata_keep::Keep;

mod commands;
mod edge;
mod hand;
mod live;
mod notes;
#[path = "../tests/page/mod.rs"]
mod page;
mod painted;
mod search;
mod settings;
mod write;

const NOW: u64 = 1_798_000_000_000;

struct Try {
    app: App,
    wishes: Receiver<Wish>,
    folder: PathBuf,
    t: f64,
}
impl Drop for Try {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn try_with(notes: &[&str], taste: Taste) -> Try {
    static N: AtomicU32 = AtomicU32::new(0);
    let folder =
        std::env::temp_dir().join(format!("utakata-face-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    fs::create_dir_all(&folder).unwrap();
    let mut keep = Keep::open(&folder).unwrap();
    for (i, n) in notes.iter().enumerate().rev() {
        keep.make(n, NOW - 1000 * (i as u64 + 1)).unwrap();
    }
    let look = Look::of(include_str!("../tests/themes/dark.json"), None).unwrap();
    let (to, wishes) = channel();
    let mut app = App::new(keep, taste, look, to, NOW).unwrap();
    app.resize(640.0, 480.0, 1.0);
    app.time(1.0, NOW);
    app.shown();
    Try { app, wishes, folder, t: 1.0 }
}
fn tried(notes: &[&str]) -> Try {
    try_with(notes, Taste::default())
}

impl Try {
    fn press(&mut self, sym: Keysym, mods: &str) -> &mut Try {
        self.app.key(&Key {
            text: None,
            sym,
            code: 0,
            ctrl: mods.contains('c'),
            alt: mods.contains('a'),
            shift: mods.contains('s'),
            logo: false,
        });
        self
    }
    fn write(&mut self, text: &str) -> &mut Try {
        for c in text.chars() {
            if c == '\n' {
                self.press(Keysym::Return, "");
            } else {
                self.app.key(&Key { text: Some(c.into()), sym: Keysym::from_char(c), ..Key::default() });
            }
        }
        self
    }
    /// Until nothing moves.
    fn rest(&mut self) -> &mut Try {
        for _ in 0..600 {
            if !self.app.moving() {
                return self;
            }
            self.app.scene();
            self.app.tick(1.0 / 60.0);
        }
        panic!("it never comes to rest");
    }
    fn wait(&mut self, s: f64) -> &mut Try {
        self.t += s;
        self.app.time(self.t, NOW + (self.t * 1000.0) as u64);
        self.app.wake();
        self
    }
    fn texts(&self) -> Vec<&str> {
        self.app.keep.notes().iter().map(|n| n.text.as_str()).collect()
    }
    fn here(&self) -> &str {
        &self.app.keep.note(&self.app.current).unwrap().text
    }
    fn said(&self) -> &str {
        self.app.said.as_ref().map_or("", |s| &s.0)
    }
}
fn with_settings(notes: &[&str]) -> Try {
    try_with(notes, Taste { settings: page::settings(), ..Taste::default() })
}

/// The middle of a place that can be clicked.
fn middle(t: &Try, h: &Hot) -> (f32, f32) {
    let r = t.app.hots.iter().rev().find(|x| x.1 == *h).map(|x| x.0).unwrap_or_else(|| panic!("{h:?} is not there"));
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}
fn click(t: &mut Try, x: f32, y: f32) {
    t.app.point(x, y);
    t.app.press(x, y, false, false, false);
    t.app.release();
    t.rest();
    t.app.scene();
}
fn tap(t: &mut Try, h: Hot) {
    let (x, y) = middle(t, &h);
    click(t, x, y);
    t.wait(1.0);
}
/// Brings the pointer in, and waits until its buttons show.
fn come(t: &mut Try) {
    t.app.point(320.0, 470.0);
    t.rest();
    t.app.scene();
}
/// Where a byte of the text is in the window.
fn spot(t: &mut Try, at: usize) -> (f32, f32) {
    let (x0, _) = t.app.column(false);
    let z = t.app.taste.size;
    let id = t.app.current.clone();
    let p = t.app.pages.get_mut(&id).unwrap();
    let (x, y, h) = p.spot(&mut t.app.words, at);
    (x0 + x * z + 1.0, crate::app::HEAD + ((y - p.top.value) as f32 + h / 2.0) * z)
}
fn picked(t: &Try) -> String {
    let r = t.app.pages[&t.app.current].ink.leading().range();
    t.here()[r].into()
}
