//! Gives memory that is no longer needed back, and says how much is used for what.

use crate::Minato;
use crate::paint::{Item, What};
use smithay::backend::renderer::{
    Renderer, Texture,
    element::surface::WaylandSurfaceTexture,
    gles::{GlesTexture, ffi},
    utils::with_renderer_surface_state,
};
use smithay::wayland::compositor::with_states;
use std::collections::HashSet;
use wayland_server::protocol::wl_surface::WlSurface;

/// Buffers are large and come and go. Once glibc has seen a few of them it puts them on the heap,
/// between small blocks, where freed memory stays with Minato for good: 80 MB after a few hundred
/// windows. A fixed threshold keeps it from doing so.
pub fn give_back() {
    // SAFETY: only sets numbers, before there are threads.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 256 << 10);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 1 << 20);
    }
}

/// When memory runs out the kernel kills a process, by its size and by this score, and tells nobody.
/// The programs Minato starts, and all that those start, are to go before Minato does: one program is
/// lost then, not all of them. Without special rights a process may only raise a score, and only that
/// of its own user's processes.
pub fn goes_first(program: &std::process::Child) {
    let of = |who: &str| format!("/proc/{who}/oom_score_adj");
    let ours = std::fs::read_to_string(of("self")).ok().and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(0);
    if let Err(e) = std::fs::write(of(&program.id().to_string()), (ours + 200).min(1000).to_string()) {
        eprintln!("minato: if memory runs out, the kernel may kill Minato before its programs: {e}");
    }
}

impl Minato {
    /// Once a second: gives back what was kept in case it is needed again soon, and was not.
    pub fn tidy(&mut self) {
        self.heads.iter_mut().for_each(|h| h.scene.rest());
        let nobody = self.nobody_is_there();
        let Some(mut gpu) = self.gpu.take() else { return };
        if self.yutori.short() {
            for w in self.river.wins.iter().filter(|w| w.unseen()) {
                for s in crate::capture::whole_tree(w.top.wl_surface()) {
                    with_states(&s, |s| gpu.renderer.forget_surface(s));
                }
            }
        }
        // The renderer deletes what was dropped only when it draws, and nothing may be drawn for hours.
        // If this fails, so does the next frame, which says why.
        let _ = gpu.renderer.cleanup_texture_cache();
        if nobody && gpu.keeps {
            gpu.let_go();
        }
        self.gpu = Some(gpu);
    }
}

/// The textures on the graphics card, by what they are kept for. Each counts once, for the first that names it.
#[derive(Default)]
pub struct Kept {
    seen: HashSet<u32>,
    parts: Vec<(&'static str, usize, u64)>,
}

impl Kept {
    pub fn add(&mut self, what: &'static str, t: &GlesTexture) {
        if self.seen.insert(t.tex_id()) {
            let n = self.parts.iter().position(|p| p.0 == what).unwrap_or_else(|| {
                self.parts.push((what, 0, 0));
                self.parts.len() - 1
            });
            self.parts[n].1 += 1;
            self.parts[n].2 += t.width() as u64 * t.height() as u64 * 4;
        }
    }
    pub fn items<'a>(&mut self, what: &'static str, items: impl IntoIterator<Item = &'a Item>) {
        for i in items {
            match &i.what {
                What::Surface(s, _) => {
                    if let WaylandSurfaceTexture::Texture(t) = s.texture() {
                        self.add(what, t)
                    }
                }
                What::Picture { tex, .. } | What::Glass(_, Some((tex, _))) => self.add(what, tex),
                _ => {}
            }
        }
    }
}

/// `pictures 7, 12345 KB (windows 2 8000, blur 5 4345), 9 there`: what is known of them, and how many
/// the driver has. It has more for a moment, until the renderer has put away what nobody uses.
fn pictures(q: &mut Minato) -> String {
    let mut k = Kept::default();
    let Some(mut gpu) = q.gpu.take() else { return "no pictures".into() };
    let id = gpu.renderer.context_id();
    let mut of = |what: &'static str, s: &WlSurface| {
        for s in crate::capture::whole_tree(s) {
            with_renderer_surface_state(&s, |s| s.texture(id.clone()).into_iter().for_each(|t| k.add(what, t)));
        }
    };
    for w in &q.river.wins {
        of(if w.visible() { "windows" } else { "hidden" }, w.top.wl_surface());
    }
    q.river.shells.iter().for_each(|s| of("bars", &s.surface));
    for h in &q.heads {
        smithay::desktop::layer_map_for_output(&h.output).layers().for_each(|l| of("layers", l.wl_surface()));
    }
    for w in &q.river.wins {
        k.items("last", w.last.iter().chain(&w.motion.old));
    }
    q.river.ghosts.iter().for_each(|g| k.items("closed", &g.items));
    q.river.shells.iter().for_each(|s| k.items("last", &s.last));
    for h in q.heads.iter().chain(&q.spare) {
        h.scene.kept(&mut k);
        if let crate::head::Back::Headless(p) = &h.back {
            k.add("screens", &p.texture);
        }
    }
    q.arrows.kept(&mut k);
    q.shots.kept(&mut k);
    let there = gpu
        .renderer
        .with_context(|gl| {
            // SAFETY: only asks, in the renderer's own context.
            (1..=8192).filter(|n| unsafe { gl.IsTexture(*n) } == ffi::TRUE).count()
        })
        .unwrap_or(0);
    q.gpu = Some(gpu);
    let list: Vec<String> = k.parts.iter().map(|(what, n, bytes)| format!("{what} {n} {}", bytes / 1024)).collect();
    format!(
        "pictures {}, {} KB ({}), {there} there",
        k.seen.len(),
        k.parts.iter().map(|p| p.2).sum::<u64>() / 1024,
        list.join(", ")
    )
}

/// For `kill -USR1`: glibc's own numbers, and the lengths of Minato's lists, which must not grow
/// while nothing is open.
pub fn said(q: &mut Minato) -> String {
    let pictures = pictures(q);
    // SAFETY: only reads the numbers.
    let m = unsafe { libc::mallinfo2() };
    let popups: usize = q
        .river
        .wins
        .iter()
        .map(|w| smithay::desktop::PopupManager::popups_for_surface(w.top.wl_surface()).count())
        .sum();
    format!(
        "memory: {} KB used, {} KB in large pieces, {} KB free but kept | windows {} going {} shells {} order {} popups {popups} screens {}+{} | {pictures}",
        m.uordblks / 1024,
        m.hblkhd / 1024,
        m.fordblks / 1024,
        q.river.wins.len(),
        q.river.ghosts.len(),
        q.river.shells.len(),
        q.river.order.len(),
        q.heads.len(),
        q.spare.len(),
    )
}
