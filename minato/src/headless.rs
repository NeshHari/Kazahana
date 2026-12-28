//! Outputs without a screen: frames are drawn into textures at 60 Hz. The window backend draws
//! like this too, and window.rs sends the frames to the host.

use crate::head::{Back, Head};
use crate::pace::{Plan, Sent, Spent};
use crate::{Gpu, Minato, Screens};
use smithay::backend::{
    allocator::Fourcc,
    egl::native::EGLSurfacelessDisplay,
    renderer::{Bind, Offscreen, damage::OutputDamageTracker, gles::GlesTexture},
};
use smithay::utils::{Physical, Rectangle, Size, Transform};
use std::time::{Duration, Instant};

type Fails = Box<dyn std::error::Error>;

pub struct Picture {
    pub texture: GlesTexture,
    pub size: Size<i32, Physical>,
    damage: OutputDamageTracker,
    fresh: bool,
}

impl Picture {
    /// The GL context is lost and its texture with it: `fit` makes a new one.
    pub fn forget(&mut self) {
        self.size = (0, 0).into();
    }
}

pub fn open() -> Result<Gpu, Fails> {
    crate::gpu::open(EGLSurfacelessDisplay)
}

pub fn start(q: &mut Minato, asked: Vec<(Option<Size<i32, Physical>>, f64)>) -> Result<(), Fails> {
    q.gpu = Some(open()?);
    for a in asked {
        plug(q, a, None);
    }
    Ok(())
}

/// Adds an output.
pub fn plug(q: &mut Minato, (size, scale): (Option<Size<i32, Physical>>, f64), name: Option<&str>) {
    let id = q.next_head_id();
    let mode = crate::sixty(size.unwrap_or((2560, 1440).into()));
    let mut h = Head::new(
        id,
        &name.map_or(format!("HEADLESS-{id}"), Into::into),
        ("minato".into(), "no screen".into()),
        (0, 0),
        mode,
        scale,
    );
    if q.fit(&mut h) {
        q.add_head(h);
        q.lid_settles();
    }
}

/// Gives the output a texture of its size, unless it has one.
pub fn fit(q: &mut Minato, h: &mut Head) -> Result<(), Fails> {
    let size = h.output.current_mode().unwrap().size;
    if matches!(&h.back, Back::Headless(p) if p.size == size) {
        return Ok(());
    }
    let r = &mut q.gpu.as_mut().ok_or("there is no graphics context right now")?.renderer;
    let texture = r.create_buffer(Fourcc::Abgr8888, (size.w, size.h).into())?;
    let damage = OutputDamageTracker::from_output(&h.output);
    h.back = Back::Headless(Picture { texture, size, damage, fresh: true });
    Ok(())
}

/// Headless outputs have vblanks too, from a timer. A frame drawn in time counts as shown at
/// the next one.
pub fn draw_if_due(q: &mut Minato) {
    for n in 0..q.heads.len() {
        if !matches!(q.heads[n].back, Back::Headless(_)) || q.gpu.is_none() {
            continue;
        }
        if let Some(plan) = q.due(n) {
            draw(q, n, plan);
        }
    }
}

fn draw(q: &mut Minato, n: usize, plan: Plan) {
    let Plan { begin, aim, sure } = plan;
    let begun = q.now();
    let (id, refresh) = (q.heads[n].id, q.heads[n].refresh());
    let Some(mut gpu) = q.gpu.take() else { return };
    let Back::Headless(mut p) = std::mem::replace(&mut q.heads[n].back, Back::None) else { return };
    q.heads[n].pace.wanted = false;
    let was = q.moving;
    q.advance(n, aim, refresh);
    let busy = was || q.moving;
    let began = Instant::now();
    let items = q.compose(n, &mut gpu.renderer, &gpu.shaders);
    let faults = &mut q.faults;
    let drawn = (|| -> Result<_, Fails> {
        faults.drawing()?;
        let mut target = gpu.renderer.bind(&mut p.texture)?;
        let age = if std::mem::take(&mut p.fresh) { 0 } else { 1 };
        let done = p.damage.render_output(&mut gpu.renderer, &mut target, age, &items, [0.0, 0.0, 0.0, 1.0])?;
        let drawn = done.damage.cloned();
        // wait, so that the measured time includes the graphics card's work
        let _ = done.sync.wait();
        Ok((drawn, done.states))
    })();
    let lost = std::mem::take(&mut faults.gpu) || gpu.lost();
    let drawn = if lost { Err("the graphics were lost".into()) } else { drawn };
    // a frame that failed may be half drawn, so the next one is drawn whole
    p.fresh |= drawn.is_err();
    let h = &mut q.heads[n];
    h.back = Back::Headless(p);
    let (veiled, size) = (h.veiled, h.output.current_mode().unwrap().size);
    let answers = h.pace.answers.take();
    if let Ok((_, states)) = &drawn {
        h.pace.shows(states);
        h.pace.shows_too(items.iter().flat_map(|i| i.surfaces()));
        q.answer_shots(n, &mut gpu.renderer, &items);
    }
    q.gpu = Some(gpu);
    let window = matches!(q.screens, Screens::Window(_));
    match drawn {
        Ok((Some(changed), _)) => {
            let told = q.ask_when_seen(n);
            let now = q.now();
            let h = &mut q.heads[n];
            h.pace.drawn += changed.iter().map(|r| r.size.w as u64 * r.size.h as u64).sum::<u64>();
            let drawing = began.elapsed();
            h.pace.worked(drawing);
            let spent = Spent {
                kept: begun.saturating_sub(begin),
                taking_in: h.scene.taking_in,
                drawing,
                card: Some(Duration::ZERO),
            };
            h.pace.latch.took(busy, now.saturating_sub(begin), refresh);
            h.changes += 1;
            // shown at the first vblank after it was finished
            let mut at = aim;
            while at < now {
                at += refresh;
            }
            h.pace.on_way.push_back(Sent { aim, sure, busy, answers, veiled, told, since: now, begun, spent });
            if window {
                // the damage is in untransformed coordinates, so on a rotated output all of it counts as changed
                let turned = h.output.current_transform() != Transform::Normal;
                let changed = if turned { vec![Rectangle::from_size(size)] } else { changed };
                return crate::window::drawn(q, n, changed);
            }
            q.at(id, at, move |q, n| shown(q, n, at));
        }
        Ok((None, _)) => {
            if window {
                crate::window::drawn_the_same(q);
            }
            let veiled = veiled && !crate::window::is_behind(q);
            let told = q.ask_when_seen(n);
            q.nothing_new(n, aim, veiled, told, answers);
        }
        Err(e) => {
            eprintln!("minato: this frame failed: {e}");
            q.try_again(n, refresh);
            if lost {
                q.renew_gpu();
            }
        }
    }
}

fn shown(q: &mut Minato, n: usize, at: Duration) {
    let refresh = q.heads[n].refresh();
    // one frame per vblank: a second one waits for the next
    if q.heads[n].pace.latch.seen.is_some_and(|s| at < s + refresh / 2) {
        let id = q.heads[n].id;
        return q.at(id, at + refresh, move |q, n| shown(q, n, at + refresh));
    }
    let came = at.max(q.now());
    let h = &mut q.heads[n];
    let Some(s) = h.pace.on_way.pop_front() else { return };
    h.pace.arrived(&s, at, came, refresh);
    q.frame_over(n, s.veiled, s.told, None);
}
