//! The rules a sum is read by, from the loosest (`+`) to the tightest (a number and its unit). Each
//! works out its part at once.
use super::{
    Got, Stop, Val, Work, ahead,
    amounts::{Q, Shown, alike, apart, factorial, in_money, paid, quantity, raised, seconds, tamed},
    say,
    turn::fits,
};
use crate::{
    dates::{self, Day},
    num::{Num, int, ratio},
    tok::T,
    units::{Dim, MONEY, NONE, SPEED, TIME, U, WORKDAYS, once, units, usual},
    zones,
};
use num_traits::{One, Signed, Zero};

/// Hertz, turns a minute.
const OFTEN: Dim = [0, -1, 0, 0, 0, 0, 0, 0];
pub(super) const NO_HEAT: &str = "A temperature cannot be multiplied";

impl Work<'_, '_> {
    pub(super) fn all(&mut self) -> Got<Val> {
        // "5 is what % of 20", "5 as % of 20".
        if let Some(k) = (1..self.end).find(|k| {
            self.t[*k].t == T::Op("%")
                && matches!(self.t[k - 1].t, T::Word("what" | "a") | T::Op("as"))
                && self.t.get(k + 1).is_some_and(|t| t.t == T::Op("of"))
        }) {
            let end = self.end;
            self.end = (1..k)
                .find(|j| self.t[*j..k].iter().all(|t| matches!(t.t, T::Word("is" | "what" | "a") | T::Op("as"))))
                .unwrap_or(k);
            let a = quantity(self.sum()?)?;
            if self.i < self.end {
                return Err(Stop::Bad);
            }
            (self.i, self.end) = (k + 2, end);
            let b = quantity(self.sum()?)?;
            if self.i < self.end {
                return Err(Stop::Bad);
            }
            return self.part(a, b).map(Val::Q);
        }
        let v = self.sum()?;
        if self.i < self.end {
            return Err(Stop::Bad);
        }
        Ok(v)
    }
    fn part(&mut self, a: Q, b: Q) -> Got<Q> {
        if a.dim != b.dim {
            return apart(&a, &b);
        }
        Ok(Q { share: true, form: Some("%"), unit: None, code: None, ..self.into(a, b)? })
    }

    // "+", "-" and "in": from left to right, so that "10 ft to m + 5 m" turns first and adds then.
    fn sum(&mut self) -> Got<Val> {
        let mut v = self.product(None)?;
        loop {
            // "8:30 - 12:00 + 13:00 - 17:15": two spans, not a time an hour before the last.
            if matches!(&v, Val::Q(q) if q.dim == TIME)
                && matches!(self.peek(), Some(T::Op("+" | "and" | ",")))
                && matches!(self.next_is(1), Some(T::Clock(_)))
                && matches!(self.next_is(2), Some(T::Op("-" | "to")))
                && matches!(self.next_is(3), Some(T::Clock(_)))
                && !matches!(self.next_is(4), Some(T::Place(_)))
            {
                self.i += 1;
                let a = self.product(None)?;
                let to = self.is("to");
                self.i += 1;
                let b = self.product(None)?;
                let b = if to { self.span(a, b, false)? } else { self.add(a, b, true)? };
                v = self.add(v, b, false)?;
                continue;
            }
            v = if self.take("+")
                || self.is("and") && {
                    self.i += 1;
                    true
                } {
                let b = self.product(None)?;
                self.add(v, b, false)?
            } else if self.take("-") {
                let b = self.product(None)?;
                self.add(v, b, true)?
            } else if matches!(self.peek(), Some(T::Op("in" | "to" | "as"))) {
                self.i += 1;
                let v = self.turn(v)?;
                if matches!(self.peek(), Some(T::Op("*" | "/"))) { self.product(Some(v))? } else { v }
            } else {
                return Ok(v);
            };
        }
    }
    fn add(&mut self, a: Val, b: Val, less: bool) -> Got<Val> {
        let sign = |n: i64| if less { -n } else { n };
        Ok(match (a, b) {
            (Val::Q(a), Val::Q(b)) => {
                if b.share && !a.share {
                    let by = if less { Num::one() - &b.n } else { Num::one() + &b.n };
                    return Ok(Val::Q(tamed(a.times(&by))?));
                }
                if a.dim != b.dim {
                    return apart(&a, &b);
                }
                let (a, b) = alike(a, b, self.env)?;
                // The number added is a difference: 10 °F more is 5.6 °C more.
                if a.heat() {
                    let size = |q: &Q| q.unit.map_or_else(Num::one, |u| u.size());
                    let (x, y) = (a.seen(), b.seen() * size(&b) / size(&a));
                    return Ok(Val::Q(tamed(a.with(if less { x - y } else { x + y }))?));
                }
                let n = if less { &a.n - &b.n } else { &a.n + &b.n };
                Val::Q(tamed(Q {
                    n,
                    unit: a.unit.or(b.unit),
                    share: a.share && b.share,
                    form: a.form.filter(|f| *f == "%" && b.share),
                    asked: false,
                    ..a
                })?)
            }
            (Val::Day(d), Val::Q(q)) => Val::Day(self.later(d, &q, less)?),
            (Val::Q(q), Val::Day(d)) if !less => Val::Day(self.later(d, &q, false)?),
            // "5 Jan - 10 Feb" is from the one to the other, "24 Dec - 1 Dec" takes the one from the other, and
            // "28 Dec - 3 Jan" is the shorter way.
            (Val::Day(a), Val::Day(b)) if less && a.free && b.free && a.second.is_none() && b.second.is_none() => {
                let (on, back) = (self.between(a, b, false)?, self.between(b, a, false)?);
                let in_year = |d: &Day| (dates::date(d.n).1, dates::date(d.n).2);
                let forth = in_year(&a) <= in_year(&b) || on.n < back.n;
                Val::Q(if forth { on } else { back })
            }
            (Val::Day(a), Val::Day(b)) if less => {
                let q = self.between(b, a, false)?;
                Val::Q(if q.n.is_negative() { self.between(a, b, false)? } else { q })
            }
            // "8:00 - 17:00" is from the one to the other. Turned round it is the shorter way: "22:00 - 6:00" goes past
            // midnight, and "17:30 - 9:15" takes the one from the other.
            (Val::Clock(a), Val::Clock(b)) if less => {
                let d = if a <= b { b - a } else { (a - b).min(86400 - a + b) };
                Val::Q(Q::of(ratio(d, 3600), self.named("hour")?))
            }
            (Val::Clock(a), Val::Q(q)) if q.dim == TIME => Val::Clock(a + sign(seconds(&q)?)),
            (Val::Q(q), Val::Clock(a)) if q.dim == TIME && !less => Val::Clock(a + seconds(&q)?),
            (Val::Text(..), _) | (_, Val::Text(..)) => return Err(Stop::Bad),
            (Val::Q(_), _) | (_, Val::Q(_)) => return say("Only days or hours can be added to a date or a time"),
            _ => return Err(Stop::Bad),
        })
    }

    fn starts(&self, by: usize) -> bool {
        matches!(self.next_is(by), Some(t) if !matches!(t, T::Op(o) if *o != "(") && !matches!(t, T::Word(_) | T::Base(_)))
    }

    /// The hours in "6 h a day for" and "6 h/day *".
    fn small(&self) -> Option<U> {
        let rate = self.i > 3 && self.t[self.i - 3].t == T::Op("/") && matches!(self.t[self.i - 2].t, T::Unit(_));
        self.unit(self.i.checked_sub(4).filter(|_| rate)?).ok().filter(|u| u.dim == TIME)
    }

    pub(super) fn product(&mut self, first: Option<Val>) -> Got<Val> {
        let mut v = match first {
            Some(v) => v,
            None => self.sign()?,
        };
        loop {
            if self.take("*") {
                let small = self.small();
                let (a, b) = (quantity(v)?, quantity(self.sign()?)?);
                // "38.5 hours x $21.50": a price for each, as with "at".
                let each = b.dim == MONEY
                    && a.dim != NONE
                    && a.dim[5] == 0
                    && a.dim[1] >= 0
                    && !a.heat()
                    && !self.is("/")
                    && !self.is("*");
                v = Val::Q(match small {
                    _ if each => tamed(b.times(&a.seen()))?,
                    // "40 h/week * 4 weeks" is in hours.
                    Some(u) if a.dim == NONE && b.dim == TIME => {
                        Q { unit: Some(Shown { a: u, b: None }), asked: true, ..self.by(a, b)? }
                    }
                    _ => self.by(a, b)?,
                });
            }
            // "1250 EUR a month for 18 months", "120 W for 6 h".
            else if self.word("for") {
                // "6 h a day for 5 days" is in hours.
                let small = self.small();
                let (a, b) = (quantity(v)?, quantity(self.sign()?)?);
                if b.dim != TIME || a.dim[1] >= 0 && !(small.is_some() && a.dim == NONE) {
                    return Err(Stop::Bad);
                }
                let q = self.by(a, b)?;
                v = Val::Q(match small {
                    Some(a) if q.dim == TIME => Q { unit: Some(Shown { a, b: None }), asked: true, ..q },
                    _ => q,
                });
            }
            // "1250 EUR a month per year": the same for another time.
            else if self.is("/")
                && matches!(&v, Val::Q(q) if q.dim[1] == -1 && q.dim != SPEED && matches!(q.unit, None | Some(Shown { b: Some(_), .. })))
                && matches!(self.next_is(1), Some(T::Unit(u)) if u[0].dim == TIME)
                && !matches!(self.next_is(2), Some(T::Op("^" | "²" | "³")))
            {
                let q = quantity(v)?;
                let to = self.unit(self.i + 1)?;
                paid(&q, &to.size)?;
                self.i += 2;
                let a = q.unit.map(|u| u.a).or_else(|| q.code.and_then(|c| units().named(c)));
                v = Val::Q(match a {
                    Some(a) => Q { unit: Some(Shown { a, b: Some(to) }), share: false, form: None, asked: false, ..q },
                    None => return Err(Stop::Bad),
                });
            } else if self.take("at") {
                // "3 days at 80 EUR": 3 times 80, unless the price has a unit of its own, as in 80
                // EUR/day.
                let (a, b) = (quantity(v)?, quantity(self.sign()?)?);
                // "200000 at 4% over 30 years" is no product: that is interest.
                if b.share && self.t[..self.end].iter().any(|t| matches!(t.t, T::Unit(u) if u[0].dim == TIME)) {
                    return Err(Stop::Bad);
                }
                // "520 km at 110 km/h", "50 GB at 100 Mbit/s": how long that takes.
                let long =
                    a.dim != NONE && b.dim[1] == -1 && (0..8).all(|k| a.dim[k] == if k == 1 { 0 } else { b.dim[k] });
                // "RTX 5060 at 144 Hz": nothing is so many times as fast.
                if a.dim == NONE && (b.dim == SPEED || b.dim == OFTEN && b.unit.is_some_and(|u| u.b.is_none())) {
                    return Err(Stop::Bad);
                }
                // "2 kg at 3.50" is a price as well, without its currency.
                let per = self.is("/") && matches!(self.next_is(1), Some(T::Unit(_)));
                let price = b.dim == NONE && !b.share && a.dim != NONE && !per;
                v = Val::Q(if (b.dim == MONEY || price) && a.dim != MONEY {
                    tamed(b.times(&a.seen()))?
                } else if long {
                    self.into(a, b)?
                } else {
                    self.by(a, b)?
                });
            } else if self.take("/") {
                // "10% over 200" is no division.
                if self.t[self.i - 1].at.len() == 4 && matches!(&v, Val::Q(q) if q.share) {
                    return Err(Stop::Bad);
                }
                let b = self.sign()?;
                v = Val::Q(self.into(quantity(v)?, quantity(b)?)?);
            } else if self.is("%") || self.is("mod") {
                // "20% von 80", "20% 80": a share of something, said in words that are not known here, and no remainder.
                if let (Some(t), Some(next)) = (self.t[..self.i].last(), self.t[..self.end].get(self.i + 1)) {
                    let sign = &self.t[self.i].at;
                    if next.gap || sign.len() == 1 && t.at.end == sign.start && sign.end < next.at.start {
                        return Err(Stop::Bad);
                    }
                }
                self.i += 1;
                let (a, b) = (quantity(v)?, quantity(self.sign()?)?);
                if a.dim != b.dim {
                    return apart(&a, &b);
                }
                let b = in_money(b, a.code, self.env)?;
                if b.n.is_zero() {
                    return say("Nothing can be divided by 0");
                }
                v = Val::Q(Q { n: &a.n - &b.n * (&a.n / &b.n).trunc(), share: false, form: None, asked: false, ..a });
            } else if self.is("of") {
                self.i += 1;
                let (a, b) = (quantity(v)?, quantity(self.sign()?)?);
                // "18% of 64" and "1/2 of 90" take a part; "5 of 20" is asked as a share.
                v = Val::Q(if a.share || a.dim == NONE && a.n.abs() < Num::one() {
                    self.by(a, b)?
                } else {
                    self.part(a, b)?
                });
            } else if matches!(&v, Val::Q(q) if q.share) && (self.is("off") || self.is("on")) {
                let less = self.is("off");
                self.i += 1;
                let (a, b) = (quantity(v)?, quantity(self.sign()?)?);
                v = Val::Q(tamed(b.times(&if less { Num::one() - a.n } else { Num::one() + a.n }))?);
            }
            // "2 (3 + 4)", "2 pi", "(1 + 2)(3 + 4)", "2 sqrt 9".
            else if self.starts(0)
                && !self.t[self.i].gap
                // "rent food" is not the one times the other.
                && !matches!((&self.t[self.i - 1].t, self.peek()), (T::Name(_), Some(T::Name(_))))
                && !matches!(self.peek(), Some(T::Unit(_) | T::Num(_) | T::Day(_) | T::Clock(_) | T::Place(_)))
            {
                let b = self.power()?;
                v = Val::Q(self.by(quantity(v)?, quantity(b)?)?);
            } else {
                return Ok(v);
            }
        }
    }
    pub(super) fn by(&mut self, a: Q, b: Q) -> Got<Q> {
        if a.heat() || b.heat() {
            return say(NO_HEAT);
        }
        if a.dim == NONE {
            return tamed(b.times(&a.n));
        }
        if b.dim == NONE {
            return tamed(a.times(&b.n));
        }
        let b = in_money(b, a.code, self.env)?;
        self.joined(&a, &b, a.n.clone() * &b.n, 1)
    }
    pub(super) fn into(&mut self, a: Q, b: Q) -> Got<Q> {
        if b.n.is_zero() {
            return say("Nothing can be divided by 0");
        }
        if b.dim == NONE {
            return tamed(a.times(&b.n.recip()));
        }
        if a.heat() || b.heat() {
            return say("A temperature cannot be divided");
        }
        let b = in_money(b, a.code, self.env)?;
        let q = self.joined(&a, &b, &a.n / &b.n, -1)?;
        // "10000 EUR / 300 EUR per month" is so many months.
        Ok(match b.unit {
            Some(Shown { b: Some(t), .. }) if q.dim == TIME && t.size >= int(86400) => {
                Q { unit: Some(Shown { a: t, b: None }), ..q }
            }
            _ => q,
        })
    }
    fn joined(&self, a: &Q, b: &Q, n: Num, sign: i8) -> Got<Q> {
        let mut dim = a.dim;
        for (d, x) in dim.iter_mut().zip(b.dim) {
            *d = d.checked_add(sign * x).filter(|d| d.abs() < 60).ok_or(Stop::Bad)?;
        }
        let code = a.code.or(b.code).filter(|_| dim[5] != 0);
        let unit = match (a.unit, b.unit) {
            (Some(Shown { a, b: None }), Some(Shown { a: b, b: None }))
                if sign < 0 && dim != NONE && dim != MONEY && usual(dim).is_empty() =>
            {
                Some(Shown { a, b: Some(b) })
            }
            // "3000 / day".
            (None, Some(Shown { a: b, b: None })) if sign < 0 && a.dim == NONE && b.dim == TIME => {
                Some(Shown { a: once(), b: Some(b) })
            }
            _ => None,
        };
        tamed(Q { n, dim, unit, code, share: false, form: None, asked: false })
    }

    fn sign(&mut self) -> Got<Val> {
        self.deep += 1;
        if self.deep > 60 {
            return Err(Stop::Bad);
        }
        // "2x - 1": behind a sign the minus of a number stands right before it, as in "2 * -1".
        let loose = |i: usize| self.t.get(i + 1).is_some_and(|t| t.at.start > self.t[i].at.end);
        if self.is("-") && loose(self.i) && self.i > 0 && matches!(self.t[self.i - 1].t, T::Op("*" | "/")) {
            return Err(Stop::Bad);
        }
        let v = if self.take("-") {
            let q = quantity(self.sign()?)?;
            Val::Q(Q { share: q.share, form: q.form.filter(|f| *f == "%"), ..q.times(&int(-1)) })
        }
        // A plus belongs to a number only where a value begins: "2x + 1" is not 2 times 1, nor "five + 3" three.
        else if self.is("+") {
            let first = self.i.checked_sub(1).is_none_or(|k| matches!(self.t[k].t, T::Op("(" | ",")));
            if !first || self.t[self.i].gap {
                return Err(Stop::Bad);
            }
            self.i += 1;
            self.sign()?
        } else {
            self.power()?
        };
        self.deep -= 1;
        Ok(v)
    }
    fn power(&mut self) -> Got<Val> {
        let v = self.after()?;
        if !self.take("^") {
            return Ok(v);
        }
        let by = quantity(self.sign()?)?;
        if by.dim != NONE {
            return Err(Stop::Bad);
        }
        Ok(Val::Q(raised(quantity(v)?, &by.n)?))
    }
    fn after(&mut self) -> Got<Val> {
        let mut v = self.atom()?;
        loop {
            if self.take("!") {
                v = Val::Q(factorial(&quantity(v)?)?);
            } else if self.take("²") {
                v = Val::Q(raised(quantity(v)?, &int(2))?);
            } else if self.take("³") {
                v = Val::Q(raised(quantity(v)?, &int(3))?);
            }
            // "10 % 3" is the remainder, "10%" and "10% + 3" are shares.
            else if self.is("%")
                && matches!(&v, Val::Q(q) if q.dim == NONE)
                && (!self.starts(1) || matches!(self.next_is(1), Some(T::Unit(_))))
            {
                self.i += 1;
                v = Val::Q(Q { share: true, ..Q::number(quantity(v)?.n / int(100)) });
            }
            // "(2 + 3) km" and "2 pi m".
            else if let (Val::Q(q), Some(T::Unit(_))) = (&v, self.peek())
                && q.dim == NONE
                && !q.share
                && !self.t[self.i].gap
            {
                let n = q.n.clone();
                v = Val::Q(self.measured(int(1))?.times(&n));
            }
            // "3 weeks ago", "2 days before Friday".
            else if let (Val::Q(q), Some(T::Word(w @ ("ago" | "from" | "after" | "before")))) = (&v, self.peek())
                && (q.dim == TIME || q.dim == WORKDAYS)
            {
                let (q, w) = (q.clone(), *w);
                self.i += 1;
                let less = w == "ago" || w == "before";
                let from = if w == "ago" { self.start(&q) } else { self.after()? };
                v = self.add(from, Val::Q(q), less)?;
            } else {
                return Ok(v);
            }
        }
    }
    /// Where to count from: today for days, now for hours.
    fn start(&self, q: &Q) -> Val {
        let now = self.now();
        let small = q.dim == TIME
            && !(&q.n / int(86400)).is_integer()
            && !matches!(q.unit.map(|u| &u.a.one[..]), Some("month" | "year"));
        Val::Day(Day { second: small.then(|| now.rem_euclid(86400)), ..Day::on(self.today()) })
    }

    /// "5 ft 7 in", "3 h 20 min": smaller units that follow belong to it.
    pub(super) fn measured(&mut self, n: Num) -> Got<Q> {
        let mut last = self.unit(self.i)?;
        self.i += 1;
        let mut v = Q::of(n, last);
        if last.zero.is_some() || last.code.is_some() {
            return tamed(v);
        }
        loop {
            let k = if self.is("and") { 1 } else { 0 };
            let (Some(T::Num(m)), Some(T::Unit(_))) = (self.next_is(k), self.next_is(k + 1)) else { break };
            let m = m.clone();
            if self.t[self.i + k].gap {
                break;
            }
            let u = self.unit(self.i + k + 1)?;
            if u.dim != last.dim || u.size >= last.size {
                break;
            }
            v.n += m * &u.size;
            self.i += k + 2;
            last = u;
        }
        tamed(v)
    }
    /// "80 EUR/h" is one measure, also behind a sign: "5 h at 42 USD/hour", "80 km / 50 km/h".
    fn bound(&mut self, q: Q) -> Got<Q> {
        // "10000 / 300 per month": without a unit only the word binds.
        let tight = q.dim != NONE || self.i < self.end && self.t[self.i].at.len() == 3;
        if q.heat()
            || !tight
            || !self.is("/")
            || !matches!(self.next_is(1), Some(T::Unit(_)))
            || matches!(self.next_is(2), Some(T::Op("^" | "²" | "³")))
        {
            return Ok(q);
        }
        let below = Q::of(int(1), self.unit(self.i + 1)?);
        self.i += 2;
        self.into(q, below)
    }
    fn atom(&mut self) -> Got<Val> {
        let Some(t) = self.peek().cloned() else { return Err(Stop::Bad) };
        let here = self.i;
        self.i += 1;
        match t {
            T::Num(n) => {
                if matches!(self.peek(), Some(T::Unit(_))) && !self.t[self.i].gap {
                    let q = self.measured(n)?;
                    return self.bound(q).map(Val::Q);
                }
                self.bound(Q::number(n)).map(Val::Q)
            }
            T::Const(n) => Ok(Val::Q(Q::number(n))),
            T::Unit(_) => {
                let u = self.unit(here)?;
                // "$30" and "usd 30"; "km" alone means one of them.
                if u.code.is_some()
                    && let Some(T::Num(n)) = self.peek()
                {
                    let n = n.clone();
                    self.i += 1;
                    let q = tamed(Q::of(n, u))?;
                    return self.bound(q).map(Val::Q);
                }
                if (u.dim == TIME || u.dim == WORKDAYS)
                    && matches!(self.peek(), Some(T::Word("until" | "since" | "between" | "from") | T::Op("to")))
                {
                    return Ok(Val::Q(self.count(u)?));
                }
                Ok(Val::Q(Q::of(int(1), u)))
            }
            T::Fun(f) => {
                let mut args = vec![];
                if self.take("(") {
                    args.push(self.sum()?);
                    while self.take(",") {
                        args.push(self.sum()?);
                    }
                    // The last bracket may not be typed yet.
                    if !self.take(")") && self.i < self.end {
                        return Err(Stop::Bad);
                    }
                } else {
                    self.deep += 1;
                    if self.deep > 60 {
                        return Err(Stop::Bad);
                    }
                    args.push(self.power()?);
                    self.deep -= 1;
                }
                let args = args.into_iter().map(quantity).collect::<Got<Vec<Q>>>()?;
                Ok(Val::Q(self.call(f, args)?))
            }
            T::Op("(") => {
                let v = self.sum()?;
                if !self.take(")") && self.i < self.end {
                    return Err(Stop::Bad);
                }
                Ok(v)
            }
            // "in 3 weeks".
            T::Op("in") if here == 0 => {
                let q = quantity(self.product(None)?)?;
                // "in 1914-1918".
                if q.dim == NONE {
                    return Err(Stop::Bad);
                }
                let from = self.start(&q);
                self.add(from, Val::Q(q), false)
            }
            T::Word("until" | "since") => {
                self.i = here;
                let u = self.named("day")?;
                Ok(Val::Q(self.count(u)?))
            }
            T::Word("time") => {
                if self.word("until") {
                    self.i -= 1;
                    let u = self.named("hour")?;
                    Ok(Val::Q(Q { asked: false, form: Some("parts"), ..self.count(u)? }))
                } else {
                    Ok(Val::Clock(self.now().rem_euclid(86400)))
                }
            }
            T::Word("from" | "between") => {
                let a = self.product(None)?;
                if !matches!(self.peek(), Some(T::Op("to" | "and") | T::Word("until"))) {
                    return Err(Stop::Bad);
                }
                self.i += 1;
                let b = self.product(None)?;
                self.span(a, b, false)
            }
            T::Day(d) => {
                if d.second.is_none()
                    && let Some(T::Clock(c)) = self.peek()
                {
                    let c = *c;
                    self.i += 1;
                    // "Monday 10:00 London".
                    if let Some(T::Place(p)) = self.peek() {
                        let at = zones::moment(*p, d.n, c).ok_or(Stop::Bad)?;
                        fits(*p, at)?;
                        let at = at + ahead(self.env.world(), at);
                        self.i += 1;
                        self.word("time");
                        return Ok(Val::Day(Day { n: at.div_euclid(86400), second: Some(at.rem_euclid(86400)), ..d }));
                    }
                    return Ok(Val::Day(Day { n: d.n + c / 86400, second: Some(c % 86400), ..d }));
                }
                Ok(Val::Day(d))
            }
            T::Clock(c) => {
                // "9:40 in Tokyo in Berlin" means 9:40 there, as "9:40 Tokyo in Berlin" does.
                if self.peek() == Some(&T::Op("in")) && self.place_after(1) {
                    self.i += 1;
                }
                if let Some(T::Place(p)) = self.peek() {
                    // "15:00 Tokyo" is a time there; the answer is the time here.
                    let p = *p;
                    self.i += 1;
                    let day = self.today();
                    let at = zones::moment(p, day, c).ok_or(Stop::Bad)?;
                    fits(p, at)?;
                    // "16:30 Berlin time".
                    self.word("time");
                    return Ok(Val::Clock(at + ahead(self.env.world(), at) - day * 86400));
                }
                // "1:30 h".
                if let Some(T::Unit(_)) = self.peek() {
                    let u = self.unit(self.i)?;
                    if u.one == "hour" || u.one == "minute" {
                        self.i += 1;
                        let q = Q::of(ratio(c, 3600), u);
                        return self.bound(q).map(Val::Q);
                    }
                }
                Ok(Val::Clock(c))
            }
            // "Tokyo time".
            T::Place(p) => {
                self.word("time");
                self.there(p, Val::Clock(self.now().rem_euclid(86400)))
            }
            T::Done(v) => Ok(*v),
            T::Name(n) => self.env.name(&n),
            T::Ans => self.env.before(),
            T::Line(n) => self.env.line(n),
            T::Lines(what) => self.env.lines(what),
            T::Note(title, name) => self.env.note(&title, &name),
            _ => Err(Stop::Bad),
        }
    }
}
