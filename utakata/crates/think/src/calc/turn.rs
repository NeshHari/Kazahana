//! "in", "to" and "as": a value in another unit, currency, form or place. And days: later, earlier
//! and how long between two.
use super::{
    Got, Stop, Val, Work, ahead,
    amounts::{Q, Shown, begun, called, in_money, paid, quantity, seconds},
    moment, say,
};
use crate::{
    dates::{self, Day},
    num::{self, Num, int, ratio},
    tok::T,
    units::{self, DATA, Dim, LENGTH, MONEY, NONE, SPEED, TIME, U, WORKDAYS, units},
    zones,
};
use num_traits::{Signed, ToPrimitive, Zero};

impl Work<'_, '_> {
    pub(super) fn named(&self, unit: &str) -> Got<U> {
        units().named(unit).ok_or(Stop::Bad)
    }
    pub(super) fn later(&self, d: Day, q: &Q, less: bool) -> Got<Day> {
        let sign = if less { -1 } else { 1 };
        let whole = |n: &Num| n.is_integer().then(|| n.to_i64()).flatten().filter(|n| n.abs() < dates::FAR);
        let far = || Stop::Say("That is too far away".into());
        let mut out = Day { free: false, ..d };
        if q.dim == WORKDAYS {
            out.n = dates::working(d.n, sign * whole(&q.n).ok_or(Stop::Bad)?);
        } else if q.dim != TIME {
            return say("Only days or hours can be added to a date or a time");
        } else if let Some((by, days)) = calendar(q) {
            out.n = dates::months(d.n, sign * by) + sign * days;
        } else {
            let s = seconds(q)?;
            if d.second.is_none() && s % 86400 == 0 {
                out.n += sign * s / 86400;
            } else {
                let (from, w) = (d.n * 86400 + d.second.unwrap_or(0), self.env.world());
                // Hours are real ones, also in the night when the clocks change. Days go by the calendar.
                let t = if q.unit.is_some_and(|u| u.a.size >= int(86400)) {
                    from + sign * s
                } else {
                    let at = moment(w, from) + sign * s;
                    at + ahead(w, at)
                };
                out.n = t.div_euclid(86400);
                out.second = Some(t.rem_euclid(86400));
            }
        }
        if out.n.abs() > dates::FAR {
            return Err(far());
        }
        Ok(out)
    }
    /// From `a` to `b`. If one has no year, it gets the one that fits the other. Hours are real ones, one fewer or
    /// more where the clocks change between the two; `days` are those of the calendar.
    pub(super) fn between(&self, mut a: Day, mut b: Day, days: bool) -> Got<Q> {
        if a.free {
            a.n = dates::nearest(a.n, b.n, true);
        } else if b.free {
            b.n = dates::nearest(b.n, a.n, false);
        }
        // "28 Mar to 29 Mar in hours".
        let asked = match (self.peek(), self.next_is(1)) {
            (Some(T::Op("in" | "to" | "as")), Some(T::Unit(u))) if u[0].dim == TIME => Some(u[0].size < int(86400)),
            _ => None,
        };
        if (a.second, b.second) == (None, None) && asked != Some(true) {
            return Ok(Q::of(int(b.n - a.n), self.named("day")?));
        }
        let at = |d: Day| {
            let here = d.n * 86400 + d.second.unwrap_or(0);
            if days || asked == Some(false) { here } else { moment(self.env.world(), here) }
        };
        Ok(Q::of(ratio(at(b) - at(a), 3600), self.named("hour")?))
    }

    /// What a time here is over there.
    pub(super) fn there(&self, p: zones::Place, v: Val) -> Got<Val> {
        let (day, w) = (self.today(), self.env.world());
        // How far their clock is ahead of ours, at this time here.
        let ahead = |here: i64| {
            let at = moment(w, here);
            fits(p, at)?;
            zones::offset(p, at).map(|o| at + o - here).ok_or(Stop::Bad)
        };
        Ok(match v {
            Val::Clock(c) => Val::Clock(c + ahead(day * 86400 + c)?),
            Val::Day(d) => {
                let s = d.second.unwrap_or_else(|| self.now().rem_euclid(86400));
                let t = s + ahead(d.n * 86400 + s)?;
                Val::Day(Day { n: d.n + t.div_euclid(86400), second: Some(t.rem_euclid(86400)), ..d })
            }
            Val::Q(_) | Val::Text(..) => return Err(Stop::Bad),
        })
    }
    /// A place comes `n` tokens on, and "in" or "to" another place after it.
    pub(super) fn place_after(&self, n: usize) -> bool {
        matches!(
            (self.next_is(n), self.next_is(n + 1), self.next_is(n + 2)),
            (Some(T::Place(_)), Some(T::Op("in" | "to" | "as")), Some(T::Place(_)))
        )
    }
    /// What comes after "in".
    pub(super) fn turn(&mut self, v: Val) -> Got<Val> {
        // "now in Tokyo in Berlin": only the last place counts, as the time in between is not one of ours.
        while self.place_after(0) {
            self.i += 2;
        }
        if let Some(T::Place(p)) = self.peek() {
            let p = *p;
            self.i += 1;
            return self.there(p, v);
        }
        if let Val::Day(d) = v {
            // "Friday in 2 weeks", "24 Dec to 3 Jan".
            return match self.product(None)? {
                Val::Q(q) => Ok(Val::Day(self.later(d, &q, false)?)),
                Val::Day(e) => Ok(Val::Q(self.between(d, e, false)?)),
                Val::Clock(_) | Val::Text(..) => Err(Stop::Bad),
            };
        }
        // "7:45 in hours".
        let v = match (v, self.peek()) {
            (Val::Clock(a), Some(T::Unit(u))) if u[0].dim == TIME => Val::Q(Q::of(int(a), self.named("second")?)),
            (v, _) => v,
        };
        if let Val::Clock(a) = v {
            // "22:00 to 6:00" goes past midnight.
            let Val::Clock(b) = self.product(None)? else { return Err(Stop::Bad) };
            return self.span(Val::Clock(a), Val::Clock(b), false);
        }
        let q = quantity(v)?;
        match self.peek() {
            Some(T::Op("%")) => {
                self.i += 1;
                if q.dim != NONE {
                    return say("Only a number can be a percentage");
                }
                return Ok(Val::Q(Q { share: true, form: Some("%"), ..q }));
            }
            Some(T::Base(b)) => {
                let b = *b;
                self.i += 1;
                if q.dim != NONE {
                    return say("Only a number can be written like that");
                }
                if matches!(b, "hex" | "binary" | "octal") && (!q.n.is_integer() || q.n.numer().bits() > 256) {
                    return say("Only a whole number can be written like that");
                }
                return Ok(Val::Q(Q { share: b == "%", form: (b != "decimal").then_some(b), ..q }));
            }
            _ => {}
        }
        // "5 km in 24:30" is a pace, "300 km in 3 h" a speed.
        if let Some(T::Lap(s, short)) = self.peek() {
            let (s, short) = (*s, *short);
            if q.dim != LENGTH || !q.n.is_positive() || s == 0 {
                return Err(Stop::Bad);
            }
            self.i += 1;
            // Minutes and seconds, unless nobody is that fast: then hours and minutes.
            let fast = |s: i64| num::float(&q.n) / s as f64;
            let s = if short && fast(s) > 10. && (1. ..=16.).contains(&fast(s * 60)) { s * 60 } else { s };
            if fast(s) > 16. {
                return Err(Stop::Bad);
            }
            let b = self.named(if q.unit.is_some_and(|u| u.a.one == "mile") { "mile" } else { "km" })?;
            let mut dim = NONE;
            (dim[0], dim[1]) = (-1, 1);
            return Ok(Val::Q(Q {
                n: int(s) / q.n,
                dim,
                unit: Some(Shown { a: self.named("minute")?, b: Some(b) }),
                code: None,
                share: false,
                form: None,
                asked: true,
            }));
        }
        if matches!(self.peek(), Some(T::Num(_))) && !self.t[self.i].gap {
            let rate = q.dim[1] == -1 && q.dim != SPEED;
            if !(rate || q.dim == LENGTH || q.dim == DATA || q.dim == MONEY || q.dim == NONE) {
                return Err(Stop::Bad);
            }
            let Some(T::Num(n)) = self.peek().cloned() else { return Err(Stop::Bad) };
            self.i += 1;
            if !matches!(self.peek(), Some(T::Unit(_))) {
                return Err(Stop::Bad);
            }
            let b = self.measured(n)?;
            if b.dim != TIME {
                return Err(Stop::Bad);
            }
            // "1250 EUR/month in a year" is all of it, "5000 EUR in 12 months per month" a part.
            if rate {
                if let Some(Shown { a, b: None }) = b.unit {
                    paid(&q, &a.size)?;
                }
                return self.by(q, b).map(Val::Q);
            }
            if matches!(q.dim, MONEY | NONE) && !(self.is("/") && matches!(self.next_is(1), Some(T::Unit(_)))) {
                return Err(Stop::Bad);
            }
            return self.into(q, b).map(Val::Q);
        }
        let Some(T::Unit(all)) = self.peek() else { return Err(Stop::Bad) };
        let all = *all;
        self.i += 1;
        // "in feet and inches", "in h and min": always shown in parts.
        let mut parts = false;
        let mut k = self.i;
        if k < self.end && self.t[k].t == T::Op("and") {
            k += 1;
        }
        if k < self.end
            && let T::Unit(small) = self.t[k].t
            && small[0].dim == all[0].dim
        {
            self.i = k + 1;
            parts = true;
        }
        let mut to: Vec<Shown> = all.iter().map(|a| Shown { a, b: None }).collect();
        if self.is("/")
            && let Some(T::Unit(below)) = self.next_is(1)
        {
            let below = *below;
            self.i += 2;
            to = all.iter().flat_map(|a| below.iter().map(|b| Shown { a, b: Some(*b) })).collect();
        }
        let flip = |d: Dim| d.map(|x| -x);
        let Some(u) = to
            .iter()
            .find(|u| u.dim() == q.dim)
            .or_else(|| to.iter().find(|u| u.dim() == flip(q.dim) && q.dim != NONE))
        else {
            if q.dim == NONE {
                return say(format!("{} is only a number", num::seen(&q.n, &self.env.world().ways)));
            }
            return say(begun(format!("{} cannot be turned into {}", called(&q), units::kind(to[0].dim()))));
        };
        let code = u.a.code.or(u.b.and_then(|b| b.code));
        let mut q = in_money(q, code, self.env)?;
        if u.dim() != q.dim {
            if q.n.is_zero() {
                return say("Nothing can be divided by 0");
            }
            q.n = q.n.recip();
            q.dim = u.dim();
        }
        Ok(Val::Q(Q {
            unit: Some(*u),
            code: code.or(q.code),
            share: false,
            form: parts.then_some("parts"),
            asked: true,
            ..q
        }))
    }
}

/// "3pm CET" in July: there the clocks show CEST, and nobody can tell which of the two was meant.
pub(super) fn fits(p: zones::Place, at: i64) -> Got<()> {
    match zones::other(p, at) {
        None => Ok(()),
        Some(now) => say(format!("It is {now} there then, not {}", p.0.to_uppercase())),
    }
}
/// "2 months", "1 year 6 months", "1 month 3 days": in calendar months, and days.
fn calendar(q: &Q) -> Option<(i64, i64)> {
    const MONTH: i64 = 2_629_746;
    if !matches!(q.unit.map(|u| &u.a.one[..]), Some("month" | "year")) || !q.n.is_integer() {
        return None;
    }
    let n = q.n.to_i64()?;
    let (by, left) = (n / MONTH, n % MONTH);
    (left % 86400 == 0 && by.abs() < dates::FAR).then_some((by, left / 86400))
}
