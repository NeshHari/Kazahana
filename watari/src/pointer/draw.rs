//! Draws the desktop's own pointers in the colours of the theme and its accent, without
//! another program. Each picture is drawn at its own size and not scaled from another.
//!
//! An Xcursor file is a table of pictures, each with its size, its hot spot and its
//! pixels as premultiplied ARGB.

mod arrow;
mod drop;
mod feather;
mod glass;
mod kit;
mod pen;

use kit::Style;
use pen::{Pen, Rgb};
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The four pointers: the name in commands, and the one that people see.
pub const STYLES: [(&str, &str); 4] =
    [("arrow", "Round arrow"), ("drop", "Drop"), ("feather", "Feather"), ("glass", "Glass")];

/// The colours of a pointer. `ink` is dark and `rim` is pale in every theme: in a light one
/// the ink is the theme's text and the rim its base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    pub ink: [u8; 3],
    pub rim: [u8; 3],
    pub accent: [u8; 3],
    pub companion: [u8; 3],
    pub light: bool,
}

/// The same as numbers from 0 to 1, for the pen.
pub(crate) struct Ink {
    ink: Rgb,
    rim: Rgb,
    accent: Rgb,
    companion: Rgb,
}
impl From<&Colours> for Ink {
    fn from(c: &Colours) -> Ink {
        let of = |c: [u8; 3]| c.map(|v| v as f32 / 255.0);
        Ink { ink: of(c.ink), rim: of(c.rim), accent: of(c.accent), companion: of(c.companion) }
    }
}

/// The size a program asks for, how wide its picture is drawn, and the number its width has to
/// be a multiple of: programs with a scale of 2, 3 or 4 need that.
/// 24 times 1, 1.25, 1.5, 1.6667, 2, 2.5, 3 and 4, and 32 for people who want it larger.
type Size = (u32, usize, usize);
const SIZES: [Size; 9] = [
    (24, 32, 1),
    (30, 40, 2),
    (32, 44, 2),
    (36, 48, 3),
    (40, 54, 2),
    (48, 64, 4),
    (60, 80, 4),
    (72, 96, 6),
    (96, 132, 12),
];

macro_rules! shapes {
    ($($shape:ident $name:literal: $also:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Shape { $($shape),* }
        /// Each shape, the name of its file, and its other names: those of X and of older
        /// toolkits, and the hashes of pictures that some programs still ask for.
        const SHAPES: &[(Shape, &str, &str)] = &[$((Shape::$shape, $name, $also)),*];
    };
}
shapes! {
    Default "default": "left_ptr arrow top_left_arrow left-arrow";
    Pointer "pointer": "hand1 hand2 hand pointing_hand pointing-hand e29285e634086352946a0e7090d73106 9d800788f1b08800ae810202380a0822";
    Text "text": "xterm ibeam";
    VerticalText "vertical-text": "048008013003cff3c00c801001200000";
    Wait "wait": "watch";
    Progress "progress": "left_ptr_watch half-busy 00000000000000020006000e7e9ffc3f 08e8e1c95fe2fc01f976f1e063a24ccd 3ecb610c1bf2410f44200f48c40d3599";
    Crosshair "crosshair": "cross tcross cross_reverse diamond_cross target dotbox draped_box icon color-picker";
    Move "move": "fleur all-scroll all-resize size_all size-all 4498f0e0c1937ffe01fd06f973665830 9081237383d90e509aa00f00170e968f";
    Grab "grab": "openhand open-hand 9141b49c8149039304290b508d208c40 5aca4d189052212118709018842178c0";
    Grabbing "grabbing": "closedhand closed-hand dnd-none dnd-move fcf21c00b30f7e3f83fe0dfd12e71cff 208530c400c041818281048008011002";
    NsResize "ns-resize": "n-resize s-resize top_side bottom_side size_ver size-ver sb_v_double_arrow v_double_arrow double_arrow base_arrow_up base_arrow_down 00008160000006810000408080010102";
    EwResize "ew-resize": "e-resize w-resize left_side right_side size_hor size-hor sb_h_double_arrow h_double_arrow 028006030e0e7ebffc7f7070c0600140";
    NwseResize "nwse-resize": "nw-resize se-resize top_left_corner bottom_right_corner size_fdiag size-fdiag bd_double_arrow ul_angle lr_angle c7088f0f3e6c8088236ef8e1e3e70000";
    NeswResize "nesw-resize": "ne-resize sw-resize top_right_corner bottom_left_corner size_bdiag size-bdiag fd_double_arrow ur_angle ll_angle fcf1c3c7cd4491d801f1e1c78f100000";
    ColResize "col-resize": "split_h 14fef782d02440884392942c11205230";
    RowResize "row-resize": "split_v 2870a09082c103050810ffdffffe0204";
    NotAllowed "not-allowed": "crossed_circle circle forbidden 03b6e0fcb3499374a867c041f52298f0";
    NoDrop "no-drop": "dnd-no-drop 03b6e0fcb3499374a867d041f52298f0";
    Copy "copy": "dnd-copy 1081e37283d90000800003c07f3ef6bf 6407b0e94181790501fd1e167b474872 b66166c04f8c3109214a4fbd64a50fc8 08ffe1cb5fe6fc01f906f1c063814ccf";
    Alias "alias": "link dnd-link 3085a0e285430894940527032f8b26df 640fb0e74195791501fd1ed57b41487f a2a266d0498c3104214a47bd64ab0fc8 0876e1c15ff2fc01f906f1c363074c0f";
    ContextMenu "context-menu": "";
    Cell "cell": "plus";
    Help "help": "question_arrow whats_this left_ptr_help dnd-ask gumby 5c6cd98b3f3ebcb1f9c7f1c204630408 d9ce0ab605698f320427677b458ad60b";
    ZoomIn "zoom-in": "zoom_in f41c0e382c94c0958e07017e42b00462";
    ZoomOut "zoom-out": "zoom_out f41c0e382c97c0938e07017e42800402";
    UpArrow "up-arrow": "up_arrow sb_up_arrow center_ptr";
    DownArrow "down-arrow": "down_arrow sb_down_arrow";
    LeftArrow "left-side-arrow": "sb_left_arrow";
    RightArrow "right-side-arrow": "sb_right_arrow";
    RightPtr "right_ptr": "draft_large draft_small top_right_arrow";
    Pencil "pencil": "draft";
    Pirate "pirate": "X_cursor x-cursor kill";
}

fn style(id: &str) -> &'static (dyn Style + Sync) {
    match id {
        "drop" => &drop::Drop,
        "feather" => &feather::Feather,
        "glass" => &glass::Glass,
        _ => &arrow::Arrow,
    }
}

/// How many frames a shape has at a size. Only the waiting pointers move. Large frames take
/// much space, so large sizes have fewer and the largest has one.
fn steps(shape: Shape, size: u32) -> usize {
    match (moves(shape), size) {
        (false, _) | (_, 73..) => 1,
        (_, ..=48) => 12,
        _ => 6,
    }
}
/// The sizes a shape is drawn at. The old X shapes, which hardly any program asks for, have
/// only four: a program takes the nearest.
fn sizes(shape: Shape) -> impl Iterator<Item = &'static Size> {
    use Shape::*;
    let old = matches!(shape, UpArrow | DownArrow | LeftArrow | RightArrow | RightPtr | Pencil | Pirate);
    SIZES.iter().filter(move |s| !old || matches!(s.0, 24 | 36 | 48 | 72))
}
fn moves(shape: Shape) -> bool {
    matches!(shape, Shape::Wait | Shape::Progress)
}
/// How long a round takes, in milliseconds.
const ROUND: u32 = 1080;

/// A shape at one size, with the empty edges cut off.
struct Picture {
    size: u32,
    wide: usize,
    high: usize,
    hot: [usize; 2],
    stay: u32,
    frames: Vec<Vec<u32>>,
}

fn picture(style: &dyn Style, shape: Shape, ink: &Ink, (size, side, by): Size, steps: usize) -> Picture {
    let mut still = Pen::new(size, side);
    style.still(shape, &mut still, ink);
    let (mut hot, mut seen) = ([0; 2], [side, side, 0, 0]);
    let whole: Vec<Vec<u32>> = (0..steps)
        .map(|i| {
            let mut pen = still.clone();
            let at = style.draw(shape, &mut pen, ink, i as f32 / steps as f32);
            hot = at.map(|h| ((h * pen.k) as usize).min(side - 1));
            let dots = pen.done();
            seen = pen::both(seen, pen.seen(&dots, hot));
            dots
        })
        .collect();
    // All frames are cut alike, in steps of `by`.
    let from = [seen[0], seen[1]].map(|v| v / by * by);
    let to = [seen[2], seen[3]].map(|v| v.div_ceil(by) * by);
    let frames = whole
        .iter()
        .map(|f| f.chunks(side).take(to[1]).skip(from[1]).flat_map(|l| &l[from[0]..to[0]]).copied().collect())
        .collect();
    let stay = if steps > 1 { ROUND / steps as u32 } else { 0 };
    Picture {
        size,
        wide: to[0] - from[0],
        high: to[1] - from[1],
        hot: [hot[0] - from[0], hot[1] - from[1]],
        stay,
        frames,
    }
}

fn file(pictures: &[Picture]) -> Vec<u8> {
    const IMAGE: u32 = 0xfffd_0002;
    let count: usize = pictures.iter().map(|p| p.frames.len()).sum();
    let mut words: Vec<u32> = vec![u32::from_le_bytes(*b"Xcur"), 16, 0x1_0000, count as u32];
    let mut at = 16 + 12 * count;
    for p in pictures {
        for f in &p.frames {
            words.extend([IMAGE, p.size, at as u32]);
            at += 36 + 4 * f.len();
        }
    }
    for p in pictures {
        for f in &p.frames {
            words.extend([
                36,
                IMAGE,
                p.size,
                1,
                p.wide as u32,
                p.high as u32,
                p.hot[0] as u32,
                p.hot[1] as u32,
                p.stay,
            ]);
            words.extend(f);
        }
    }
    let mut bytes = Vec::with_capacity(4 * words.len());
    words.iter().for_each(|w| bytes.extend_from_slice(&w.to_le_bytes()));
    bytes
}

/// Writes the whole pointer theme of one style in these colours into the folder `into`.
#[cfg(test)]
fn make(style: &str, colours: &Colours, into: &Path) -> io::Result<()> {
    begin(style, colours, into)?;
    finish(style, colours, into)
}
/// Draws every shape of one style into the folder `into`, the two waiting ones as a still
/// picture. The theme can be used from then on. Give it a new folder beside the one in use
/// and rename that, so that no program finds a half-written theme.
pub fn begin(style: &str, colours: &Colours, into: &Path) -> io::Result<()> {
    let label = known(style)?;
    fs::create_dir_all(into.join("cursors"))?;
    for (_, name, also) in SHAPES {
        for other in also.split_whitespace() {
            let link = into.join("cursors").join(other);
            let _ = fs::remove_file(&link);
            symlink(name, link)?;
        }
    }
    write(style, colours, into, &SHAPES.iter().collect::<Vec<_>>(), false)?;
    fs::write(
        into.join("index.theme"),
        format!(
            "[Icon Theme]\nName={label} pointer\nComment=Drawn by Watari in the theme's colours\nInherits=hicolor\n"
        ),
    )
}
/// Adds the animated waiting pointers. A program that has loaded the theme before keeps the
/// still ones until it loads it again.
pub fn finish(style: &str, colours: &Colours, into: &Path) -> io::Result<()> {
    known(style)?;
    write(style, colours, into, &SHAPES.iter().filter(|s| moves(s.0)).collect::<Vec<_>>(), true)
}
/// Whether every shape is there and not empty. After a power cut there may be empty files.
pub fn whole(made: &Path) -> bool {
    SHAPES.iter().all(|(_, name, _)| fs::metadata(made.join("cursors").join(name)).is_ok_and(|m| m.len() > 0))
}
fn known(style: &str) -> io::Result<&'static str> {
    let found = STYLES.iter().find(|(id, _)| *id == style).map(|(_, label)| *label);
    found.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, format!("there is no pointer called \"{style}\"")))
}

type Named = (Shape, &'static str, &'static str);
/// Draws these shapes on up to eight threads, and writes each file when its last size is done.
fn write(id: &str, colours: &Colours, into: &Path, shapes: &[&Named], moving: bool) -> io::Result<()> {
    let (style, ink) = (style(id), Ink::from(colours));
    let done: Vec<Mutex<Vec<Picture>>> = shapes.iter().map(|_| Mutex::default()).collect();
    // The large ones first, so that no thread is left with one at the end.
    let mut parts: Vec<(usize, Size, usize)> = vec![];
    for (n, (shape, ..)) in shapes.iter().enumerate() {
        parts.extend(sizes(*shape).map(|size| (n, *size, if moving { steps(*shape, size.0) } else { 1 })));
    }
    parts.sort_by_key(|(_, (_, side, _), steps)| std::cmp::Reverse(steps * side * side));
    let next = AtomicUsize::new(0);
    let work = || -> io::Result<()> {
        while let Some((n, size, steps)) = parts.get(next.fetch_add(1, Ordering::Relaxed)) {
            let (shape, name, _) = shapes[*n];
            let one = picture(style, *shape, &ink, *size, *steps);
            let mut all = done[*n].lock().unwrap();
            all.push(one);
            if all.len() == sizes(*shape).count() {
                all.sort_by_key(|p| p.size);
                // Write beside it and rename: the still one may be in use.
                let new = into.join("cursors").join(format!(".{name}"));
                // On an error, such as a full disk, remove the new file.
                fs::write(&new, file(&all))
                    .and_then(|()| fs::rename(&new, into.join("cursors").join(name)))
                    .inspect_err(|_| drop(fs::remove_file(&new)))?;
            }
        }
        Ok(())
    };
    let hands = std::thread::available_parallelism().map_or(2, |n| n.get()).min(8);
    std::thread::scope(|s| {
        let all: Vec<_> = (0..hands).map(|_| s.spawn(work)).collect();
        all.into_iter()
            .try_for_each(|h| h.join().unwrap_or_else(|_| Err(io::Error::other("a pointer could not be drawn"))))
    })
}

#[cfg(test)]
mod tests;
