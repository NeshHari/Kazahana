//! Night light: a program such as gammastep sets the gamma ramps of a screen.

pub use self::{control::ZwlrGammaControlV1, manager::ZwlrGammaControlManagerV1};
use crate::head::Back;
use crate::{Minato, Screens};
use smithay::output::Output;
use std::os::unix::fs::FileExt;
use wayland_protocols_wlr::gamma_control::v1::server::{
    zwlr_gamma_control_manager_v1 as manager, zwlr_gamma_control_v1 as control,
};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, backend::ClientId};

/// The ramps for red, green and blue, one after the other, each from dark to bright.
pub type Table = Vec<u16>;

/// Linear ramps, which change nothing.
fn plain(size: usize) -> Table {
    let one = (0..size).map(|n| (n * 0xffff / (size - 1).max(1)) as u16);
    one.clone().chain(one.clone()).chain(one).collect()
}

/// Reads ramps of exactly `size` steps each.
fn table_in(file: std::fs::File, size: usize) -> std::io::Result<Table> {
    let mut raw = vec![0u8; size * 6];
    // a read at an offset fails for a pipe, where a plain one could make Minato wait
    file.read_exact_at(&mut raw, 0)?;
    Ok(raw.chunks_exact(2).map(|b| u16::from_ne_bytes([b[0], b[1]])).collect())
}

impl Minato {
    /// How many steps each ramp of screen `n` has; 0 if it takes none.
    fn gamma_size(&self, n: usize) -> usize {
        match (&self.heads[n].back, &self.screens) {
            (Back::Headless(_), Screens::Headless) => 256,
            (Back::Drm(d), Screens::Drm(c)) => c.crtc_of(d).map_or(0, |i| i.gamma_length() as usize),
            _ => 0,
        }
    }

    /// Gives the screen its ramps, also after something else had the screen.
    pub fn gamma_again(&mut self, n: usize) -> bool {
        let size = self.gamma_size(n);
        if size == 0 {
            return false;
        }
        let h = &self.heads[n];
        let table = h.gamma.as_ref().filter(|t| t.len() == 3 * size).cloned().unwrap_or_else(|| plain(size));
        let (Back::Drm(d), Screens::Drm(c)) = (&h.back, &self.screens) else { return true };
        c.set_table(d, &table)
            .map_err(|e| eprintln!("minato: screen {} did not take its colours: {e}", h.output.name()))
            .is_ok()
    }

    /// Ends the control that a program has over the colours of this screen.
    pub fn gamma_over(&mut self, id: u32) {
        self.gammas.retain(|g| {
            let this = g.data::<Option<u32>>() == Some(&Some(id));
            if this && g.is_alive() {
                g.failed();
            }
            !this
        });
    }

    fn set_gamma(&mut self, id: u32, table: Option<Table>) -> bool {
        // A screen that is switched off has no colours to set.
        let Some(n) = self.heads.iter().position(|h| h.id == id) else { return false };
        self.heads[n].gamma = table;
        self.gamma_again(n)
    }
}

impl GlobalDispatch<ZwlrGammaControlManagerV1, ()> for Minato {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<ZwlrGammaControlManagerV1>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(new, ());
    }
    crate::not_for_the_boxed!(());
}
impl Dispatch<ZwlrGammaControlManagerV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        _: &ZwlrGammaControlManagerV1,
        req: manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let manager::Request::GetGammaControl { id, output } = req {
            let n = Output::from_resource(&output).and_then(|o| q.head_of_output(&o));
            let taken = |id: u32| q.gammas.iter().any(|g| g.data::<Option<u32>>() == Some(&Some(id)));
            // One program at a time controls a screen's colours.
            let free = n.map(|n| (q.heads[n].id, q.gamma_size(n))).filter(|(id, size)| *size > 1 && !taken(*id));
            let obj = init.init(id, free.map(|(id, _)| id));
            match free {
                Some((_, size)) => {
                    obj.gamma_size(size as u32);
                    q.gammas.push(obj);
                }
                None => obj.failed(),
            }
        }
    }
}
impl Dispatch<ZwlrGammaControlV1, Option<u32>> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &ZwlrGammaControlV1,
        req: control::Request,
        id: &Option<u32>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        // `destroyed` below deals with Destroy too.
        let control::Request::SetGamma { fd } = req else { return };
        let Some(id) = id.filter(|_| q.gammas.contains(obj)) else { return };
        let size = q.heads.iter().position(|h| h.id == id).map_or(0, |n| q.gamma_size(n));
        match table_in(fd.into(), size) {
            Ok(table) => {
                if !q.set_gamma(id, Some(table)) {
                    q.gamma_over(id);
                }
            }
            Err(_) => obj.post_error(control::Error::InvalidGamma, "this is not a table of that size"),
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &ZwlrGammaControlV1, id: &Option<u32>) {
        if let (Some(at), Some(id)) = (q.gammas.iter().position(|g| g == obj), id) {
            q.gammas.remove(at);
            q.set_gamma(*id, None);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_plain_table_goes_from_dark_to_bright() {
        let t = super::plain(256);
        assert_eq!((t.len(), t[0], t[255], t[256], t[767]), (768, 0, 0xffff, 0, 0xffff));
        assert!(t[..256].windows(2).all(|w| w[0] < w[1]));
    }
}
