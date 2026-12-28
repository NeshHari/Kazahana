//! Minato's own protocol, minato_looks_v1: corners, blur, shadows, colours and movement of windows, menus and the
//! desktop's own surfaces. What an object has set goes when the object does.

use super::units::{colour, pull, seconds, share, short, spot, whole_share};
use crate::Minato;
use crate::paint::Frost;
use crate::proto::looks::{
    minato_looks_v1::{self, MinatoLooksV1},
    minato_shell_look_v1::{self, MinatoShellLookV1},
    minato_window_look_v1::{self, MinatoWindowLookV1, Way},
};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, backend::ClientId};

#[derive(Default, Clone, Debug)]
pub struct LayerLook {
    /// The objects that set its corners, blur, shadow and fading. A setting goes when its object does.
    by: [Option<MinatoLooksV1>; 4],
    pub radius: f64,
    pub blur: f32,
    pub shadow: f64,
    pub shadow_at: (f64, f64),
    pub shadow_color: [f32; 4],
    pub fade: f64,
}

impl LayerLook {
    /// Resets what this object had set. False if nothing is left.
    fn without(&mut self, gone: &MinatoLooksV1) -> bool {
        let plain = LayerLook::default();
        let [corners, blur, shadow, fade] = &mut self.by;
        if released(corners, gone) {
            self.radius = plain.radius;
        }
        if released(blur, gone) {
            self.blur = plain.blur;
        }
        if released(shadow, gone) {
            (self.shadow, self.shadow_at, self.shadow_color) = (plain.shadow, plain.shadow_at, plain.shadow_color);
        }
        if released(fade, gone) {
            self.fade = plain.fade;
        }
        self.by.iter().any(Option::is_some)
    }
}

fn released<T: PartialEq>(owner: &mut Option<T>, gone: &T) -> bool {
    owner.take_if(|who| &*who == gone).is_some()
}
global!(MinatoLooksV1, |q, obj, _c| {
    if let Some(a) = q.caret() {
        obj.caret(a.loc.x, a.loc.y, a.size.w, a.size.h);
    }
    q.river.looks.push(obj);
});

impl Dispatch<MinatoLooksV1, ()> for Minato {
    /// Any client may ask. Only the window manager can change how windows look, and the rest harms nobody.
    fn request(
        q: &mut Self,
        who: &Client,
        obj: &MinatoLooksV1,
        req: minato_looks_v1::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        use minato_looks_v1::Request::*;
        match req {
            WindowLook { id, window } => {
                init.init(id, window.data::<u64>().copied().unwrap_or(0));
            }
            ShellLook { id, name } => {
                init.init(id, ShellName { name, by: obj.clone() });
            }
            DrawBlur { width, passes, grain, brightness, contrast, saturation } => {
                q.river.frost_by = Some(obj.clone());
                q.river.frost = Frost {
                    passes: passes.clamp(1, 10) as usize,
                    radius: width.clamp(1, 20) as f32,
                    look: [share(brightness), share(contrast), share(saturation), share(grain)],
                };
                q.redraw();
            }
            Menus { blur, corner } => {
                q.river.popup_by = Some(obj.clone());
                q.river.popup_blur = (whole_share(blur), short(corner));
            }
            BarAt { top, left } => {
                q.river.strip_by = Some(obj.clone());
                q.river.strip = (short(top), short(left));
            }
            SpringSurface { surface, stiffness, damping } => {
                if let Some(s) = surface.data::<u64>().and_then(|id| q.river.shells.iter_mut().find(|s| s.id == *id)) {
                    s.pull = pull(stiffness, damping);
                    if s.pull.stiffness > 0.0 {
                        s.fades = s.pull;
                    }
                }
            }
            HoldKeys { name }
                if q.river.manager.as_ref().and_then(|m| m.client()).is_some_and(|m| m.id() == who.id()) =>
            {
                q.hold_keys(name);
            }
            _ => {}
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &MinatoLooksV1, _: &()) {
        let r = &mut q.river;
        r.looks.retain(|f| f != obj);
        r.layer_looks.retain(|_, l| l.without(obj));
        if released(&mut r.popup_by, obj) {
            r.popup_blur = (0.0, 0.0);
        }
        if released(&mut r.strip_by, obj) {
            r.strip = (0.0, 0.0);
        }
        if released(&mut r.frost_by, obj) {
            r.frost = Frost::default();
        }
        q.redraw();
    }
}

/// The layer surfaces a minato_shell_look_v1 is for, by namespace, and the object it was made from.
pub struct ShellName {
    name: String,
    by: MinatoLooksV1,
}

impl Dispatch<MinatoShellLookV1, ShellName> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        _: &MinatoShellLookV1,
        req: minato_shell_look_v1::Request,
        of: &ShellName,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use minato_shell_look_v1::Request::*;
        let all = &mut q.river.layer_looks;
        let known = all.contains_key(&of.name) || all.len() < 1000;
        if matches!(req, Destroy) || !known || !q.river.looks.contains(&of.by) {
            return;
        }
        let l = all.entry(of.name.clone()).or_default();
        let set = match req {
            Corners { radius } => {
                l.radius = short(radius);
                0
            }
            Blur { amount } => {
                l.blur = whole_share(amount);
                1
            }
            Shadow { spread, x, y, colour: rgb, opacity } => {
                l.shadow = short(spread);
                l.shadow_at = spot(x, y).to_f64().into();
                l.shadow_color = colour(rgb, whole_share(opacity));
                2
            }
            Fade { time } => {
                l.fade = seconds(time);
                3
            }
            _ => return,
        };
        l.by[set] = Some(of.by.clone());
        q.redraw();
    }
}

impl Dispatch<MinatoWindowLookV1, u64> for Minato {
    /// Collected in the window's `next` until the render sequence finishes.
    fn request(
        q: &mut Self,
        _: &Client,
        _: &MinatoWindowLookV1,
        req: minato_window_look_v1::Request,
        window: &u64,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use minato_window_look_v1::Request::*;
        let Some(l) = q.river.win_mut(*window).map(|w| &mut w.next) else { return };
        let way = |w: wayland_server::WEnum<Way>| w.into_result().unwrap_or(Way::None) as u32;
        match req {
            Content { opacity, darkness } => (l.opacity, l.dim) = (whole_share(opacity), whole_share(darkness)),
            Corners { radius } => l.radius = short(radius),
            Blur { amount } => l.blur = whole_share(amount),
            Shadow { spread, x, y, colour: rgb, opacity } => {
                l.shadow = short(spread);
                l.shadow_at = spot(x, y).to_f64().into();
                l.shadow_color = colour(rgb, whole_share(opacity));
            }
            BorderColours { from, to } => l.border_runs = Some([colour(from, 1.0), colour(to, 1.0)]),
            BorderPlain => l.border_runs = None,
            Spring { stiffness, damping } => l.pull = pull(stiffness, damping),
            ComeAndGo { comes, goes, small } => {
                (l.show, l.hide) = (way(comes), way(goes));
                l.zoom = (small > 0).then(|| whole_share(small) as f64);
            }
            Closing { time, shrink_to } => {
                (l.close_fade, l.close_scale) = (seconds(time), whole_share(shrink_to) as f64)
            }
            ResizeFade { time } => l.resize_fade = seconds(time),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::windows::kind;
    use super::*;

    #[test]
    fn only_the_last_writer_can_clear_a_setting() {
        let (mut effects, mut fade) = (Some(1), Some(2));
        assert!(released(&mut effects, &1));
        assert!(!released(&mut fade, &1));
        assert_eq!((effects, fade), (None, Some(2)));
        assert!(released(&mut fade, &2));
    }

    #[test]
    fn the_ways_are_the_kinds() {
        assert_eq!(
            [Way::None, Way::Grow, Way::Bar, Way::Below, Way::Above].map(|w| w as u32),
            [0, kind::ZOOM, kind::UNROLL, kind::BELOW, kind::ABOVE]
        );
    }
}
