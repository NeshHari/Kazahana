//! The blur behind translucent windows ("glass"), a dual Kawase blur. It uses two textures at half
//! the size of the screen: the backdrop, sharp, and the same blurred. Both are kept from frame to
//! frame, and only damage is drawn again: a cursor that blinks behind a window costs an area as
//! wide as the blur, not the whole screen.
//!
//! Every step of the blur lies on a grid that starts at the corner of the screen. So a part that
//! is drawn alone is the same to the last bit as in a full redraw. Nothing shimmers when windows
//! move, and there are no seams.

use crate::board::{Shape, Shown, differ, look, shapes};
use crate::paint::{Frost, Item, Shaders, What};
use crate::region::{Px, Region, both, px, sides};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::{
    Bind, Frame, Offscreen, Renderer, Texture,
    gles::{Capability, GlesError, GlesFrame, GlesRenderer, GlesTexture, ffi},
};
use smithay::utils::{Physical, Size, Transform};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use wayland_server::backend::ObjectId;

/// Whose glass it is, which decides what is behind it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Whose {
    /// A tile's or a bar's: the wallpaper alone.
    Wall,
    /// Of a window or menu that lies over others: everything below it.
    Win(u64),
    Menu(ObjectId),
}

/// The program for the blur's steps, used with plain GL. With Smithay's `Frame`, each step would be
/// a frame with its own flush and fence; this way all of them go to the graphics card together.
pub struct Spread {
    program: u32,
    onto: u32,
    corner: u32,
    part: i32,
    texel: i32,
    most: i32,
    reach: i32,
    up: i32,
}

const CORNERS: [f32; 8] = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0];

impl Spread {
    pub fn new(gl: &ffi::Gles2) -> Result<Self, GlesError> {
        // SAFETY: plain GL calls on the renderer's own current context; every pointer is to
        // something that lives longer than the call.
        unsafe {
            let program = gl.CreateProgram();
            for (kind, text) in [
                (ffi::VERTEX_SHADER, include_str!("../shaders/spread.vert")),
                (ffi::FRAGMENT_SHADER, include_str!("../shaders/spread.frag")),
            ] {
                let shader = gl.CreateShader(kind);
                gl.ShaderSource(shader, 1, &text.as_ptr().cast(), &(text.len() as i32));
                gl.CompileShader(shader);
                let mut fine = 0;
                gl.GetShaderiv(shader, ffi::COMPILE_STATUS, &mut fine);
                if fine == 0 {
                    return Err(GlesError::ShaderCompileError);
                }
                gl.AttachShader(program, shader);
                gl.DeleteShader(shader);
            }
            gl.LinkProgram(program);
            let mut fine = 0;
            gl.GetProgramiv(program, ffi::LINK_STATUS, &mut fine);
            if fine == 0 {
                return Err(GlesError::ProgramLinkError);
            }
            let mut onto = 0;
            gl.GenFramebuffers(1, &mut onto);
            let find = |name: &std::ffi::CStr| gl.GetUniformLocation(program, name.as_ptr().cast());
            Ok(Spread {
                program,
                onto,
                corner: gl.GetAttribLocation(program, c"corner".as_ptr().cast()) as u32,
                part: find(c"part"),
                texel: find(c"texel"),
                most: find(c"most"),
                reach: find(c"reach"),
                up: find(c"up"),
            })
        }
    }

    /// Redirects the frame's drawing to `tex`, which has half the size of the screen.
    fn draw_onto(&self, gl: &ffi::Gles2, tex: &GlesTexture) {
        // SAFETY: the texture is alive, and Smithay sets all of this state again at its next frame.
        unsafe {
            gl.BindFramebuffer(ffi::FRAMEBUFFER, self.onto);
            gl.FramebufferTexture2D(ffi::FRAMEBUFFER, ffi::COLOR_ATTACHMENT0, ffi::TEXTURE_2D, tex.tex_id(), 0);
            gl.Viewport(0, 0, tex.width() as i32, tex.height() as i32);
            gl.Disable(ffi::SCISSOR_TEST);
        }
    }

    /// Downsamples from `sharp` to the smallest of `steps` and up again into `soft`, where only
    /// `part` of the screen is written. Returns the number of pixels drawn.
    fn run(
        &self,
        gl: &ffi::Gles2,
        sharp: &GlesTexture,
        steps: &[GlesTexture],
        soft: &GlesTexture,
        part: &Px,
        frost: Frost,
    ) -> u64 {
        let last = steps.len();
        let level = |n: usize| if n == 0 { sharp } else { &steps[n - 1] };
        let down = (0..last).map(|n| (level(n), &steps[n], n + 1, 0.0));
        let up = (0..last).rev().map(|n| (&steps[n], if n == 0 { soft } else { &steps[n - 1] }, n, 1.0));
        // The area for the steps in between. It is wide enough that the wrong pixels at its rim do not
        // reach `part`.
        let all = px(0, 0, 2 * sharp.width() as i32, 2 * sharp.height() as i32);
        let wide = Region::from(*part).grown(reach(frost), 2 << last, &anywhere());
        let (part, wide) = (both(part, &all).unwrap_or_default(), wide.rects().first().copied().unwrap_or_default());
        let mut cost = 0;
        // SAFETY: as above.
        unsafe {
            gl.Enable(ffi::SCISSOR_TEST);
            gl.Disable(ffi::BLEND);
            gl.UseProgram(self.program);
            gl.ActiveTexture(ffi::TEXTURE0);
            gl.BindFramebuffer(ffi::FRAMEBUFFER, self.onto);
            gl.BindBuffer(ffi::ARRAY_BUFFER, 0);
            gl.EnableVertexAttribArray(self.corner);
            if gl.VertexAttribDivisor.is_loaded() {
                gl.VertexAttribDivisor(self.corner, 0);
            }
            gl.VertexAttribPointer(self.corner, 2, ffi::FLOAT, ffi::FALSE, 0, CORNERS.as_ptr().cast());
            gl.Uniform1f(self.reach, spacing(frost));
            for (from, to, n, way) in down.chain(up) {
                let (fw, fh, w, h) = (from.width() as f32, from.height() as f32, to.width() as i32, to.height() as i32);
                let [l, t, r, b] = sides(if n == 0 { &part } else { &wide });
                let by = 2 << n;
                let Some(box_) = both(
                    &px(l.div_euclid(by), t.div_euclid(by), (r + by - 1).div_euclid(by), (b + by - 1).div_euclid(by)),
                    &px(0, 0, w, h),
                ) else {
                    continue;
                };
                gl.FramebufferTexture2D(ffi::FRAMEBUFFER, ffi::COLOR_ATTACHMENT0, ffi::TEXTURE_2D, to.tex_id(), 0);
                gl.Viewport(0, 0, w, h);
                gl.Scissor(box_.loc.x, box_.loc.y, box_.size.w, box_.size.h);
                gl.BindTexture(ffi::TEXTURE_2D, from.tex_id());
                gl.TexParameteri(ffi::TEXTURE_2D, ffi::TEXTURE_MIN_FILTER, ffi::LINEAR as i32);
                gl.TexParameteri(ffi::TEXTURE_2D, ffi::TEXTURE_MAG_FILTER, ffi::LINEAR as i32);
                // One pixel of the smaller texture is exactly two of the larger, even where an
                // odd size makes the last one half empty.
                let step = if way == 0.0 { 2.0 } else { 0.5 };
                gl.Uniform2f(self.part, w as f32 * step / fw, h as f32 * step / fh);
                gl.Uniform2f(self.texel, 1.0 / fw, 1.0 / fh);
                gl.Uniform2f(self.most, 1.0 - 0.5 / fw, 1.0 - 0.5 / fh);
                gl.Uniform1f(self.up, way);
                gl.DrawArrays(ffi::TRIANGLE_STRIP, 0, 4);
                cost += box_.size.w as u64 * box_.size.h as u64;
            }
            gl.DisableVertexAttribArray(self.corner);
            gl.BindTexture(ffi::TEXTURE_2D, 0);
            gl.Disable(ffi::SCISSOR_TEST);
            gl.Enable(ffi::BLEND);
            gl.BlendFunc(ffi::ONE, ffi::ONE_MINUS_SRC_ALPHA);
        }
        cost
    }
}

/// A limit for `Region::grown` that does not stop at the edge of the screen.
fn anywhere() -> Px {
    px(0, 0, 1 << 29, 1 << 29)
}

/// How far apart a step takes its samples, in pixels of the texture it reads.
fn spacing(f: Frost) -> f32 {
    f.radius.clamp(1.0, 20.0) / 2.5
}

fn steps(f: Frost) -> usize {
    f.passes.clamp(1, 10)
}

/// How far away a pixel can be and still count in another one's blur, in screen pixels: the
/// farthest sample of every step, one more pixel for linear filtering, and 4 for the first and
/// the last texture, which have half the screen's size.
fn reach(f: Frost) -> i32 {
    let r = spacing(f).abs();
    let way = |n: usize| {
        let texel = (2 << n) as f32;
        (0.5 * r + 1.0) * texel + (r + 1.0) * 2.0 * texel
    };
    (0..steps(f)).map(way).sum::<f32>().ceil() as i32 + 4
}

/// The backdrop, sharp and blurred. Windows that are far enough apart share a pair.
struct Pair {
    sharp: GlesTexture,
    soft: GlesTexture,
}

/// The state of one glass, or of all those that have only the wallpaper behind them.
struct Pane {
    pair: usize,
    /// Where `sharp` is up to date, and what is drawn there.
    from: Region,
    shown: Vec<Shown>,
    /// Where `soft` is up to date. Both can be more than is visible now.
    ready: Region,
    /// Where the blur changed in this frame.
    fresh: Region,
    /// It is kept, but no visible glass shows it.
    unused: bool,
}

/// How far ahead the blur is drawn when glass moves over something that stands still, in pixels.
/// A wide strip now and then costs far less than a narrow one in every frame, each with its rim.
const AHEAD: i32 = 128;

/// How long a texture is kept that nothing shows. What is hidden often comes back at once.
const KEPT: Duration = Duration::from_secs(10);

/// What has to be drawn for one pane.
struct Job {
    pair: usize,
    paint: Vec<(usize, Region)>,
    clear: Region,
    spread: Region,
}

#[derive(Default)]
pub struct Glass {
    size: Size<i32, Physical>,
    frost: Option<Frost>,
    pairs: Vec<Pair>,
    steps: Vec<GlesTexture>,
    panes: HashMap<Whose, Pane>,
    /// A single pixel, for glass that is completely covered: it only has to have some texture.
    covered: Option<GlesTexture>,
    /// Since when there are more pairs than are needed, and since when no glass is seen at all.
    spare: Option<Instant>,
    unseen: Option<Instant>,
    pub blurs: u64,
    /// Pixels drawn for `blurs`.
    pub blurred: u64,
}

/// A texture to draw into, with ten bits per channel if the card can: a blur is all soft
/// gradients, and with eight they would show banding.
fn picture(r: &mut GlesRenderer, size: (i32, i32)) -> Result<GlesTexture, GlesError> {
    let fine = r.capabilities().contains(&Capability::_10Bit);
    let mut make = |format| -> Result<GlesTexture, GlesError> {
        let mut t: GlesTexture = r.create_buffer(format, size.into())?;
        // Fails if the card cannot render to this format.
        drop(r.bind(&mut t)?);
        r.with_context(|gl| {
            // SAFETY: the texture was just made in this context.
            unsafe {
                gl.BindTexture(ffi::TEXTURE_2D, t.tex_id());
                gl.TexParameteri(ffi::TEXTURE_2D, ffi::TEXTURE_WRAP_S, ffi::CLAMP_TO_EDGE as i32);
                gl.TexParameteri(ffi::TEXTURE_2D, ffi::TEXTURE_WRAP_T, ffi::CLAMP_TO_EDGE as i32);
                gl.BindTexture(ffi::TEXTURE_2D, 0);
            }
        })?;
        Ok(t)
    };
    if fine && let Ok(t) = make(Fourcc::Abgr2101010) {
        return Ok(t);
    }
    make(Fourcc::Abgr8888)
}

fn half(v: i32, times: usize) -> i32 {
    (0..times).fold(v, |v, _| (v + 1) / 2).max(1)
}

impl Glass {
    pub fn kept(&self, k: &mut crate::memory::Kept) {
        self.pairs
            .iter()
            .flat_map(|p| [&p.sharp, &p.soft])
            .chain(&self.steps)
            .chain(&self.covered)
            .for_each(|t| k.add("blur", t));
    }

    fn pair(&mut self, r: &mut GlesRenderer, n: usize) -> Result<(), GlesError> {
        let size = (half(self.size.w, 1), half(self.size.h, 1));
        while self.pairs.len() <= n {
            self.pairs.push(Pair { sharp: picture(r, size)?, soft: picture(r, size)? });
        }
        Ok(())
    }

    /// Gives every glass among `items` (the bottom one first) its blurred backdrop. The first
    /// `wall` items are the wallpaper. Returns the shape of every item.
    pub fn fill(
        &mut self,
        r: &mut GlesRenderer,
        shaders: &Shaders,
        items: &mut [Item],
        wall: usize,
        size: Size<i32, Physical>,
        frost: Frost,
    ) -> Result<Vec<Rc<Shape>>, GlesError> {
        if self.size != size || self.frost != Some(frost) {
            *self = Glass { size, frost: Some(frost), blurs: self.blurs, blurred: self.blurred, ..Default::default() };
        }
        // The wallpaper's pane is kept even if no glass shows it: `shown` tells later what has changed.
        self.panes
            .retain(|w, _| *w == Whose::Wall || items.iter().any(|i| matches!(&i.what, What::Glass(o, _) if o == w)));
        self.panes.values_mut().for_each(|p| (p.fresh, p.unused) = (Region::default(), true));
        if !items.iter().any(|i| matches!(i.what, What::Glass(..))) {
            self.needs(None);
            return Ok(shapes(items));
        }
        let screen = px(0, 0, size.w, size.h);
        let far = reach(frost);
        let step = 2 << steps(frost);
        // `shapes` needs every glass to have a texture already: only then does it count as opaque.
        let blank = |i: &mut Item, t: &GlesTexture| {
            if let What::Glass(_, soft) = &mut i.what {
                *soft = Some((t.clone(), frost.look));
            }
        };
        if self.covered.is_none() {
            self.covered = Some(picture(r, (1, 1))?);
        }
        items.iter_mut().for_each(|i| blank(i, self.covered.as_ref().unwrap()));
        let shapes = shapes(items);
        let (shown, _) = look(items, &shapes, &screen.into());
        // From the top down: a glass is needed where it is visible, and where the blur of another
        // one above it shows it. A glass with only the wallpaper within reach uses the wallpaper's
        // pane.
        let mut needs: Vec<Region> = shown
            .into_iter()
            .zip(items.iter())
            .map(|(s, i)| if matches!(i.what, What::Glass(..)) { s.seen } else { Region::default() })
            .collect();
        let mut walls = Region::default();
        let mut own = vec![];
        for n in (0..items.len()).rev() {
            let What::Glass(whose, _) = &items[n].what else { continue };
            let need = std::mem::take(&mut needs[n]);
            if need.is_empty() {
                continue;
            }
            // 4 more, because `spread` is a little wider than what is needed
            let near = need.grown(far + 4, step, &screen);
            if n >= wall && (*whose == Whose::Wall || shapes[wall..n].iter().all(|b| near.and(&b.covers).is_empty())) {
                walls.add_all(&need);
                continue;
            }
            let wide = need.grown(far + AHEAD + step, step, &screen);
            let below = look(&items[..n], &shapes[..n], &wide);
            for (s, need) in below
                .0
                .iter()
                .zip(&mut needs)
                .zip(items.iter())
                .filter(|(_, i)| matches!(i.what, What::Glass(..)))
                .map(|(p, _)| p)
            {
                need.add_all(&s.seen);
            }
            own.push((n, whose.clone(), need, near, wide, below));
        }
        own.reverse();
        self.panes.retain(|w, _| *w == Whose::Wall || own.iter().any(|(_, o, ..)| o == w));
        if walls.is_empty() && own.is_empty() {
            self.needs(None);
            return Ok(shapes);
        }
        self.pair(r, 0)?;
        let soft = self.pairs[0].soft.clone();
        items.iter_mut().for_each(|i| blank(i, &soft));
        let mut jobs = vec![];
        if !walls.is_empty() {
            let mut wide = walls.grown(far + AHEAD + step, step, &screen);
            // The wallpaper rarely changes, so everything drawn of it is kept.
            if let Some(p) = self.panes.get(&Whose::Wall) {
                wide.add_all(&p.from);
            }
            wide.at_most(6);
            let below = look(&items[..wall], &shapes[..wall], &wide);
            jobs.extend(self.pane(&Whose::Wall, 0, &items[..wall], below, &wide, &walls, None));
        }
        // First decide who shares a pair: none may rely on pixels that another one overwrites.
        let mut taken: Vec<(usize, Region)> = vec![];
        for (_, whose, _, near, ..) in &own {
            let free = |p: &usize| !taken.iter().any(|(q, a)| q == p && !a.and(near).is_empty());
            let had = self.panes.get(whose).map(|p| p.pair).filter(free);
            let pair = had.or_else(|| (1..).find(free)).unwrap();
            self.pair(r, pair)?;
            taken.push((pair, near.clone()));
        }
        for (m, (n, whose, need, _, wide, below)) in own.into_iter().enumerate() {
            let pair = taken[m].0;
            let mut others: Option<Region> = None;
            for (_, (_, near)) in taken.iter().enumerate().filter(|(o, (q, _))| *o != m && *q == pair) {
                others.get_or_insert_default().add_all(near);
            }
            jobs.extend(self.pane(&whose, pair, &items[..n], below, &wide, &need, others));
            let soft = self.pairs[pair].soft.clone();
            blank(&mut items[n], &soft);
        }
        self.needs(Some(taken.iter().map(|t| t.0).max().unwrap_or(0)));
        if jobs.is_empty() {
            return Ok(shapes);
        }
        if self.steps.is_empty() {
            for n in 1..=steps(frost) {
                self.steps.push(picture(r, (half(size.w, n + 1), half(size.h, n + 1)))?);
            }
        }
        // All jobs in one Smithay frame with the coordinates of the whole screen. A frame needs a
        // bound texture, which Smithay locks. It has to be one that no item shows: drawing a glass
        // that lies under another would otherwise deadlock.
        let full = Size::from((2 * soft.width() as i32, 2 * soft.height() as i32));
        let mut bound = self.steps[0].clone();
        let mut target = r.bind(&mut bound)?;
        let mut frame = r.render(&mut target, full, Transform::Normal)?;
        for j in &jobs {
            self.blurs += 1;
            self.blurred += Self::make(&mut frame, shaders, &self.pairs[j.pair], &self.steps, items, j, frost)?;
        }
        // `finish` would flush this part by itself, with its own fence. Instead it goes to the card
        // with the screen's frame, which comes next in the same context. The frame holds only
        // borrows, so forgetting it leaks nothing.
        std::mem::forget(frame);
        Ok(shapes)
    }

    /// This frame shows glass from the pairs up to `most`, or none.
    fn needs(&mut self, most: Option<usize>) {
        let since = |yes: bool, was: Option<Instant>| yes.then(|| was.unwrap_or_else(Instant::now));
        self.spare = since(self.pairs.len() > most.unwrap_or(0) + 1, self.spare);
        self.unseen = since(most.is_none() && !self.pairs.is_empty(), self.unseen);
    }

    /// Frees textures that have not been needed for a while. True if `fill` has to run again before
    /// anything of this is shown.
    pub fn rest(&mut self) -> bool {
        let over = |t: Option<Instant>| t.is_some_and(|t| t.elapsed() >= KEPT);
        if over(self.unseen) {
            *self = Glass { blurs: self.blurs, blurred: self.blurred, ..Default::default() };
            return true;
        }
        if over(self.spare) {
            let used = self.panes.values().map(|p| p.pair).max().unwrap_or(0);
            self.pairs.truncate(used + 1);
            self.spare = None;
        }
        false
    }

    /// Updates a pane and returns what has to be drawn for it. `shown` and `bare` are the result of
    /// `look` through `wide`; `others` is the area used by those that share the pair.
    #[allow(clippy::too_many_arguments)]
    fn pane(
        &mut self,
        whose: &Whose,
        pair: usize,
        below: &[Item],
        (mut shown, bare): (Vec<Shown>, Region),
        wide: &Region,
        need: &Region,
        others: Option<Region>,
    ) -> Option<Job> {
        let frost = self.frost.unwrap_or_default();
        let (far, step, screen) = (reach(frost), 2 << steps(frost), px(0, 0, self.size.w, self.size.h));
        // by now every glass below has its texture
        shown.iter_mut().zip(below).for_each(|(s, i)| s.filled(i));
        let (mut from, mut ready, mut want) = (Region::default(), Region::default(), need.clone());
        if let Some(old) = self.panes.remove(whose).filter(|p| p.pair == pair) {
            let new = differ(&old.shown, &shown, below, 8, |i| self.fresh(i));
            if new.is_empty() && others.is_none() && !need.without(&old.ready).is_empty() {
                want = need.grown(AHEAD, step, &screen);
            }
            (from, ready) = (old.from.and(wide), old.ready.and(wide));
            // in steps of 2, because the textures have half the size
            from.take_all(&new.grown(0, 2, &anywhere()));
            ready.take_all(&new.grown(far, 2, &anywhere()));
            if let Some(o) = &others {
                from.take_all(o);
                ready.take_all(o);
            }
        }
        let fresh = want.without(&ready);
        let mut spread = fresh.grown(2, 2, &anywhere());
        // Each rectangle is drawn with a wide rim, so fewer are cheaper, as long as they stay clear
        // of the others' area and within `wide`.
        let mut few = spread.clone();
        few.at_most(2);
        if few.grown(far, step, &screen).without(wide).is_empty()
            && others.as_ref().is_none_or(|o| o.and(&few).is_empty())
        {
            spread = few;
        }
        let mut stale = spread.grown(far, step, &screen).without(&from);
        if others.is_none() {
            stale.at_most(12);
        }
        let stale = stale.and(wide);
        let paint: Vec<(usize, Region)> =
            shown.iter().enumerate().map(|(n, s)| (n, s.seen.and(&stale))).filter(|(_, r)| !r.is_empty()).collect();
        let clear = bare.and(&stale);
        from.add_all(&stale);
        from.largest(12);
        ready.add_all(&fresh);
        ready.largest(12);
        self.panes.insert(whose.clone(), Pane { pair, from, shown, ready, fresh, unused: false });
        (!spread.is_empty()).then_some(Job { pair, paint, clear, spread })
    }

    fn make(
        frame: &mut GlesFrame<'_, '_>,
        shaders: &Shaders,
        pair: &Pair,
        steps: &[GlesTexture],
        items: &[Item],
        job: &Job,
        frost: Frost,
    ) -> Result<u64, GlesError> {
        frame.with_context(|gl| shaders.spread.draw_onto(gl, &pair.sharp))?;
        frame.clear([0.0, 0.0, 0.0, 1.0].into(), job.clear.rects())?;
        let mut cost = job.clear.space() / 4;
        for (n, part) in &job.paint {
            items[*n].paint(frame, part.rects())?;
            cost += part.space() / 4;
        }
        for part in job.spread.rects() {
            cost += frame.with_context(|gl| shaders.spread.run(gl, &pair.sharp, steps, &pair.soft, part, frost))?;
        }
        Ok(cost)
    }

    /// Everything that is visible through a glass.
    pub fn shows(&self) -> impl Iterator<Item = &Shown> {
        self.panes.values().filter(|p| !p.unused).flat_map(|p| &p.shown)
    }

    /// Where the blur behind this glass changed in this frame.
    pub fn fresh(&self, i: &Item) -> Region {
        let What::Glass(whose, _) = &i.what else { return Region::default() };
        self.panes.get(whose).or_else(|| self.panes.get(&Whose::Wall)).map(|p| p.fresh.clone()).unwrap_or_default()
    }

    /// For MINATO_SAME: blurs all of `below` from scratch.
    pub fn afresh(
        r: &mut GlesRenderer,
        shaders: &Shaders,
        below: &[Item],
        size: Size<i32, Physical>,
        frost: Frost,
    ) -> Result<GlesTexture, GlesError> {
        let mut g = Glass { size, frost: Some(frost), ..Default::default() };
        g.pair(r, 0)?;
        for n in 1..=steps(frost) {
            g.steps.push(picture(r, (half(size.w, n + 1), half(size.h, n + 1)))?);
        }
        let soft = g.pairs[0].soft.clone();
        let full = Size::from((2 * soft.width() as i32, 2 * soft.height() as i32));
        let mut bound = g.steps[0].clone();
        let all = Region::from(px(0, 0, full.w, full.h));
        let job = Job {
            pair: 0,
            paint: below.iter().enumerate().map(|(n, i)| (n, i.covers())).collect(),
            clear: all.clone(),
            spread: all,
        };
        let mut target = r.bind(&mut bound)?;
        let mut frame = r.render(&mut target, full, Transform::Normal)?;
        Self::make(&mut frame, shaders, &g.pairs[0], &g.steps, below, &job, frost)?;
        let _ = frame.finish()?.wait();
        drop(target);
        Ok(soft)
    }
}

#[test]
fn ten_blur_steps_stay_small() {
    let most = Frost { passes: usize::MAX, radius: u32::MAX as f32, ..Frost::default() };
    for n in 1..=10 {
        assert_eq!(steps(Frost { passes: n, ..most }), n);
    }
    assert_eq!(steps(most), 10);
    assert_eq!(reach(most), reach(Frost { passes: 10, radius: 20.0, ..most }));
    assert!(reach(most) < 50_000);
    let pixels: i32 = (1..=steps(most)).map(|n| half(3840, n + 1) * half(2160, n + 1)).sum();
    assert!(pixels < 3840 * 2160 / 10);
    assert_eq!(half(1, 11), 1);
}
