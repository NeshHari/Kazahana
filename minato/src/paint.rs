//! The items a frame is made of, textures and shapes: how each is drawn, which pixels it
//! covers, and where it is opaque.

use crate::board::Board;
use crate::glass::Spread;
use crate::region::{Px, Region, both, px};
use smithay::backend::renderer::{
    Color32F, Frame, Texture,
    element::{
        Element, Id, Kind, RenderElement, UnderlyingStorage,
        memory::MemoryBuffer,
        surface::{WaylandSurfaceRenderElement, WaylandSurfaceTexture},
    },
    gles::{
        GlesError, GlesFrame, GlesPixelProgram, GlesRenderer, GlesTexProgram, GlesTexture, Uniform, UniformName,
        UniformType,
    },
    utils::{CommitCounter, DamageSet, OpaqueRegions},
};
use smithay::utils::{Buffer, Physical, Point, Rectangle, Scale, Size, Transform};
use std::rc::Rc;

pub type Box = Rectangle<f64, Physical>;

pub struct Shaders {
    /// Three texture programs: unchanged, clipped to a rounded box, and the blurred backdrop.
    plain: GlesTexProgram,
    content: GlesTexProgram,
    glass: GlesTexProgram,
    edge: GlesPixelProgram,
    pub spread: Spread,
}

impl Shaders {
    pub fn new(r: &mut GlesRenderer) -> Result<Self, GlesError> {
        use UniformType::*;
        let names = |list: &[(&'static str, UniformType)]| {
            list.iter().map(|(n, t)| UniformName::new(*n, *t)).collect::<Vec<_>>()
        };
        let place = [("origin", _2f), ("across", _2f), ("down", _2f), ("box", _4f), ("radius", _1f)];
        Ok(Shaders {
            plain: r.compile_custom_texture_shader(include_str!("../shaders/plain.frag"), &[])?,
            content: r.compile_custom_texture_shader(include_str!("../shaders/content.frag"), &names(&place))?,
            glass: r.compile_custom_texture_shader(
                include_str!("../shaders/glass.frag"),
                &names(&[&place[..], &[("look", _4f)]].concat()),
            )?,
            edge: r.compile_custom_pixel_shader(
                include_str!("../shaders/edge.frag"),
                &names(&[
                    ("color", _4f),
                    ("end", _4f),
                    ("outer", _4f),
                    ("outer_radius", _1f),
                    ("hole", _4f),
                    ("hole_radius", _1f),
                    ("soft", _1f),
                ]),
            )?,
            spread: r.with_context(Spread::new)??,
        })
    }
}

/// The blur settings. `look` is brightness, contrast, saturation and grain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frost {
    pub passes: usize,
    pub radius: f32,
    pub look: [f32; 4],
}

impl Default for Frost {
    fn default() -> Self {
        Frost { passes: 3, radius: 5.0, look: [0.9, 0.9, 1.1, 0.02] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub to: Box,
    pub radius: f64,
    /// Clips to this rectangle as well.
    pub only: Option<Px>,
}

impl Cut {
    pub fn new(to: Box, radius: f64) -> Self {
        Cut { to, radius, only: None }
    }
    /// Every pixel that the clipping leaves at least partly.
    fn touches(&self) -> Px {
        let (a, b) = (self.to.loc, self.to.loc + self.to.size);
        let all = px(a.x.floor() as i32, a.y.floor() as i32, b.x.ceil() as i32, b.y.ceil() as i32);
        self.only.map_or(all, |o| both(&all, &o).unwrap_or_default())
    }
    /// The pixels that the clipping leaves whole: all but a square at each corner and any partly
    /// covered edge. More than three rectangles would follow the corners more closely, but each
    /// one splits the regions below it further.
    pub fn leaves(&self) -> Region {
        let (a, b) = (self.to.loc, self.to.loc + self.to.size);
        let (l, t, r, d) = (a.x.ceil() as i32, a.y.ceil() as i32, b.x.floor() as i32, b.y.floor() as i32);
        let round = if self.radius > 0.0 { self.radius.ceil() as i32 + 1 } else { 0 };
        let mut out = Region::from(px(l, t + round, r, d - round));
        if round > 0 && d - t >= 2 * round {
            out.add(px(l + round, t, r - round, t + round));
            out.add(px(l + round, d - round, r - round, d));
        }
        match self.only {
            Some(o) => out.within(&o),
            None => out,
        }
    }
}

pub type Surface = WaylandSurfaceRenderElement<GlesRenderer>;

#[derive(Clone)]
pub enum What {
    /// A client's surface, or its last buffer after it is gone, and the scale it was made for.
    Surface(Rc<Surface>, f64),
    /// A texture of our own, drawn at its own size.
    Picture {
        tex: GlesTexture,
        memory: Rc<MemoryBuffer>,
    },
    /// The blurred backdrop. `None` until `Glass::fill` gives it a texture.
    Glass(crate::glass::Whose, Option<(GlesTexture, [f32; 4])>),
    /// A border or a shadow: `outer` without `hole`, both in screen pixels, with a gradient from `color` to `end`.
    Edge {
        color: [f32; 4],
        end: [f32; 4],
        outer: Box,
        outer_radius: f64,
        hole: Box,
        hole_radius: f64,
        soft: f64,
    },
    Flat([f32; 4]),
    /// All the items of a screen in one.
    Board(Rc<Board>),
}

#[derive(Clone)]
pub struct Item {
    pub id: Id,
    /// Tells apart items with the same id, such as a surface that is drawn twice.
    pub part: u8,
    pub rect: Px,
    pub what: What,
    pub alpha: f32,
    pub cut: Option<Cut>,
    pub kind: Kind,
    pub shaders: Rc<Shaders>,
}

/// Rounds the edges, not the size, so that neighbours still touch.
pub fn whole(b: Box) -> Px {
    px(
        b.loc.x.round() as i32,
        b.loc.y.round() as i32,
        (b.loc.x + b.size.w).round() as i32,
        (b.loc.y + b.size.h).round() as i32,
    )
}

fn four(b: Box) -> [f32; 4] {
    [b.loc.x as f32, b.loc.y as f32, b.size.w as f32, b.size.h as f32]
}

/// Maps texture coordinates to the screen: `origin + u * across + v * down`.
fn places(tex: &GlesTexture, src: Rectangle<f64, Buffer>, rect: Px, turn: Transform) -> [[f32; 2]; 3] {
    // The inverse of Smithay's mapping into the texture. The transform is orthogonal, so its
    // inverse is its transpose.
    let m = turn.matrix();
    let size = turn.transform_size(src.size);
    let grow = (rect.size.w as f64 / size.w, rect.size.h as f64 / size.h);
    let corner = |a: f32, b: f32| (a as f64 * size.w).min(0.0) + (b as f64 * size.h).min(0.0);
    let least = (corner(m.x.x, m.y.x), corner(m.x.y, m.y.y));
    let at = |u: f64, v: f64| {
        let v = if tex.is_y_inverted() { -v } else { v };
        let (x, y) = (u * tex.width() as f64 - src.loc.x + least.0, v * tex.height() as f64 - src.loc.y + least.1);
        (
            rect.loc.x as f64 + (m.x.x as f64 * x + m.x.y as f64 * y) * grow.0,
            rect.loc.y as f64 + (m.y.x as f64 * x + m.y.y as f64 * y) * grow.1,
        )
    };
    let (o, a, d) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0));
    [[o.0 as f32, o.1 as f32], [(a.0 - o.0) as f32, (a.1 - o.1) as f32], [(d.0 - o.0) as f32, (d.1 - o.1) as f32]]
}

impl Item {
    /// Draws these parts of the item. They must lie within `covers`.
    pub fn paint(&self, frame: &mut GlesFrame<'_, '_>, parts: &[Px]) -> Result<(), GlesError> {
        if parts.is_empty() || self.alpha <= 0.0 || self.rect.is_empty() {
            return Ok(());
        }
        let rect = self.rect;
        let only = self.cut.and_then(|c| c.only).unwrap_or(rect);
        let parts: Vec<Px> =
            parts.iter().filter_map(|p| both(p, &only)).map(|p| Rectangle::new(p.loc - rect.loc, p.size)).collect();
        if parts.is_empty() {
            return Ok(());
        }
        let parts = &parts[..];
        let (tex, src, turn, look) = match &self.what {
            What::Board(b) => return b.paint(frame, parts),
            What::Flat(c) => return self.flat(frame, parts, *c),
            What::Edge { color, end, outer, outer_radius, hole, hole_radius, soft } => {
                return self.edge(
                    frame,
                    parts,
                    (*color, *end),
                    (*outer, *outer_radius),
                    Some((*hole, *hole_radius)),
                    *soft,
                );
            }
            What::Surface(s, _) => match s.texture() {
                WaylandSurfaceTexture::SolidColor(c) => return self.flat(frame, parts, c.components()),
                WaylandSurfaceTexture::Texture(t) => (t, s.src(), s.transform(), None),
            },
            What::Picture { tex, .. } => (tex, Rectangle::from_size(tex.size().to_f64()), Transform::Normal, None),
            // the blur texture has half the size of the screen
            What::Glass(_, Some((tex, look))) => {
                let half = |v: i32| v as f64 / 2.0;
                (
                    tex,
                    Rectangle::new(
                        (half(rect.loc.x), half(rect.loc.y)).into(),
                        (half(rect.size.w), half(rect.size.h)).into(),
                    ),
                    Transform::Normal,
                    Some(*look),
                )
            }
            What::Glass(_, None) => return Ok(()),
        };
        if self.cut.is_none() && look.is_none() {
            return frame.render_texture_from_to(
                tex,
                src,
                rect,
                parts,
                &[],
                turn,
                self.alpha,
                Some(&self.shaders.plain),
                &[],
            );
        }
        let cut = self.cut.unwrap_or(Cut::new(rect.to_f64(), 0.0));
        let [origin, across, down] = places(tex, src, rect, turn);
        let place = [
            Uniform::new("origin", origin),
            Uniform::new("across", across),
            Uniform::new("down", down),
            Uniform::new("box", four(cut.to)),
            Uniform::new("radius", cut.radius as f32),
            Uniform::new("look", look.unwrap_or_default()),
        ];
        let (program, place) =
            if look.is_some() { (&self.shaders.glass, &place[..]) } else { (&self.shaders.content, &place[..5]) };
        frame.render_texture_from_to(tex, src, rect, parts, &[], turn, self.alpha, Some(program), place)
    }

    fn flat(&self, frame: &mut GlesFrame<'_, '_>, parts: &[Px], color: [f32; 4]) -> Result<(), GlesError> {
        match self.cut {
            // a rounded box is a border without a hole
            Some(c) if c.radius > 0.0 || c.to != whole(c.to).to_f64() => {
                self.edge(frame, parts, (color, color), (c.to, c.radius), None, 0.0)
            }
            _ => Frame::draw_solid(frame, self.rect, parts, Color32F::from(color) * self.alpha),
        }
    }

    fn edge(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        parts: &[Px],
        (color, end): ([f32; 4], [f32; 4]),
        outer: (Box, f64),
        hole: Option<(Box, f64)>,
        soft: f64,
    ) -> Result<(), GlesError> {
        let size: Size<i32, Buffer> = (self.rect.size.w, self.rect.size.h).into();
        let here = |b: Box| four(Rectangle::new(b.loc - self.rect.loc.to_f64(), b.size));
        // no hole: an empty one far away
        let hole = hole.map_or(([-9e3, -9e3, 0.0, 0.0], 0.0), |(b, r)| (here(b), r));
        frame.render_pixel_shader_to(
            &self.shaders.edge,
            Rectangle::from_size(size.to_f64()),
            self.rect,
            size,
            Some(parts),
            self.alpha,
            &[
                Uniform::new("color", color),
                Uniform::new("end", end),
                Uniform::new("outer", here(outer.0)),
                Uniform::new("outer_radius", outer.1 as f32),
                Uniform::new("hole", hole.0),
                Uniform::new("hole_radius", hole.1 as f32),
                Uniform::new("soft", soft as f32),
            ],
        )
    }

    /// Every pixel it can change.
    pub fn covers(&self) -> Region {
        if self.alpha <= 0.0 {
            return Region::default();
        }
        if let What::Edge { hole, hole_radius, .. } = &self.what {
            let mut ring = Region::from(self.rect);
            ring.take_all(&Cut::new(*hole, *hole_radius).leaves());
            return ring;
        }
        match self.cut {
            Some(c) => both(&self.rect, &c.touches()).map(Region::from).unwrap_or_default(),
            None => self.rect.into(),
        }
    }

    /// Where the clipping leaves it whole. Its alpha does not count.
    pub fn whole_in(&self) -> Region {
        match self.cut {
            Some(c) => c.leaves().within(&self.rect),
            None => self.rect.into(),
        }
    }

    /// Its opaque part. `whole_in` is what `whole_in()` returned.
    pub fn hides(&self, whole_in: &Region) -> Region {
        if self.alpha < 1.0 {
            return Region::default();
        }
        match &self.what {
            What::Flat(c) if c[3] >= 1.0 => whole_in.clone(),
            What::Glass(_, Some(_)) => whole_in.clone(),
            What::Surface(s, scale) => {
                let list = match s.texture() {
                    WaylandSurfaceTexture::SolidColor(c) if c.is_opaque() => return whole_in.clone(),
                    _ => s.opaque_regions((*scale).into()),
                };
                let own = s.geometry((*scale).into()).size;
                if list.is_empty() {
                    return Region::default();
                }
                if list
                    .iter()
                    .any(|o| o.loc.x <= 0 && o.loc.y <= 0 && o.loc.x + o.size.w >= own.w && o.loc.y + o.size.h >= own.h)
                {
                    return whole_in.clone();
                }
                // In a scaled item the edges of an opaque region fall between pixels.
                // With a fractional scale they may, so it is made a pixel smaller.
                if own != self.rect.size {
                    return Region::default();
                }
                let less = (scale.fract() != 0.0) as i32;
                let mut all = Region::default();
                for o in list.iter() {
                    let at = o.loc + self.rect.loc;
                    both(&px(at.x + less, at.y + less, at.x + o.size.w - less, at.y + o.size.h - less), &self.rect)
                        .into_iter()
                        .for_each(|o| all.add(o));
                }
                all.and(whole_in)
            }
            _ => Region::default(),
        }
    }

    /// The damage of a surface since the commit `since`.
    pub fn changed(&self, since: CommitCounter) -> Region {
        let What::Surface(s, scale) = &self.what else { return Region::default() };
        if s.current_commit() == since {
            return Region::default();
        }
        let own = s.geometry((*scale).into()).size;
        if own.w <= 0 || own.h <= 0 {
            return Region::default();
        }
        let grow = (self.rect.size.w as f64 / own.w as f64, self.rect.size.h as f64 / own.h as f64);
        // If the buffer is scaled, a pixel mixes several of the client's, so the damage grows.
        let exact = own == self.rect.size
            && matches!(s.texture(), WaylandSurfaceTexture::Texture(t) if {
                let src = s.transform().transform_size(s.src().size);
                (t.width() > 0) && (src.w, src.h) == (own.w as f64, own.h as f64)
            });
        let more = if exact { 0.0 } else { 1.0 + grow.0.max(grow.1).ceil() };
        let mut all = Region::default();
        for d in s.damage_since((*scale).into(), Some(since)).iter() {
            let (l, t) = (d.loc.x as f64 * grow.0 - more, d.loc.y as f64 * grow.1 - more);
            let (r, b) = ((d.loc.x + d.size.w) as f64 * grow.0 + more, (d.loc.y + d.size.h) as f64 * grow.1 + more);
            let at = self.rect.loc;
            let d =
                px(at.x + l.floor() as i32, at.y + t.floor() as i32, at.x + r.ceil() as i32, at.y + b.ceil() as i32);
            both(&d, &self.rect).into_iter().for_each(|d| all.add(d));
        }
        all.at_most(16);
        all
    }

    /// The surfaces visible in it, for frame callbacks.
    pub fn surfaces(&self) -> Vec<Id> {
        match &self.what {
            What::Board(b) => b.surfaces.to_vec(),
            What::Surface(..) => vec![self.id.clone()],
            _ => vec![],
        }
    }

    /// A client's surface that is neither clipped, faded nor scaled, so its buffer may be scanned out directly.
    pub fn untouched(&self) -> bool {
        self.cut.is_none_or(|c| c.radius <= 0.0 && whole(c.to).contains_rect(self.rect))
            && self.alpha >= 1.0
            && matches!(&self.what, What::Surface(s, scale) if s.geometry((*scale).into()).size == self.rect.size)
    }
}

impl Element for Item {
    fn id(&self) -> &Id {
        &self.id
    }
    fn current_commit(&self) -> CommitCounter {
        match &self.what {
            What::Surface(s, _) => s.current_commit(),
            What::Board(b) => b.commit,
            _ => CommitCounter::default(),
        }
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        match &self.what {
            What::Surface(s, _) => s.src(),
            _ => Rectangle::from_size((self.rect.size.w as f64, self.rect.size.h as f64).into()),
        }
    }
    fn transform(&self) -> Transform {
        match &self.what {
            What::Surface(s, _) => s.transform(),
            _ => Transform::Normal,
        }
    }
    fn geometry(&self, _scale: Scale<f64>) -> Px {
        self.rect
    }
    fn damage_since(&self, _scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        let all = || Region::from(self.rect);
        let list = match (&self.what, commit) {
            (_, None) => all(),
            (What::Board(b), Some(c)) => b.changed(c).unwrap_or_else(all),
            (_, Some(c)) => self.changed(c),
        };
        list.rects().iter().map(|d| Rectangle::new(d.loc - self.rect.loc, d.size)).collect()
    }
    fn opaque_regions(&self, _scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        let list = if let What::Board(_) = &self.what { self.rect.into() } else { self.hides(&self.whole_in()) };
        list.rects().iter().map(|o| Rectangle::new(o.loc - self.rect.loc, o.size)).collect()
    }
    fn alpha(&self) -> f32 {
        self.alpha
    }
    fn kind(&self) -> Kind {
        self.kind
    }
}

impl RenderElement<GlesRenderer> for Item {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        _src: Rectangle<f64, Buffer>,
        _dst: Px,
        damage: &[Px],
        _opaque: &[Px],
    ) -> Result<(), GlesError> {
        // Smithay gives the damage relative to the item.
        let covers = self.covers();
        let parts: Vec<Px> = damage
            .iter()
            .map(|d| Rectangle::new(d.loc + self.rect.loc, d.size))
            .flat_map(|d| covers.within(&d).rects().to_vec())
            .collect();
        self.paint(frame, &parts)
    }
    fn underlying_storage(&self, r: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        match &self.what {
            What::Surface(s, _) if self.untouched() => s.underlying_storage(r),
            What::Picture { memory, .. } if self.cut.is_none() && self.alpha >= 1.0 => {
                Some(UnderlyingStorage::Memory(memory))
            }
            _ => None,
        }
    }
}

pub fn moved(mut i: Item, by: Point<i32, Physical>) -> Item {
    i.rect.loc += by;
    i
}
