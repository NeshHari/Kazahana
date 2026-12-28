//! The GL context, and a new one when it is lost: if the graphics card hangs, its driver resets
//! it, and all textures are gone.

use crate::head::Back;
use crate::paint::Shaders;
use crate::{Minato, Screens};
use smithay::backend::egl::{
    self, EGLContext, EGLDisplay,
    context::{GlAttributes, PixelFormatRequirements},
    ffi,
    native::EGLNativeDisplay,
};
use smithay::backend::renderer::gles::{Capability, GlesRenderer, ffi as gles};
use std::ffi::CStr;
use std::rc::Rc;
use std::time::{Duration, Instant};

type Fails = Box<dyn std::error::Error>;
type AskReset = unsafe extern "system" fn() -> u32;

pub struct Gpu {
    pub renderer: GlesRenderer,
    pub shaders: Rc<Shaders>,
    /// NVIDIA's own driver, which keeps something for every picture until `let_go`.
    pub keeps: bool,
    /// Mesa draws with the processor, as in a virtual machine without 3D.
    pub soft: bool,
    /// glGetGraphicsResetStatus, if the driver has it.
    reset: Option<AskReset>,
    /// Kept alive because the renderer's context belongs to it.
    _display: EGLDisplay,
}

/// A context that reports when it was lost. After a reset an ordinary one may end the process or
/// draw nothing any more. `None` if the driver lacks the extension.
fn watchful(display: &EGLDisplay) -> Option<EGLContext> {
    if !display.extensions().iter().any(|e| e == "EGL_EXT_create_context_robustness") {
        return None;
    }
    let wish = GlAttributes { version: (3, 0), profile: None, debug: false, vsync: false };
    let (_, config) = display.choose_config(wish, PixelFormatRequirements::_8_bit()).ok()?;
    let handle = **display.get_display_handle();
    let asks = [
        ffi::egl::CONTEXT_MAJOR_VERSION as i32,
        3,
        ffi::egl::CONTEXT_OPENGL_RESET_NOTIFICATION_STRATEGY_EXT as i32,
        ffi::egl::LOSE_CONTEXT_ON_RESET_EXT as i32,
        ffi::egl::NONE as i32,
    ];
    // SAFETY: the display is open, the config is from it, and the attribute list ends with NONE.
    unsafe {
        let context = ffi::egl::CreateContext(handle, config, ffi::egl::NO_CONTEXT, asks.as_ptr());
        if context.is_null() {
            return None;
        }
        EGLContext::from_raw(handle, config, context).ok().map(EGLContext::alone)
    }
}

/// Opens the display, the context, the renderer and the shaders.
pub fn open<N: EGLNativeDisplay + 'static>(native: N) -> Result<Gpu, Fails> {
    // SAFETY: the only use of this display and context, on this thread.
    unsafe {
        let display = EGLDisplay::new(native)?;
        let (context, watched) = match watchful(&display) {
            Some(c) => (c, true),
            None => (EGLContext::new(&display)?, false),
        };
        // Smithay's fences between uses of a texture only matter with several contexts. There is
        // one here, and each fence would flush the GL commands.
        let can: Vec<_> =
            GlesRenderer::supported_capabilities(&context)?.into_iter().filter(|c| *c != Capability::Fencing).collect();
        let mut renderer = GlesRenderer::with_capabilities(context, can)?;
        let shaders = Rc::new(Shaders::new(&mut renderer)?);
        let ask = ["glGetGraphicsResetStatusEXT", "glGetGraphicsResetStatusKHR", "glGetGraphicsResetStatus"]
            .iter()
            .map(|n| egl::get_proc_address(n))
            .find(|p| !p.is_null());
        let reset = ask.filter(|_| watched).map(|p| std::mem::transmute::<*const std::ffi::c_void, AskReset>(p));
        let (keeps, soft) = renderer.with_context(|gl| {
            let begins = |what, with: &[&[u8]]| {
                let said = gl.GetString(what);
                !said.is_null() && with.iter().any(|w| CStr::from_ptr(said.cast()).to_bytes().starts_with(w))
            };
            (begins(gles::VENDOR, &[b"NVIDIA"]), begins(gles::RENDERER, &[b"llvmpipe", b"softpipe"]))
        })?;
        Ok(Gpu { renderer, shaders, keeps, soft, reset, _display: display })
    }
}

impl Gpu {
    /// NVIDIA's driver keeps some 17 bytes for each time the card has run out of work, so for nearly
    /// every picture, and gives them back only when the thread lets go of EGL. That takes 36 ms.
    /// Everything on the card stays, for it belongs to the context.
    pub fn let_go(&mut self) {
        if self.renderer.egl_context().unbind().is_ok() {
            // SAFETY: nothing is being drawn, and the context is no longer current.
            unsafe { ffi::egl::ReleaseThread() };
        }
        // Taken again at once, so that the next picture need not wait for it.
        let _ = self.renderer.with_context(|_| ());
    }

    /// Whether the context was lost since the last call.
    pub fn lost(&mut self) -> bool {
        let Some(ask) = self.reset else { return false };
        // SAFETY: the context is current, and the function is the driver's own.
        self.renderer.with_context(|_| unsafe { ask() }).map_or(true, |status| status != 0)
    }
}

impl Minato {
    /// Replaces a lost context. Client buffers are imported again and blurs drawn again. What only
    /// existed as a texture, such as the last frame of a closed window, does not come back. The
    /// session stays locked if it was, since nothing here is presented on a screen.
    pub fn renew_gpu(&mut self) {
        self.gpu = None;
        self.gpu_tried = Some(Instant::now());
        let new = if crate::faults::hit(&mut self.faults.no_gpu) {
            Err("made to fail".into())
        } else {
            match &self.screens {
                Screens::Headless => crate::headless::open(),
                Screens::Window(w) => w.open_gpu(),
                Screens::Drm(c) => c.open_gpu(),
            }
        };
        match new {
            Ok(g) => self.gpu = Some(g),
            Err(e) => return eprintln!("minato: no new graphics context yet: {e}"),
        }
        self.gpu_tried = None;
        for w in &mut self.river.wins {
            w.last.clear();
            w.motion.old.clear();
            w.held = false;
        }
        self.river.ghosts.clear();
        self.arrows.forget();
        self.pointer_pictures.clear();
        self.lose_pictures();
        let mut heads = std::mem::take(&mut self.heads);
        for h in heads.iter_mut().chain(&mut self.spare) {
            h.scene = Default::default();
        }
        for h in &mut heads {
            match &mut h.back {
                Back::Headless(p) => p.forget(),
                Back::Drm(d) => d.again(),
                Back::None => continue,
            }
            h.pace.give_up();
            if matches!(h.back, Back::Headless(_)) {
                self.fit(h);
            }
        }
        self.heads = heads;
        println!("minato: the graphics were lost and are there again");
        self.redraw();
    }

    /// While there is no context, tries every half second to get one.
    pub fn look_after_gpu(&mut self) {
        if self.gpu.is_none() && self.gpu_tried.is_some_and(|t| t.elapsed() > Duration::from_millis(500)) {
            self.renew_gpu();
        }
    }
}
