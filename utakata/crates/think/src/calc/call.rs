//! The functions, like `sqrt` and `average`, and the days or hours between two values.
use super::{
    Got, Stop, Val, Work,
    amounts::{Q, Shown, apart, factorial, in_money, nought, quantity, raised, tamed},
    say,
};
use crate::{
    dates::{self, Day},
    num::{self, Num, int, ratio},
    tok::T,
    units::{ANGLE, NONE, TIME, U, WORKDAYS},
};
use num_traits::{Signed, ToPrimitive, Zero};

impl Work<'_, '_> {
    /// "days until …", "weeks since …", "working days between … and …".
    pub(super) fn count(&mut self, u: U) -> Got<Q> {
        let w = match self.peek() {
            Some(T::Word(w)) => *w,
            _ => "until",
        };
        self.i += 1;
        let (today, now) = (self.today(), self.now());
        let a = self.product(None)?;
        let fine = u.dim == TIME && u.size < int(86400);
        let here = |d: &Val| {
            if matches!(d, Val::Clock(_)) {
                Val::Clock(now - today * 86400)
            } else {
                Val::Day(Day { second: fine.then_some(now - today * 86400), ..Day::on(today) })
            }
        };
        let (a, b) = match w {
            "until" => (here(&a), a),
            "since" => {
                let h = here(&a);
                (
                    match a {
                        Val::Day(d) if d.free => {
                            Val::Day(Day { n: dates::nearest(d.n, today, true), free: false, ..d })
                        }
                        a => a,
                    },
                    h,
                )
            }
            _ => {
                if !matches!(self.peek(), Some(T::Op("to" | "and") | T::Word("until"))) {
                    return Err(Stop::Bad);
                }
                self.i += 1;
                let b = self.product(None)?;
                (a, b)
            }
        };
        if u.dim == WORKDAYS {
            let (Val::Day(mut a), Val::Day(b)) = (a, b) else { return Err(Stop::Bad) };
            let days = self.between(a, b, true)?;
            let b = if a.free {
                a.n = dates::nearest(a.n, b.n, true);
                b.n
            } else {
                a.n + (&days.n / int(86400)).trunc().to_i64().unwrap_or(0)
            };
            return Ok(Q { asked: true, ..Q::of(int(dates::working_between(a.n, b)), u) });
        }
        let zero = |v| match v {
            Val::Day(d) if fine => Val::Day(Day { second: d.second.or(Some(0)), ..d }),
            v => v,
        };
        let q = quantity(self.span(zero(a), zero(b), !fine)?)?;
        Ok(Q { unit: Some(Shown { a: u, b: None }), asked: true, ..q })
    }
    pub(super) fn span(&self, a: Val, b: Val, days: bool) -> Got<Val> {
        Ok(Val::Q(match (a, b) {
            (Val::Day(a), Val::Day(b)) => self.between(a, b, days)?,
            (Val::Clock(a), Val::Clock(b)) => {
                // "0:00 to 24:00" is the whole day.
                let whole = b - a == 86400;
                Q::of(ratio(if whole { 86400 } else { (b - a).rem_euclid(86400) }, 3600), self.named("hour")?)
            }
            _ => return Err(Stop::Bad),
        }))
    }

    pub(super) fn call(&mut self, f: &'static str, args: Vec<Q>) -> Got<Q> {
        let plain = |q: &Q| if q.dim == NONE { Ok(q.n.clone()) } else { say(format!("{f} needs a number")) };
        let whole = |q: &Q| {
            plain(q)?
                .is_integer()
                .then(|| q.n.numer().clone())
                .map_or_else(|| say(format!("{f} needs whole numbers")), Ok)
        };
        let no = || Stop::Say(format!("There is no {f} of that"));
        let first = args.first().cloned().ok_or(Stop::Bad)?;
        if matches!(f, "min" | "max" | "sum" | "avg" | "average" | "mean" | "median") {
            let mut all = vec![];
            let own = self.env.world().ways.money.filter(|_| args.iter().any(|q| q.code != first.code));
            let first = in_money(first, own, self.env)?;
            for q in args {
                if q.dim != first.dim {
                    return apart(&first, &q);
                }
                let zero = if f == "sum" { nought(&q) } else { Num::zero() };
                all.push(in_money(q, first.code, self.env)?.n - zero);
            }
            all.sort();
            let k = all.len();
            let n = match f {
                "min" => all[0].clone(),
                "max" => all[k - 1].clone(),
                "median" => (&all[(k - 1) / 2] + &all[k / 2]) / int(2),
                _ => {
                    let s: Num = all.iter().sum();
                    if f == "sum" { s + nought(&first) } else { s / int(k as i64) }
                }
            };
            return tamed(Q { n, share: false, form: None, asked: false, ..first });
        }
        if matches!(f, "gcd" | "lcm") {
            let mut n = whole(&first)?;
            for q in &args[1..] {
                let b = whole(q)?;
                n = if f == "gcd" {
                    num_integer::gcd(n, b)
                } else if n.is_zero() && b.is_zero() {
                    n
                } else {
                    num_integer::lcm(n, b)
                };
            }
            return tamed(Q::number(Num::from_integer(n)));
        }
        if args.len() == 2 {
            let k = plain(&args[1])?;
            return match f {
                "root" => {
                    if k.is_zero() {
                        return Err(no());
                    }
                    Ok(Q::number(num::power(&plain(&first)?, &k.recip()).ok_or_else(no)?))
                }
                "round" => {
                    let p = k.to_i64().filter(|p| p.abs() < 100).ok_or_else(no)?;
                    Ok(first.with(num::round(&first.seen(), p)))
                }
                "log" => {
                    Ok(Q::number(num::rough(num::float(&plain(&first)?).ln() / num::float(&k).ln()).ok_or_else(no)?))
                }
                _ => Err(Stop::Bad),
            };
        }
        if args.len() > 1 {
            return Err(Stop::Bad);
        }
        let angle = |q: &Q| -> Got<f64> {
            if q.dim == ANGLE { Ok(num::float(&q.n)) } else { Ok(num::float(&plain(q)?).to_radians()) }
        };
        let rough = |x: f64| num::rough(x).map(Q::number).ok_or_else(no);
        match f {
            "sqrt" | "root" => {
                if first.n.is_negative() {
                    say("A number below 0 has no root")
                } else {
                    raised(first, &ratio(1, 2))
                }
            }
            "cbrt" => {
                if first.dim == NONE {
                    rough(num::float(&first.n).cbrt())
                } else {
                    raised(first, &ratio(1, 3))
                }
            }
            "fact" => factorial(&first),
            "abs" => Ok(first.with(first.seen().abs())),
            "round" => Ok(first.with(num::round(&first.seen(), 0))),
            "floor" => Ok(first.with(first.seen().floor())),
            "ceil" => Ok(first.with(first.seen().ceil())),
            "sin" => rough(angle(&first)?.sin()),
            "cos" => rough(angle(&first)?.cos()),
            "tan" => {
                let x = angle(&first)?;
                if x.cos().abs() < 1e-15 {
                    return Err(no());
                }
                rough(x.sin() / x.cos())
            }
            "asin" | "acos" | "atan" => {
                let x = num::float(&plain(&first)?);
                Ok(Q::of(
                    num::rough(
                        match f {
                            "asin" => x.asin(),
                            "acos" => x.acos(),
                            _ => x.atan(),
                        }
                        .to_degrees(),
                    )
                    .ok_or_else(no)?,
                    self.named("°")?,
                ))
            }
            "exp" => rough(num::float(&plain(&first)?).exp()),
            "ln" => rough(num::float(&plain(&first)?).ln()),
            "log" | "log10" => rough(num::float(&plain(&first)?).log10()),
            "log2" => rough(num::float(&plain(&first)?).log2()),
            _ => Err(Stop::Bad),
        }
    }
}
