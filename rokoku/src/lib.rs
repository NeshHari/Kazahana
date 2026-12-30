//! Rokoku (漏刻), the water clock by which Japan first told the time: a window that shows how
//! long something has been running, and nothing else.
//!
//! `run` counts, `shape` knows the figures as distances, `lay` finds their places, `dress` their
//! colours, `face` moves and paints them. None of these needs a desktop. `window` shows them on
//! one, and `stay` is the process that outlives it.
pub mod dress;
pub mod face;
pub mod lay;
pub mod run;
pub mod shape;
pub mod stay;
pub mod window;

/// The one place for its names: what people read, and what programs go by.
pub const TITLE: &str = "Rokoku";
pub const NAME: &str = "rokoku";
