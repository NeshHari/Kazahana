//! The numbers that requests come in, as Minato counts: seconds, shares of the whole, colours and places, each
//! within limits, because a client may send anything.

use crate::spring::Pull;
use smithay::utils::{Logical, Point, Rectangle};

/// The limits for places and sizes: more than any layout needs, and small enough that adding up
/// a few of them does not overflow.
const FAR: i32 = 1 << 20;
pub(super) const LARGE: i32 = 1 << 15;
pub(super) fn spot(x: i32, y: i32) -> Point<i32, Logical> {
    (x.clamp(-FAR, FAR), y.clamp(-FAR, FAR)).into()
}
pub(super) fn boxed(x: i32, y: i32, w: i32, h: i32) -> Option<Rectangle<i32, Logical>> {
    (w > 0 && h > 0).then(|| Rectangle::new(spot(x, y), (w.min(2 * FAR), h.min(2 * FAR)).into()))
}

pub(super) fn short(v: u32) -> f64 {
    v.min(4096) as f64
}
/// At most ten seconds.
pub(super) fn seconds(ms: u32) -> f64 {
    ms.min(10_000) as f64 / 1000.0
}
/// Always with some damping, or the spring would never come to rest.
pub(super) fn pull(stiffness: f64, damping: f64) -> Pull {
    Pull { stiffness: stiffness.clamp(0.0, 100_000.0), damping: damping.clamp(0.1, 10_000.0) }
}
fn part(v: u32) -> f32 {
    (v as f64 / u32::MAX as f64) as f32
}
pub(super) fn parts(r: u32, g: u32, b: u32, a: u32) -> [f32; 4] {
    [part(r), part(g), part(b), part(a)]
}
/// A share in minato_looks_v1 is in ten-thousandths. At most ten times the whole.
pub(super) fn share(v: u32) -> f32 {
    v.min(100_000) as f32 / 10_000.0
}
/// A share that cannot be more than the whole.
pub(super) fn whole_share(v: u32) -> f32 {
    share(v).min(1.0)
}
/// 0xRRGGBB at this opacity, with premultiplied alpha.
pub(super) fn colour(rgb: u32, strong: f32) -> [f32; 4] {
    let c = |n: u32| (rgb >> n & 0xff) as f32 / 255.0 * strong;
    [c(16), c(8), c(0), strong]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_units_of_looks() {
        assert_eq!((share(10_000), share(12_500), share(u32::MAX), whole_share(12_500)), (1.0, 1.25, 10.0, 1.0));
        assert_eq!(whole_share(8_800), 0.88);
        assert_eq!(colour(0xff8000, 1.0), [1.0, 128.0 / 255.0, 0.0, 1.0]);
        assert_eq!(colour(0xffffff, 0.5), [0.5; 4]);
        // the top byte is ignored
        assert_eq!(colour(0xff00_0000, 0.0), [0.0; 4]);
    }
}
