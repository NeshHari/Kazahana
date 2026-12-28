//! Hardware planes: the pointer goes on the cursor plane, so that moving it needs no rendering,
//! and client buffers can be scanned out directly.

use crate::paint::{Cut, Item, What};
use smithay::backend::renderer::{
    Bind, ExportMem, Frame, Offscreen, Renderer,
    element::{Element, Id, Kind, RenderElement, UnderlyingStorage, memory::MemoryBuffer},
    gles::{GlesError, GlesFrame, GlesRenderer, GlesTexture},
    utils::{CommitCounter, DamageSet, OpaqueRegions, draw_render_elements},
};
use smithay::backend::{allocator::Fourcc, drm::DrmNode};
use smithay::utils::{Buffer, Physical, Point, Rectangle, Scale, Size, Transform};
use smithay::wayland::dmabuf::get_dmabuf;

type Area = Rectangle<i32, Physical>;

/// The pointer as pixels in memory, from which Smithay fills the cursor plane.
struct Picture {
    of: String,
    id: Id,
    bytes: MemoryBuffer,
}

/// The last pointer images, so that an animated or changing cursor is not drawn again each time.
#[derive(Default)]
pub struct Pictures(Vec<Picture>);

const KEPT: usize = 32;

fn around(items: &[Item]) -> Option<Area> {
    items.iter().map(|i| i.geometry(1.0.into())).reduce(|a, b| a.merge(b)).filter(|a| !a.is_empty())
}

fn moved(i: &Item, by: Point<i32, Physical>) -> Item {
    let mut i = i.clone();
    i.rect.loc += by;
    i.cut = i.cut.map(|c| {
        let mut to = c.to;
        to.loc += by.to_f64();
        Cut { to, only: c.only.map(|o| Area::new(o.loc + by, o.size)), ..c }
    });
    i
}

fn draw(r: &mut GlesRenderer, items: &[Item], at: Area) -> Result<MemoryBuffer, GlesError> {
    let (w, h) = (at.size.w, at.size.h);
    let own: Vec<Item> = items.iter().map(|i| moved(i, Point::from((0, 0)) - at.loc)).collect();
    let mut texture: GlesTexture = r.create_buffer(Fourcc::Abgr8888, (w, h).into())?;
    let mut target = r.bind(&mut texture)?;
    let all = Rectangle::from_size(at.size);
    let mut frame = r.render(&mut target, at.size, Transform::Normal)?;
    frame.clear([0.0; 4].into(), &[all])?;
    draw_render_elements(&mut frame, 1.0, &own, &[all])?;
    let _ = frame.finish()?.wait();
    let map = r.copy_framebuffer(&target, Rectangle::from_size((w, h).into()), Fourcc::Abgr8888)?;
    let mut bytes = r.map_texture(&map)?.to_vec();
    bytes.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
    Ok(MemoryBuffer::from_slice(&bytes, Fourcc::Argb8888, (w, h)))
}

/// Sets the DRM node of client dmabufs that have none. Smithay only scans out a buffer whose
/// node it knows. The renderer of this card has imported all of them, so the node is right.
pub fn are_of(r: &mut GlesRenderer, items: &[Item], card: DrmNode) {
    for i in items {
        let What::Surface(s, _) = &i.what else { continue };
        let Some(UnderlyingStorage::Wayland(b)) = s.underlying_storage(r) else { continue };
        if let Ok(b) = get_dmabuf(b)
            && b.node().is_none()
        {
            b.set_node(card);
        }
    }
}

impl Pictures {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The elements for the DRM compositor, with all parts of the pointer merged into one if they
    /// fit on a cursor plane of `most` pixels.
    pub fn sort<'a>(&'a mut self, r: &mut GlesRenderer, items: &'a [Item], most: Size<u32, Buffer>) -> Vec<Shown<'a>> {
        let n = items.iter().take_while(|i| i.kind == Kind::Cursor).count();
        let (pointer, rest) = items.split_at(n);
        let at = around(pointer).filter(|a| a.size.w as u32 <= most.w && a.size.h as u32 <= most.h);
        let known = at.and_then(|at| {
            let of = pointer
                .iter()
                .map(|i| {
                    let g = i.geometry(1.0.into());
                    format!("{:?} {:?} {:?} {:?} {};", i.id, i.current_commit(), g.loc - at.loc, g.size, i.alpha)
                })
                .collect::<String>();
            self.0
                .iter()
                .position(|p| p.of == of)
                .or_else(|| {
                    let bytes =
                        draw(r, pointer, at).map_err(|e| eprintln!("minato: no picture of the pointer: {e}")).ok()?;
                    if self.0.len() == KEPT {
                        self.0.remove(0);
                    }
                    self.0.push(Picture { of, id: Id::new(), bytes });
                    Some(self.0.len() - 1)
                })
                .map(|n| (at, n))
        });
        match known {
            Some((at, n)) => {
                let Picture { id, bytes, .. } = &self.0[n];
                std::iter::once(Shown::Pointer { items: pointer, at, id, bytes })
                    .chain(rest.iter().map(Shown::Item))
                    .collect()
            }
            None => items.iter().map(Shown::Item).collect(),
        }
    }
}

/// An element that Smithay may put on a plane.
pub enum Shown<'a> {
    Item(&'a Item),
    Pointer { items: &'a [Item], at: Area, id: &'a Id, bytes: &'a MemoryBuffer },
}

impl Element for Shown<'_> {
    fn id(&self) -> &Id {
        match self {
            Shown::Item(i) => i.id(),
            Shown::Pointer { id, .. } => id,
        }
    }
    fn current_commit(&self) -> CommitCounter {
        match self {
            Shown::Item(i) => i.current_commit(),
            // each pointer image has its own id, so its content never changes
            Shown::Pointer { .. } => Default::default(),
        }
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        match self {
            Shown::Item(i) => i.src(),
            Shown::Pointer { bytes, .. } => Rectangle::from_size(bytes.size().to_f64()),
        }
    }
    fn transform(&self) -> Transform {
        match self {
            Shown::Item(i) => i.transform(),
            Shown::Pointer { .. } => Transform::Normal,
        }
    }
    fn geometry(&self, scale: Scale<f64>) -> Area {
        match self {
            Shown::Item(i) => i.geometry(scale),
            Shown::Pointer { at, .. } => *at,
        }
    }
    fn damage_since(&self, scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        match self {
            Shown::Item(i) => i.damage_since(scale, commit),
            Shown::Pointer { .. } if commit == Some(Default::default()) => DamageSet::default(),
            Shown::Pointer { at, .. } => DamageSet::from_slice(&[Rectangle::from_size(at.size)]),
        }
    }
    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        match self {
            Shown::Item(i) => i.opaque_regions(scale),
            Shown::Pointer { .. } => OpaqueRegions::default(),
        }
    }
    fn alpha(&self) -> f32 {
        match self {
            Shown::Item(i) => i.alpha(),
            Shown::Pointer { .. } => 1.0,
        }
    }
    fn kind(&self) -> Kind {
        match self {
            Shown::Item(i) => i.kind(),
            Shown::Pointer { .. } => Kind::Cursor,
        }
    }
}

impl RenderElement<GlesRenderer> for Shown<'_> {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Area,
        damage: &[Area],
        opaque: &[Area],
    ) -> Result<(), GlesError> {
        match self {
            Shown::Item(i) => i.draw(frame, src, dst, damage, opaque),
            // no cursor plane took it, so its parts are drawn into the frame, bottom first
            Shown::Pointer { items, at, .. } => items.iter().rev().try_for_each(|i| {
                let own = i.geometry(1.0.into());
                let part: Vec<Area> = damage
                    .iter()
                    .map(|d| Rectangle::new(d.loc + at.loc, d.size))
                    .filter_map(|d| d.intersection(own))
                    .map(|d| Rectangle::new(d.loc - own.loc, d.size))
                    .collect();
                if part.is_empty() { Ok(()) } else { i.draw(frame, i.src(), own, &part, &[]) }
            }),
        }
    }
    fn underlying_storage(&self, r: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        match self {
            Shown::Item(i) => i.underlying_storage(r),
            Shown::Pointer { bytes, .. } => Some(UnderlyingStorage::Memory(bytes)),
        }
    }
}
