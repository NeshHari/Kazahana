//! The pointer's own images, from the cursor theme the window manager asked for. A program that draws
//! its own cursor does not use them. Each is kept in memory too, at exactly the size it is shown in:
//! only then can the card show it on its cursor plane, and nothing is drawn while it moves.

use crate::Minato;
use crate::paint::{Item, Shaders, What};
use crate::spring::{Pull, Spring};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::{
    ImportMem,
    element::{Id, Kind, memory::MemoryBuffer},
    gles::{GlesRenderer, GlesTexture},
};
use smithay::input::pointer::CursorIcon;
use smithay::utils::Rectangle;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

struct Picture {
    id: Id,
    tex: GlesTexture,
    memory: Rc<MemoryBuffer>,
    size: (i32, i32),
    tip: (i32, i32),
    lasts: Duration,
}

pub struct Arrows {
    theme: (String, u32),
    /// By name and size in pixels. Empty if the theme has no such image.
    known: HashMap<(CursorIcon, u32), Vec<Picture>>,
    began: Instant,
    ticking: bool,
    /// The scale it is shown at, 1 at rest. A new shape is announced with one pulse.
    pub breath: Spring,
}

/// The pulse: half as large again after a tenth of a second, and at rest after half a second.
const BREATH: Pull = Pull { stiffness: 120.0, damping: 18.0 };
const KICK: f64 = 13.0;

impl Default for Arrows {
    fn default() -> Self {
        let name = std::env::var("XCURSOR_THEME").unwrap_or_else(|_| "default".into());
        let size = std::env::var("XCURSOR_SIZE")
            .ok()
            .and_then(|s| s.parse().ok())
            .filter(|s| (1..=512).contains(s))
            .unwrap_or(24);
        Arrows {
            theme: (name, size),
            known: HashMap::new(),
            began: Instant::now(),
            ticking: false,
            breath: Spring::still(1.0),
        }
    }
}

/// What the theme has for `icon`, in every size.
fn read(theme: &str, icon: CursorIcon) -> Option<Vec<xcursor::parser::Image>> {
    let named = |t: &str| {
        let t = xcursor::CursorTheme::load(t);
        // An older name in the theme itself comes before the newest name in a theme it inherits from. A theme
        // that names none inherits from the machine's default, which has them all.
        let names = std::iter::once(icon.name()).chain(icon.alt_names().iter().copied());
        names.filter_map(|n| t.load_icon_with_depth(n)).min_by_key(|(_, depth)| *depth).map(|(path, _)| path)
    };
    xcursor::parser::parse_xcursor(&std::fs::read(named(theme)?).ok()?)
}

/// Whether two images differ in shape and not only in colour: more than a twelfth of the visible
/// pixels are visible in only one of them.
fn another(a: &[u8], b: &[u8]) -> bool {
    let differ = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| a[3].abs_diff(b[3]) > 96).count();
    let there = a.chunks_exact(4).filter(|p| p[3] > 96).count();
    a.len() != b.len() || differ * 12 > there
}

fn load(r: &mut GlesRenderer, theme: &str, icon: CursorIcon, px: u32) -> Vec<Picture> {
    let Some(all) = read(theme, icon) else { return vec![] };
    // A little too large rather than too small.
    let Some(size) = all.iter().map(|i| i.size).min_by_key(|s| if *s >= px { s - px } else { 2 * (px - s) }) else {
        return vec![];
    };
    all.iter()
        .filter(|i| i.size == size)
        .filter_map(|i| {
            // Scaled to the size that was asked for, if the theme does not have it.
            let k = px as f64 / size as f64;
            let fit = |v: u32| ((v as f64 * k).round() as i32).max(1);
            let (w, h) = (fit(i.width), fit(i.height));
            // the bytes are BGRA as in the file, whatever xcursor calls them
            let bytes = resized(&i.pixels_rgba, (i.width as usize, i.height as usize), (w as usize, h as usize));
            picture(
                r,
                bytes,
                (w, h),
                ((i.xhot as f64 * k).round() as i32, (i.yhot as f64 * k).round() as i32),
                Duration::from_millis(i.delay.max(16) as u64),
            )
        })
        .collect()
}

/// The four bytes of every pixel of `from`, brought to another size: every new pixel is the mean
/// of what lies under it, and of its neighbours where it is smaller than one.
fn resized(bytes: &[u8], from: (usize, usize), to: (usize, usize)) -> Vec<u8> {
    if from == to {
        return bytes.to_vec();
    }
    // for each new row or column: the old ones it is made of, with their weights
    let parts = |old: usize, new: usize| -> Vec<Vec<(usize, f64)>> {
        let k = old as f64 / new as f64;
        let wide = k.max(1.0);
        (0..new)
            .map(|n| {
                let middle = (n as f64 + 0.5) * k;
                let list = ((middle - wide).floor().max(0.0) as usize..old)
                    .map(|o| (o, (1.0 - (o as f64 + 0.5 - middle).abs() / wide).max(0.0)));
                let list: Vec<_> = list.take(2 * wide.ceil() as usize + 2).filter(|p| p.1 > 0.0).collect();
                let sum: f64 = list.iter().map(|p| p.1).sum();
                list.into_iter().map(|(o, part)| (o, part / sum)).collect()
            })
            .collect()
    };
    let (across, down) = (parts(from.0, to.0), parts(from.1, to.1));
    let mut out = Vec::with_capacity(to.0 * to.1 * 4);
    for rows in &down {
        for columns in &across {
            for c in 0..4 {
                let v: f64 = rows
                    .iter()
                    .flat_map(|(y, a)| columns.iter().map(move |(x, b)| bytes[(y * from.0 + x) * 4 + c] as f64 * a * b))
                    .sum();
                out.push(v.round() as u8);
            }
        }
    }
    out
}

/// `bytes` are BGRA, as cards want a cursor.
fn picture(
    r: &mut GlesRenderer,
    bytes: Vec<u8>,
    size: (i32, i32),
    tip: (i32, i32),
    lasts: Duration,
) -> Option<Picture> {
    let tex = r.import_memory(&bytes, Fourcc::Argb8888, size.into(), false).ok()?;
    let memory = Rc::new(MemoryBuffer::from_slice(&bytes, Fourcc::Argb8888, size));
    Some(Picture { id: Id::new(), tex, memory, size, tip, lasts })
}

/// For when no theme is installed: a dot with a rim, enough to see where the pointer is.
fn dot(r: &mut GlesRenderer, scale: f64) -> Option<Picture> {
    let half = (7.0 * scale).ceil() as i32;
    let mut bytes = vec![];
    for (y, x) in (-half..half).flat_map(|y| (-half..half).map(move |x| (y as f64 + 0.5, x as f64 + 0.5))) {
        let within = |r: f64| (r * scale - x.hypot(y) + 0.5).clamp(0.0, 1.0);
        let (rim, light) = (within(7.0), within(5.0));
        bytes.extend(
            [(0.1, 1.0), (0.07, 0.95), (0.07, 0.95), (1.0, 1.0)]
                .map(|(a, b): (f64, f64)| ((a * rim * (1.0 - light) + b * light) * 255.0).round() as u8),
        );
    }
    picture(r, bytes, (2 * half, 2 * half), (half, half), Duration::from_secs(3600))
}

impl Arrows {
    /// The graphics context they were in is gone.
    pub fn forget(&mut self) {
        self.known.clear();
    }
    pub fn kept(&self, k: &mut crate::memory::Kept) {
        self.known.values().flatten().for_each(|p| k.add("pointers", &p.tex));
    }
    /// True while the pulse is still going.
    pub fn breathe(&mut self, dt: f64) -> bool {
        self.breath != Spring::still(1.0) && self.breath.step(dt, BREATH, 0.01)
    }
    /// True if the new theme's pointer has another shape.
    pub fn set_theme(&mut self, name: String, size: u32) -> bool {
        let mut new_shape = false;
        if self.theme != (name.clone(), size) && (1..=512).contains(&size) {
            let first =
                |theme: &str| read(theme, CursorIcon::Default)?.into_iter().min_by_key(|i| i.size.abs_diff(size));
            let both = first(&self.theme.0).zip(first(&name));
            new_shape = both.is_some_and(|(old, new)| another(&old.pixels_rgba, &new.pixels_rgba));
            if new_shape {
                self.breath = Spring { at: self.breath.at, vel: KICK, to: 1.0 };
            }
            self.theme = (name, size);
            self.known.clear();
        }
        new_shape
    }
}

impl Minato {
    /// The image for `icon`, with its hotspot at a place in pixels.
    pub fn arrow(
        &mut self,
        r: &mut GlesRenderer,
        shaders: &Rc<Shaders>,
        icon: CursorIcon,
        at: (f64, f64),
        scale: f64,
    ) -> Option<Item> {
        let a = &mut self.arrows;
        let px = (a.theme.1 as f64 * scale).round() as u32;
        let theme = a.theme.0.clone();
        let mut icon = icon;
        // Each scale has its own, and old scales must not pile up.
        if a.known.len() >= 128 {
            a.known.clear();
        }
        if a.known.entry((icon, px)).or_insert_with(|| load(r, &theme, icon, px)).is_empty() {
            icon = CursorIcon::Default;
            let known = a.known.entry((icon, px)).or_insert_with(|| load(r, &theme, icon, px));
            if known.is_empty() {
                known.extend(dot(r, scale));
            }
        }
        let list = a.known.get(&(icon, px)).filter(|l| !l.is_empty())?;
        let round: Duration = list.iter().map(|p| p.lasts).sum();
        let mut into = Duration::from_nanos((a.began.elapsed().as_nanos() % round.as_nanos()) as u64);
        let mut n = 0;
        while into >= list[n].lasts {
            into -= list[n].lasts;
            n += 1;
        }
        let p = &list[n];
        if list.len() > 1 && !a.ticking {
            a.ticking = true;
            let _ = self.handle.insert_source(
                calloop::timer::Timer::from_duration(p.lasts - into),
                |_, _, q: &mut Minato| {
                    q.arrows.ticking = false;
                    q.redraw_pointer();
                    calloop::timer::TimeoutAction::Drop
                },
            );
        }
        let rect = Rectangle::new((at.0.round() as i32 - p.tip.0, at.1.round() as i32 - p.tip.1).into(), p.size.into());
        Some(Item {
            id: p.id.clone(),
            part: 0,
            rect,
            what: What::Picture { tex: p.tex.clone(), memory: p.memory.clone() },
            alpha: 1.0,
            cut: None,
            kind: Kind::Cursor,
            shaders: shaders.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{BREATH, KICK, Spring, another, resized};

    #[test]
    fn another_colour_is_no_other_shape() {
        let shape = |there: fn(usize) -> bool, colour: u8| {
            (0..400).flat_map(|i| if there(i) { [colour, 9, 9, 255] } else { [0; 4] }).collect::<Vec<u8>>()
        };
        let (left, below): (fn(usize) -> bool, fn(usize) -> bool) = (|i| i % 20 < 10, |i| i / 20 < 10);
        assert!(!another(&shape(left, 10), &shape(left, 200)));
        assert!(another(&shape(left, 10), &shape(below, 10)) && another(&shape(left, 10), &[0; 16]));
    }
    #[test]
    fn a_breath_is_seen_and_ends() {
        let mut s = Spring { at: 1.0, vel: KICK, to: 1.0 };
        let (mut most, mut least, mut n) = (0.0, 9.0, 0);
        while s.step(1.0 / 60.0, BREATH, 0.01) {
            (most, least, n) = (s.at.max(most), s.at.min(least), n + 1);
            assert!(n < 60, "it does not end");
        }
        assert!((1.35..1.6).contains(&most) && least > 0.93 && s.at == 1.0, "{least} to {most} in {n}");
    }

    #[test]
    fn a_resized_picture_keeps_its_colour() {
        let one = |n: usize| [200u8, 100, 50, 255].repeat(n);
        for (from, to) in [((24, 24), (30, 30)), ((32, 32), (24, 24)), ((7, 5), (21, 3))] {
            assert_eq!(resized(&one(from.0 * from.1), from, to), one(to.0 * to.1));
        }
        // black and white side by side stay so
        let half = resized(&[0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255], (4, 1), (2, 1));
        assert!(half[0] < 70 && half[4] > 185);
    }
}
