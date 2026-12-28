//! What the keys and the commands do.
use super::{App, Ask};
use crate::{
    Wish,
    keys::{self, Do, Key},
    paint::Sheet,
    water::Spring,
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use std::sync::Arc;
use utakata_ink::{Act, To};
use utakata_think::Kind;

impl App {
    pub fn key(&mut self, k: &Key) {
        self.peek_leave();
        let d = keys::action(k);
        // Any key lets go of what the pointer holds, and Escape does nothing else.
        if self.lift.take().is_some() && k.sym == Keysym::Escape {
            return;
        }
        if self.menu_key(k) {
            return;
        }
        if self.palette.as_ref().is_some_and(|p| p.open.goal == 1.0) {
            return self.palette_key(k);
        }
        if self.choosing() {
            return self.choose_key(k);
        }
        if self.grid.as_ref().is_some_and(|g| g.open.goal == 1.0) {
            return self.grid_key(k);
        }
        if self.slide.as_ref().is_some_and(|s| s.open.goal == 1.0) {
            return self.past_key(k, d);
        }
        if self.aim_key(k, d) {
            return;
        }
        if self.find.as_ref().is_some_and(|f| f.open.goal == 1.0)
            && !matches!(d, Some(Do::Paste | Do::Copy | Do::Cut))
            && self.find_key(k)
        {
            return;
        }
        if self.empty_key(k) || self.offer_key(k) || self.hold_key(k, d) || self.modal_key(k, d) {
            return;
        }
        if let Some(d) = d {
            return self.act_on(d);
        }
        if matches!(k.sym, Keysym::Prior | Keysym::Next) {
            let to = if k.sym == Keysym::Prior { To::Up } else { To::Down };
            for _ in 1..((self.page().view / 25.0) as usize).max(2) {
                self.act(Act::Go { to, select: k.shift });
            }
            return;
        }
        if self.orders() {
            return;
        }
        let Some(act) = keys::typing(k) else { return };
        if act == Act::Enter && self.command_line() {
            return;
        }
        self.act(act);
    }

    /// Runs the command in this line, if there is one: "::name and its words".
    pub(crate) fn command_line(&mut self) -> bool {
        let p = self.page();
        if matches!(p.kind, Kind::Code(_)) {
            return false;
        }
        let line = p.line_of(p.lead());
        let Some(rest) = p.text()[p.at(line)].trim().strip_prefix("::") else { return false };
        let mut parts = rest.split_whitespace().map(str::to_string);
        let Some(name) = parts.next() else { return false };
        let args = parts.collect();
        if name == "settings" {
            self.line_goes(line);
            self.settings();
        } else if self.taste.commands.iter().any(|c| c.0 == name) {
            self.command(&name, args, Some(line));
        } else {
            self.say(format!("There is no command called “{name}”"));
        }
        true
    }
    fn line_goes(&mut self, l: usize) {
        let p = self.page();
        let at = p.at(l);
        // The last line takes the line break before it along.
        let gone = if l + 1 == p.lines() { at.start.saturating_sub(1)..at.end } else { at.start..at.end + 1 };
        self.act(Act::Put { at: gone.start, select: false });
        self.act(Act::Put { at: gone.end, select: true });
        self.act(Act::Erase(To::Left));
    }
    /// `line` is the line it was typed in. That line is removed, as it is not part of the note.
    pub(crate) fn command(&mut self, name: &str, args: Vec<String>, line: Option<usize>) {
        let id = self.front();
        if let Some(l) = line {
            self.line_goes(l);
        }
        let p = self.page();
        let at: Vec<_> = p.ink.carets().iter().map(|c| c.range()).filter(|r| !r.is_empty()).collect();
        let text = match &at[..] {
            [] => p.text().to_string(),
            some => some.iter().map(|r| &p.text()[r.clone()]).collect::<Vec<_>>().join("\n"),
        };
        self.settle_now();
        let _ = self.wishes.send(Wish::Run { name: name.into(), note: id, text, at, args });
    }

    pub fn act_on(&mut self, d: Do) {
        self.learned_by(d);
        match d {
            Do::New => self.make(""),
            Do::Newer => self.step(-1),
            Do::Older => self.step(1),
            Do::Newest => {
                let id = self.keep.notes()[0].id.clone();
                self.go_to(&id);
            }
            Do::All => self.grid_open(),
            Do::Search => self.grid_seek(),
            Do::Palette => self.palette(),
            Do::Settings => self.settings(),
            Do::Past => self.past(),
            Do::Find => self.find(false),
            Do::Replace => self.find(true),
            Do::Next => self.find_step(1),
            Do::Before => self.find_step(-1),
            Do::Beside => self.side_by_side(),
            Do::Other => {
                if self.two() {
                    self.right = !self.right;
                    self.count = None;
                    self.offers = None;
                    self.find_leave();
                } else {
                    self.side_by_side();
                }
            }
            Do::Throw => self.throw(),
            Do::BringBack => self.comes_back(),
            Do::Hide => self.asks.push(Ask::Hide),
            Do::Slot(n) => match self.keep.in_slot(n).map(|x| x.id.clone()) {
                Some(id) => self.go_to(&id),
                None => self.say(format!("Slot {n} is free. {} puts this note there", keys::written(Do::PutSlot(n)))),
            },
            Do::PutSlot(n) => {
                let id = self.front();
                let r = self.keep.slot(&id, Some(n));
                self.failed(r, "It could not be put into the slot");
            }
            Do::NoSlot => {
                let id = self.front();
                let r = self.keep.slot(&id, None);
                self.failed(r, "It could not be taken out of its slot");
            }
            Do::Front => {
                let id = self.front();
                let r = self.keep.to_front(&id);
                self.failed(r, "It could not be moved");
                let i = self.here() as f64;
                self.flow.put(i);
                self.detour = None;
                self.say("This is the first note now");
            }
            Do::Lock => {
                let id = self.front();
                let to = !self.keep.note(&id).is_some_and(|n| n.locked);
                let r = self.keep.lock(&id, to);
                self.say(if to { "Locked: it can be read but not changed" } else { "Unlocked" });
                self.failed(r, "It could not be locked");
            }
            Do::CopyAnswer => {
                let p = self.page();
                let line = p.line_of(p.lead());
                self.copy_answer(line);
            }
            Do::CopyAll => {
                let t = self.page().text().to_string();
                self.copy(t);
                self.say("The whole note is copied");
            }
            Do::Copy => {
                let t = match self.field() {
                    Some(f) => f.picked(),
                    None => self.picked(),
                };
                self.copy(t);
            }
            Do::Cut => self.cut(),
            Do::Paste => self.asks.push(Ask::Paste),
            Do::Read => {
                self.learned("plain");
                self.asks.push(Ask::Read);
            }
            Do::Collect => {
                self.collecting = !self.collecting;
                let _ = self.wishes.send(Wish::Collect(self.collecting));
                self.say(if self.collecting {
                    "Everything you copy now is added here"
                } else {
                    "Collecting has stopped"
                });
            }
            Do::Tick => self.act(Act::Tick),
            Do::Bold => self.act(Act::Around("**")),
            Do::Italic => self.act(Act::Around("*")),
            Do::Struck => self.act(Act::Around("~~")),
            Do::Undo => self.act(Act::Back),
            Do::Redo => self.act(Act::Again),
            Do::Whole => match self.field() {
                Some(f) => f.act(Act::All),
                None => self.act(Act::All),
            },
            Do::Same => self.act(Act::NextSame),
            Do::Double => self.act(Act::Double),
            Do::Up => self.act(Act::LinesUp),
            Do::Down => self.act(Act::LinesDown),
            Do::Link => {
                let p = self.page();
                let line = p.line_of(p.lead());
                let at = p.lead() - p.at(line).start;
                let links = p.shown(line, false).links;
                match links.iter().find(|l| l.0.contains(&at)).or(links.first()).map(|l| l.1.clone()) {
                    Some(to) => self.follow_link(to),
                    None => self.say("There is no link in this line"),
                }
            }
            Do::Links => self.palette_links(),
            Do::Back => self.go_back(),
            Do::Clock => {
                let p = self.page();
                let line = p.line_of(p.lead());
                self.clock_in(line);
            }
            Do::Markdown | Do::Web | Do::Plain => {
                self.settle_now();
                let to = match d {
                    Do::Markdown => "md",
                    Do::Web => "html",
                    _ => "txt",
                };
                let _ = self.wishes.send(Wish::Send { note: self.front(), to: to.into() });
            }
            Do::Bigger => self.size(self.taste.size * 1.1),
            Do::Smaller => self.size(self.taste.size / 1.1),
            Do::Usual => self.size(self.given),
            Do::Step(by) => self.hold_step(by),
            Do::Aim => {
                let p = self.page();
                let line = p.line_of(p.lead());
                self.aim(line);
            }
        }
    }
    fn cut(&mut self) {
        if let Some(f) = self.field() {
            let t = f.picked();
            if !t.is_empty() {
                f.act(Act::Erase(To::Left));
                self.copy(t);
            }
            return;
        }
        let id = self.front();
        if !self.may_change(&id) {
            return;
        }
        let t = self.picked();
        let p = self.page();
        if p.ink.carets().iter().all(|c| c.at == c.from) {
            let l = p.line_of(p.lead());
            let at = p.at(l).start;
            self.act(Act::Line(at));
        }
        self.copy(t);
        self.act(Act::Erase(To::Left));
    }
    /// Keeps a picture of the notes, to fade from it to what comes next.
    pub(crate) fn remember(&mut self) {
        if self.taste.still || self.grid.is_some() || self.away.is_some() || self.w < 1.0 {
            return;
        }
        // Colours fade by themselves, and a picture would keep the old ones.
        if self.fade.is_some() {
            return;
        }
        let (w, h) = (self.w, self.h);
        let s = self.raster(w, h, |a, pen| a.near(pen));
        let mut going = Spring::new(1.0, (0.26, 0.0), 0.004);
        going.go(0.0);
        self.was = Some((Arc::new(Sheet::flat(s.0, s.1, s.2)), going));
    }
    fn size(&mut self, to: f32) {
        if to != self.taste.size {
            self.remember();
        }
        self.taste.size = to.clamp(0.6, 2.6);
        let id = self.front();
        self.open(&id);
        if let Some(p) = self.pages.get_mut(&id) {
            p.follow(&mut self.words);
        }
    }
}
