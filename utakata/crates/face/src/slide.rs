//! Earlier versions of a note, with the differences from now marked.
use crate::{
    app::{App, Hot},
    keys::{Do, Key},
    look::Tone,
    page::Page,
    paint::Rect,
    pen::Pen,
    view,
    water::{self, Spring},
    words::{Face, Hand},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use utakata_keep::Id;

/// Whether a line is in both versions, or only in the old or the new one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Was {
    Same,
    /** It was there then and is not now. */
    Then,
    /** It came later. */
    Since,
}

pub struct Slide {
    pub id: Id,
    /// The times of the versions, the newest first. The first is now.
    pub all: Vec<u64>,
    now: String,
    pub at: usize,
    place: Spring,
    pub open: Spring,
    pub page: Page,
    pub was: Vec<Was>,
}

/// Both texts merged line by line, and which version each line is from.
pub fn both(then: &str, now: &str) -> (String, Vec<Was>) {
    let (a, b): (Vec<&str>, Vec<&str>) = (then.split('\n').collect(), now.split('\n').collect());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let mut out: Vec<(&str, Was)> = a[..head].iter().map(|l| (*l, Was::Same)).collect();
    if x.len() * y.len() > 4_000_000 {
        // Too many differences to compare every pair of lines.
        out.extend(x.iter().map(|l| (*l, Was::Then)));
        out.extend(y.iter().map(|l| (*l, Was::Since)));
    } else {
        // The longest common subsequence of lines.
        let w = y.len() + 1;
        let mut best = vec![0u32; (x.len() + 1) * w];
        for i in (0..x.len()).rev() {
            for j in (0..y.len()).rev() {
                best[i * w + j] = if x[i] == y[j] {
                    best[(i + 1) * w + j + 1] + 1
                } else {
                    best[(i + 1) * w + j].max(best[i * w + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < x.len() || j < y.len() {
            if i < x.len() && j < y.len() && x[i] == y[j] {
                out.push((x[i], Was::Same));
                i += 1;
                j += 1;
            } else if j == y.len() || i < x.len() && best[(i + 1) * w + j] >= best[i * w + j + 1] {
                out.push((x[i], Was::Then));
                i += 1;
            } else {
                out.push((y[j], Was::Since));
                j += 1;
            }
        }
    }
    out.extend(a[a.len() - tail..].iter().map(|l| (*l, Was::Same)));
    (out.iter().map(|l| l.0).collect::<Vec<_>>().join("\n"), out.iter().map(|l| l.1).collect())
}

impl App {
    pub(crate) fn past(&mut self) {
        if self.slide.is_some() {
            return self.past_leave();
        }
        let id = self.front();
        // Save first, so that the latest text is among the versions.
        self.settle_now();
        let mut all = match self.keep.past_times(&id) {
            Ok(a) => a,
            Err(e) => return self.say(format!("The earlier versions cannot be read: {e}")),
        };
        if all.is_empty() {
            return self.say("This note has no earlier versions yet");
        }
        let text = self.page().text().to_string();
        all.insert(0, self.now);
        let mut open = Spring::new(0.0, water::OPEN, 0.002);
        open.go(1.0);
        let top = self.page().top.value;
        let mut page = self.fresh(&id, &text);
        page.top.put(top);
        self.offers = None;
        self.slide = Some(Slide {
            id,
            was: vec![Was::Same; page.lines()],
            page,
            at: 0,
            place: Spring::new(0.0, water::SNAP, 0.0005),
            open,
            all,
            now: text,
        });
        self.past_to(1);
    }
    pub(crate) fn past_key(&mut self, k: &Key, d: Option<Do>) {
        let Some((at, all)) = self.slide.as_ref().map(|s| (s.at, s.all.len())) else { return };
        match k.sym {
            Keysym::Left | Keysym::Up if !k.alt => self.past_to(at + 1),
            Keysym::Right | Keysym::Down if !k.alt => self.past_to(at.saturating_sub(1)),
            Keysym::Prior if !k.ctrl => self.past_to(at + 10),
            Keysym::Next if !k.ctrl => self.past_to(at.saturating_sub(10)),
            Keysym::Home => self.past_to(all),
            Keysym::End => self.past_to(0),
            Keysym::Return | Keysym::KP_Enter => self.past_take(),
            Keysym::Escape => self.past_leave(),
            _ => match d {
                Some(Do::Past) => self.past_leave(),
                Some(d @ (Do::Palette | Do::Newer | Do::Older | Do::All | Do::Search | Do::New)) => {
                    self.past_leave();
                    self.act_on(d);
                }
                _ => {}
            },
        }
    }
    pub(crate) fn past_leave(&mut self) {
        if let Some(s) = &mut self.slide {
            s.open.go(0.0);
            s.at = 0;
        }
    }
    pub(crate) fn past_to(&mut self, at: usize) {
        let Some(s) = &self.slide else { return };
        let at = at.min(s.all.len() - 1);
        if at == s.at {
            return;
        }
        let (id, top) = (s.id.clone(), s.page.top.value);
        let then = if at == 0 {
            s.now.clone()
        } else {
            match self.keep.past_at(&id, s.all[at]) {
                Ok(p) => p.text,
                Err(e) => return self.say(format!("This version cannot be read: {e}")),
            }
        };
        let (text, was) = both(&then, &s.now);
        self.learn(&text);
        let mut page = self.fresh(&id, &text);
        page.top.put(top);
        // Scroll to the first difference.
        if let Some(i) = was.iter().position(|w| *w != Was::Same) {
            let y = page.y_of(i);
            if y < top || y > top + page.view as f64 - 60.0 {
                page.top.go((y - page.view as f64 / 3.0).clamp(0.0, page.end()));
            }
        }
        if let Some(s) = &mut self.slide {
            s.at = at;
            s.page = page;
            s.was = was;
            s.place.go(at as f64);
        }
    }
    pub(crate) fn past_take(&mut self) {
        let Some(s) = &self.slide else { return };
        if s.at == 0 {
            return self.past_leave();
        }
        let id = s.id.clone();
        let to =
            match self.keep.past_at(&id, s.all[s.at]).and_then(|to| self.keep.go_back(&id, &to, self.now).map(|()| to))
            {
                Ok(t) => t,
                Err(e) => return self.say(format!("It could not be restored: {e}")),
            };
        self.renew(&id, &to.text);
        self.written();
        if let Some(s) = &mut self.slide {
            s.open.go(0.0);
        }
        self.say("Restored. The text from before is kept as an earlier version");
    }
    pub(crate) fn past_still(&self) -> bool {
        self.slide.as_ref().is_none_or(|s| s.place.still() && s.open.still() && s.page.still())
    }
    pub(crate) fn past_tick(&mut self, dt: f64) {
        let Some(s) = &mut self.slide else { return };
        s.place.tick(dt);
        s.open.tick(dt);
        s.page.tick(dt);
        if s.open.still() && s.open.goal == 0.0 {
            self.slide = None;
        }
    }

    /// The slider: a stroke for each version, the newest at the right.
    pub(crate) fn past_bar(&mut self, pen: &mut Pen) {
        let Some(s) = &self.slide else { return };
        let right = self.right;
        let (x0, width) = self.column(right);
        let (part, place, n, at) = (s.open.value as f32, s.place.value as f32, s.all.len(), s.at);
        let when = if at == 0 {
            "Now".to_string()
        } else {
            view::ago(s.all[at], self.now, self.taste.offset, &self.taste.ways)
        };
        let (gone, new) =
            (s.was.iter().filter(|w| **w == Was::Then).count(), s.was.iter().filter(|w| **w == Was::Since).count());
        let lines = |n: usize| if n == 1 { "1 line".to_string() } else { format!("{n} lines") };
        let what = match (gone, new) {
            (0, 0) => "no difference".into(),
            (g, 0) => format!("{} removed since", lines(g)),
            (0, n) => format!("{} added since", lines(n)),
            (g, n) => format!("{} removed since, {n} added", lines(g)),
        };
        let r = Rect::new(x0 - 14.0, self.low() - 92.0 * part, width + 28.0, 80.0);
        let light = self.look.light;
        let mut hots = vec![];
        pen.inside(0.0, 0.0, None, part, |pen| {
            view::sheet(pen, r, 14.0, light);
            let l = self.words.label(&when, Hand::new(Face::Text, 500, Tone::Text), 13.0, None);
            pen.words(&l, r.x + 16.0, r.y + 11.0, 1.0);
            let w = self.words.label(
                &what,
                Hand::new(Face::Text, 400, Tone::Faint),
                12.0,
                Some((r.w - l.width() - 280.0).max(40.0)),
            );
            pen.words(&w, r.x + 28.0 + l.width(), r.y + 12.0, 1.0);
            let (a, b, y) = (r.x + 20.0, r.x + r.w - 20.0, r.y + 54.0);
            let step = (b - a) / (n - 1).max(1) as f32;
            pen.fill(Rect::new(a, y, b - a, 1.0), 0.0, Tone::Line, 1.0);
            // With more versions than fit, only some get a stroke.
            for i in (0..n).step_by((5.0 / step).ceil().max(1.0) as usize) {
                pen.fill(Rect::new(b - i as f32 * step - 0.5, y - 4.0, 1.0, 9.0), 0.0, Tone::Faint, 0.6);
            }
            let x = b - place * step;
            pen.fill(Rect::new(x, y - 1.0, b - x, 3.0), 1.5, Tone::Accent, 1.0);
            pen.float(Rect::new(x - 7.0, y - 6.5, 14.0, 14.0), 7.0, Tone::Companion, 1.0);
            pen.float(Rect::new(x - 3.0, y - 2.5, 6.0, 6.0), 3.0, Tone::Ground, 1.0);
            hots.push((r, Hot::Past(b, step), right));
            let all =
                [("Restore", "Enter", Hot::Key(Keysym::Return, "")), ("Close", "Esc", Hot::Key(Keysym::Escape, ""))];
            let some = if at == 0 { &all[1..] } else { &all[..] };
            let wide = self.strip_width(some);
            self.strip(pen, (r.x + r.w - 8.0 - wide, r.y + 19.0), r.x + r.w, some, &mut hots);
        });
        self.hots.extend(hots);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_different() {
        use Was::*;
        assert_eq!(both("a\nb\nc", "a\nc\nd"), ("a\nb\nc\nd".into(), vec![Same, Then, Same, Since]));
        assert_eq!(both("x", "x"), ("x".into(), vec![Same]));
        assert_eq!(both("", "x\ny").1, vec![Then, Since, Since]);
        // Leaving out the lines of one version gives back the other.
        let (then, now) = ("one\ntwo\n\nthree\nfour\ntwo", "two\n\nfive\nfour\nsix\ntwo\none");
        let (text, was) = both(then, now);
        let only = |w: Was| {
            text.split('\n').zip(&was).filter(|l| *l.1 == Same || *l.1 == w).map(|l| l.0).collect::<Vec<_>>().join("\n")
        };
        assert_eq!((only(Then).as_str(), only(Since).as_str()), (then, now));
    }
}
