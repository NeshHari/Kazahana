//! The size of the window. Until somebody resizes it, it is as high as its text, and never
//! higher than the desktop offers. Everything is laid out at once for the new height, and only
//! the lower edge moves there, with the foot. No letter waits for it, and it never covers the
//! caret.
use crate::{
    app::{App, FOOT, HEAD},
    page::LINE,
    paint::Rect,
};
use utakata_keep::Id;

/// The least height.
const LOW: f32 = 300.0;
/// Heights are multiples of this, which is a whole number of pixels at every quarter scale.
const STEP: f32 = 4.0;

/// The notes when their lines were last measured: which, how many lines, how wide, and the text size.
type Seen = (Id, Option<Id>, usize, u32, u32);
#[derive(Default)]
pub(crate) struct Fit {
    seen: Seen,
    need: f32,
}

impl App {
    /// The height the window should have for its content.
    pub fn high(&mut self) -> f32 {
        match self.room {
            None => self.h,
            Some(room) if self.grid.is_some() => room,
            Some(room) => self.near_high(room),
        }
    }
    /// The same without the cards, which take all the height there is.
    fn near_high(&mut self, room: f32) -> f32 {
        let z = self.taste.size;
        let beside = self.beside.as_ref().filter(|b| b.part.goal > 0.0).map(|b| b.id.clone());
        let (one, two) = (self.current.clone(), beside.clone());
        let (mut need, mut lines) = (LOW, 0);
        for (id, right) in [(Some(one.clone()), false), (two, true)] {
            let Some(id) = id else { continue };
            self.open(&id);
            let width = self.column(right).1 / z;
            let Some(p) = self.pages.get_mut(&id) else { continue };
            lines += p.lines();
            // Lines not shown yet only have a guessed height, so measure them.
            let seen: Seen = (one.clone(), beside.clone(), lines, width.to_bits(), z.to_bits());
            if self.fit.seen != seen {
                let mut y = 0.0;
                for i in 0..p.lines() {
                    if y * z > room {
                        break;
                    }
                    p.lay(&mut self.words, i, width, false);
                    y += p.high(i);
                }
            }
            // Two lines stay free, so that a new line is in view before the window grows.
            need = need.max(HEAD + (p.height() as f32 + 2.0 * LINE) * z + FOOT);
            if self.fit.seen != seen && right == beside.is_some() {
                let same = (&self.fit.seen.0, &self.fit.seen.1) == (&seen.0, &seen.1);
                self.fit.seen = seen;
                if !same {
                    self.fit.need = 0.0;
                }
            }
        }
        if let Some(s) = &self.slide {
            need = need.max(HEAD + s.page.height() as f32 * z + 100.0);
        }
        // It never shrinks while somebody types, only after a pause.
        if self.count.is_none() {
            need = need.max(self.fit.need);
        }
        self.fit.need = need;
        for over in [
            self.choose_high(),
            self.palette_high(),
            self.menu_high(),
            self.aim_high(),
            self.offers_high(need.min(room)),
        ]
        .into_iter()
        .flatten()
        {
            need = need.max(over);
        }
        ((need / STEP).ceil() * STEP).min(room)
    }
    /// The height in the next frame, on its way.
    pub fn reach(&mut self) -> f32 {
        // The first time it has its height at once, and also when somebody has set the size.
        let first = self.fit.need == 0.0;
        self.h = self.high();
        // Zooming back from all notes, it already goes to the height of the one.
        let back = self.room.filter(|_| self.grid.as_ref().is_some_and(|g| g.open.goal == 0.0));
        let to = match back {
            Some(room) => self.near_high(room),
            None => self.h,
        } as f64;
        if first || self.room.is_none() {
            self.edge.put(to);
            return self.h;
        }
        self.edge.go(to);
        if self.grid.is_none() && self.t - self.typed_at() < 0.6 {
            // Typing faster than it moves pushes it along.
            let c = self.caret_place();
            let must = ((c.y + c.h + 4.0 + FOOT) as f64).min(to);
            if self.edge.value < must {
                self.edge.value = must;
            }
        }
        self.low()
    }
    /// Where the lower edge is now, in whole pixels.
    pub(crate) fn low(&self) -> f32 {
        self.edge.value.round() as f32
    }
    /// The largest part of the window that may be visible until the edge is at rest.
    pub(crate) fn whole(&self) -> Rect {
        Rect::new(0.0, 0.0, self.w, self.room.unwrap_or(self.h).max(self.h))
    }
    /// Makes room at once for something that has just opened.
    pub(crate) fn fit(&mut self) {
        if self.room.is_some() {
            self.h = self.high();
        }
    }
}

/// The size the desktop or the user gives the window.
#[derive(Debug, Default)]
pub(crate) struct Place {
    w: u32,
    h: u32,
    /// Somebody set this size. Then `h` is the height, and otherwise the greatest height.
    given: bool,
    /// It is tiled or full screen, and fills this.
    tile: Option<(u32, u32)>,
    /// The desktop calls it tiled, whether it is or not.
    called: bool,
    /// The size offered last, how often somebody changed it, and the sizes the window chose itself.
    told: Option<(u32, u32)>,
    hands: u32,
    own: Vec<(u32, u32)>,
    /// The size was set after it was last read.
    new: bool,
}
impl Place {
    pub fn new(kept: Option<(u32, u32)>) -> Place {
        let (w, h) = kept.unwrap_or((760, 580));
        Place { w, h, given: kept.is_some(), ..Place::default() }
    }
    /// Takes a size from the desktop. `by_hand`: somebody is resizing it now. `tiled` (or
    /// maximized) and `full` (screen): what the desktop calls it. `calm`: the monitors have not changed.
    pub fn told(&mut self, (w, h): (Option<u32>, Option<u32>), by_hand: bool, (tiled, full): (bool, bool), calm: bool) {
        let new = (w.unwrap_or(self.w), h.unwrap_or(self.h));
        let own = self.own.contains(&new);
        // niri and Hyprland call every window tiled, so that none draws its own border. A real tile has
        // a size that the window did not choose and nobody pulled it to.
        let known = own || self.given && new == (self.w, self.h) || by_hand && self.tile.is_none();
        self.called = tiled;
        self.tile = (full || tiled && h.is_some() && !known).then_some(new);
        if self.tile.is_some() {
            return;
        }
        // Some desktops repeat the size the window chose itself, which means nothing. Nor does a hand
        // that has not moved yet.
        if h.is_none() || own && (!by_hand || !self.given && self.own.last() == Some(&new)) {
            self.w = new.0;
            return;
        }
        let first = self.told.is_none();
        if self.told.replace(new) == Some(new) && !by_hand {
            return;
        }
        (self.w, self.h) = new;
        // Not every desktop tells when somebody is resizing. One change may be a bar that moved
        // to another side. After two, the size counts as chosen by the user.
        if by_hand {
            self.hands = 2;
        } else if !first && calm {
            self.hands += 1;
        }
        if self.hands >= 2 {
            (self.given, self.new) = (true, true);
        }
    }
    /// How high it may get while its height follows the note.
    pub fn room(&self) -> Option<f32> {
        (!self.given && self.tile.is_none()).then_some(self.h as f32)
    }
    pub fn size(&self) -> (u32, u32) {
        self.tile.unwrap_or((self.w, self.h))
    }
    /// The window chose this size itself, and is this high on its way there.
    pub fn took(&mut self, size: (u32, u32), now: u32) {
        if self.given || self.tile.is_some() {
            return;
        }
        // Where every window is called tiled, a size it had on its way has to be known too.
        let way = (size.0, now);
        for s in [self.called.then_some(way), Some(size)].into_iter().flatten() {
            self.own.retain(|o| *o != s);
            self.own.push(s);
        }
        let most = if self.called { 64 } else { 8 };
        self.own.drain(..self.own.len().saturating_sub(most));
    }
    /// The window is put away. Returns the size to remember.
    pub fn away(&mut self) -> Option<(u32, u32)> {
        (self.told, self.hands, self.tile, self.called) = (None, 0, None, false);
        self.own.clear();
        std::mem::take(&mut self.new).then_some((self.w, self.h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: (Option<u32>, Option<u32>) = (Some(768), Some(648));
    const FREE: (bool, bool) = (false, false);
    const TILE: (bool, bool) = (true, false);
    #[test]
    fn it_goes_by_the_note_until_somebody_gives_it_a_size() {
        let mut p = Place::new(None);
        // First no size, then part of the screen.
        p.told((None, None), false, FREE, true);
        assert_eq!(p.room(), Some(580.0));
        p.told(ALL, false, FREE, true);
        assert_eq!((p.room(), p.size().0), (Some(648.0), 768));
        // The size it chose itself comes back, or the same offer again.
        p.took((768, 300), 300);
        p.told((Some(768), Some(300)), false, FREE, true);
        p.told(ALL, false, FREE, true);
        assert_eq!(p.room(), Some(648.0));
        // Another monitor.
        p.told((Some(1024), Some(864)), false, FREE, false);
        assert_eq!(p.room(), Some(864.0));
        assert_eq!(p.away(), None);
        // Resized by hand.
        p.told(ALL, false, FREE, true);
        p.told((Some(800), Some(700)), true, FREE, true);
        assert_eq!((p.room(), p.size()), (None, (800, 700)));
        assert_eq!((p.away(), p.away()), (Some((800, 700)), None));
        assert_eq!(Place::new(Some((800, 700))).room(), None);
    }
    #[test]
    fn some_desktops_do_not_say_who_pulls() {
        let mut p = Place::new(None);
        p.told(ALL, false, FREE, true);
        p.told((Some(768), Some(600)), false, FREE, true);
        assert_eq!(p.room(), Some(600.0));
        p.told((Some(768), Some(560)), false, FREE, true);
        assert_eq!((p.room(), p.away()), (None, Some((768, 560))));
    }
    #[test]
    fn beside_others_it_fills_its_place() {
        let mut p = Place::new(None);
        p.told((Some(900), Some(1000)), false, TILE, true);
        assert_eq!((p.room(), p.size()), (None, (900, 1000)));
        assert_eq!(p.away(), None);
        assert!(p.room().is_some());
    }
    /// Hyprland calls every window tiled, also a floating one.
    #[test]
    fn it_goes_by_the_note_where_every_window_is_called_tiled() {
        let mut p = Place::new(None);
        p.told((None, None), false, TILE, true);
        assert_eq!(p.room(), Some(580.0));
        // It opens, and grows. What the desktop says of it comes a little later.
        p.took((760, 300), 300);
        for now in [320, 361, 400] {
            p.took((760, 400), now);
        }
        for h in [300, 320, 361, 400] {
            p.told((Some(760), Some(h)), false, TILE, true);
            assert_eq!((p.room(), p.size()), (Some(580.0), (760, 580)));
        }
        // Really tiled, and floating again.
        p.told((Some(1200), Some(900)), false, TILE, true);
        assert_eq!((p.room(), p.size()), (None, (1200, 900)));
        p.told((Some(1100), Some(900)), true, TILE, true);
        assert_eq!((p.room(), p.size()), (None, (1100, 900)));
        p.told((Some(760), Some(400)), false, TILE, true);
        assert_eq!((p.room(), p.size()), (Some(580.0), (760, 580)));
        // A hand takes hold, and pulls.
        p.told((Some(760), Some(400)), true, TILE, true);
        assert_eq!(p.room(), Some(580.0));
        p.told((Some(800), Some(450)), true, TILE, true);
        p.told((Some(800), Some(450)), false, TILE, true);
        assert_eq!((p.room(), p.size()), (None, (800, 450)));
        // A tile is not the size that is remembered.
        p.told((Some(1200), Some(900)), false, TILE, true);
        assert_eq!(p.size(), (1200, 900));
        assert_eq!(p.away(), Some((800, 450)));
    }
}
