//! MINATO_SAME checks the damage tracking. Every frame is drawn twice: once as for a screen,
//! where only the damage is drawn over the last frame, hidden parts are left out and blurs are
//! reused; and once from scratch, everything from the bottom up. Then the two are compared pixel
//! by pixel. This is slow and only for the checks.
//!
//!   MINATO_SAME=FOLDER    prints `same: ...` for each frame and saves the first few
//!                         that differ in FOLDER

use crate::glass::{Glass, Whose};
use crate::paint::{Frost, Item, Shaders, What};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::{
    Bind, ExportMem, Frame, Offscreen, Renderer,
    damage::OutputDamageTracker,
    gles::{GlesRenderer, GlesTexture},
};
use smithay::output::Output;
use smithay::utils::{Rectangle, Size, Transform};

type Fails = Box<dyn std::error::Error>;

/// How much a colour value (0 to 255) may differ. In a scaled texture a graphics card samples to
/// 1/256 of a pixel in each direction, and not quite the same for a part as for the whole. Between
/// black and white that makes 1 in each direction, and more where two such textures overlap. Real
/// errors are far larger.
const NEAR: u8 = 4;

pub struct Same {
    folder: Option<std::path::PathBuf>,
    kept: Option<(GlesTexture, OutputDamageTracker, Size<i32, smithay::utils::Physical>, Transform)>,
    frames: u32,
    bad: u32,
}

impl Default for Same {
    fn default() -> Self {
        Same { folder: std::env::var_os("MINATO_SAME").map(Into::into), kept: None, frames: 0, bad: 0 }
    }
}

fn bytes(r: &mut GlesRenderer, t: &mut GlesTexture, w: i32, h: i32) -> Result<Vec<u8>, Fails> {
    let target = r.bind(t)?;
    let map = r.copy_framebuffer(&target, Rectangle::from_size((w, h).into()), Fourcc::Abgr8888)?;
    Ok(r.map_texture(&map)?.to_vec())
}

impl Same {
    pub fn wanted(&self) -> bool {
        self.folder.is_some()
    }

    /// `asked` is every item, the bottom one first. `out` is what the screen gets, the top one
    /// first; its first `pointer` items are the pointer.
    #[allow(clippy::too_many_arguments)]
    pub fn compare(
        &mut self,
        r: &mut GlesRenderer,
        shaders: &Shaders,
        output: &Output,
        asked: &[Item],
        wall: usize,
        frost: Frost,
        out: &[Item],
        pointer: usize,
    ) {
        let said =
            self.frame(r, shaders, output, asked, wall, frost, out, pointer).unwrap_or_else(|e| format!("failed: {e}"));
        println!("same: {} {} {said}", output.name(), self.frames);
        self.frames += 1;
    }

    #[allow(clippy::too_many_arguments)]
    fn frame(
        &mut self,
        r: &mut GlesRenderer,
        shaders: &Shaders,
        output: &Output,
        asked: &[Item],
        wall: usize,
        frost: Frost,
        out: &[Item],
        pointer: usize,
    ) -> Result<String, Fails> {
        let size = output.current_mode().ok_or("no mode")?.size;
        let turn = output.current_transform();
        if self.kept.as_ref().is_none_or(|k| (k.2, k.3) != (size, turn)) {
            self.kept = Some((
                r.create_buffer(Fourcc::Abgr8888, (size.w, size.h).into())?,
                OutputDamageTracker::from_output(output),
                size,
                turn,
            ));
        }
        let (kept, damage, ..) = self.kept.as_mut().unwrap();
        let drawn: u64 = {
            let mut target = r.bind(kept)?;
            let done = damage.render_output(r, &mut target, 1, out, [0.0, 0.0, 0.0, 1.0])?;
            let _ = done.sync.wait();
            done.damage.map_or(0, |d| d.iter().map(|r| r.size.w as u64 * r.size.h as u64).sum())
        };

        let seen = turn.transform_size(size);
        let mut items = asked.to_vec();
        for n in 0..items.len() {
            let What::Glass(whose, _) = &items[n].what else { continue };
            let whose = whose.clone();
            let below = if whose == Whose::Wall { wall.min(n) } else { n };
            let soft = Glass::afresh(r, shaders, &items[..below], seen, frost)?;
            items[n].what = What::Glass(whose, Some((soft, frost.look)));
        }
        items.extend(out[..pointer].iter().rev().cloned());
        let mut whole: GlesTexture = r.create_buffer(Fourcc::Abgr8888, (size.w, size.h).into())?;
        {
            let mut target = r.bind(&mut whole)?;
            let mut frame = r.render(&mut target, size, turn.invert())?;
            frame.clear([0.0, 0.0, 0.0, 1.0].into(), &[Rectangle::from_size(seen)])?;
            for i in &items {
                i.paint(&mut frame, &[i.rect])?;
            }
            let _ = frame.finish()?.wait();
        }

        let (a, b) = (bytes(r, kept, size.w, size.h)?, bytes(r, &mut whole, size.w, size.h)?);
        let (mut most, mut count, mut any, mut first) = (0, 0, 0, None);
        for (n, (a, b)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
            let by = (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0);
            most = most.max(by);
            any += (by > 0) as u32;
            if by > NEAR {
                count += 1;
                first = first.or(Some((n as i32 % size.w, n as i32 / size.w)));
            }
        }
        if let (Some((x, y)), Some(folder)) = (first, &self.folder) {
            self.bad += 1;
            if self.bad <= 5 {
                for (name, all) in [("kept", &a), ("whole", &b)] {
                    let mut text = format!("P6\n{} {}\n255\n", size.w, size.h).into_bytes();
                    text.extend(all.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
                    std::fs::write(folder.join(format!("{}-{}-{name}.ppm", output.name(), self.frames)), text)?;
                }
            }
            return Ok(format!("DIFFERS in {count} pixels by up to {most}, first at {x},{y}; drawn {drawn}"));
        }
        Ok(format!("drawn {drawn}, {any} pixels off by up to {most}"))
    }
}
