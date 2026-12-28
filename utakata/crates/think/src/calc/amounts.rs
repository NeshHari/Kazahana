//! A quantity: a number with its unit, what two of them need to go together, and their powers.
//! Money is changed here from one currency to another.
use super::{Around, Got, Stop, Val, say};
use crate::{
    World, dates,
    num::{self, Num, int},
    units::{self, Dim, HEAT, NONE, U, units},
};
use num_traits::{One, Signed, ToPrimitive, Zero};

/// The unit a quantity is shown in: one unit, or one per another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub a: U,
    pub b: Option<U>,
}
impl Shown {
    pub fn size(&self) -> Num {
        match self.b {
            None => self.a.size.clone(),
            Some(b) => &self.a.size / &b.size,
        }
    }
    fn zero(&self) -> Option<&Num> {
        self.a.zero.as_ref()
    }
    pub fn dim(&self) -> Dim {
        let mut d = self.a.dim;
        if let Some(b) = self.b {
            for (d, b) in d.iter_mut().zip(b.dim) {
                *d -= b;
            }
        }
        d
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Q {
    /// In metres, seconds and so on; money in its own currency.
    pub n: Num,
    pub dim: Dim,
    pub unit: Option<Shown>,
    pub code: Option<&'static str>,
    /// A percentage: adding "20%" to something adds a part of that.
    pub share: bool,
    /// The form that was asked for: hex, a fraction, per cent.
    pub form: Option<&'static str>,
    /// This unit was asked for.
    pub asked: bool,
}
impl Q {
    pub fn number(n: Num) -> Q {
        Q { n, dim: NONE, unit: None, code: None, share: false, form: None, asked: false }
    }
    pub fn of(n: Num, u: U) -> Q {
        let n = n * &u.size + u.zero.clone().unwrap_or_else(Num::zero);
        Q { n, dim: u.dim, unit: Some(Shown { a: u, b: None }), code: u.code, share: false, form: None, asked: false }
    }
    /// The number as it is shown, in its unit.
    pub fn seen(&self) -> Num {
        match &self.unit {
            Some(u) => (&self.n - u.zero().cloned().unwrap_or_else(Num::zero)) / u.size(),
            None => self.n.clone(),
        }
    }
    pub(super) fn with(&self, seen: Num) -> Q {
        let n = match &self.unit {
            Some(u) => seen * u.size() + u.zero().cloned().unwrap_or_else(Num::zero),
            None => seen,
        };
        Q { n, share: false, form: None, asked: false, ..self.clone() }
    }
    pub(super) fn heat(&self) -> bool {
        self.unit.is_some_and(|u| u.zero().is_some())
    }
    pub fn times(&self, by: &Num) -> Q {
        if self.heat() {
            self.with(self.seen() * by)
        } else {
            Q { n: &self.n * by, share: false, form: None, asked: false, ..self.clone() }
        }
    }
}

/// How much of `to` one of `from` is.
pub fn rate(from: &str, to: &str, w: &World) -> Got<Num> {
    let of = |code: &str| -> Got<Num> {
        if code == "EUR" {
            return Ok(Num::one());
        }
        if w.rates.is_empty() {
            return say("The exchange rates are not here yet");
        }
        w.rates
            .get(code)
            .and_then(|r| num::written(*r))
            .filter(Signed::is_positive)
            .map_or_else(|| say(format!("There is no rate for {code}")), Ok)
    };
    Ok(of(to)? / of(from)?)
}
fn tame(n: Num) -> Got<Num> {
    num::tame(n).map_or_else(|| say("That is too large a number"), Ok)
}
pub(super) fn tamed(q: Q) -> Got<Q> {
    Ok(Q { n: tame(q.n)?, ..q })
}
pub(super) fn called(q: &Q) -> String {
    units::kind(q.dim).into()
}
pub(super) fn begun(s: String) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}
pub(super) fn apart<T>(a: &Q, b: &Q) -> Got<T> {
    say(begun(format!("{} and {} do not add up", called(a), called(b))))
}
pub fn differ(a: &Q, b: &Q) -> String {
    match apart::<()>(a, b) {
        Err(Stop::Say(s)) => s,
        _ => String::new(),
    }
}

/// Turns an amount into the currency `code`; anything else stays as it is.
pub fn in_money(q: Q, code: Option<&'static str>, env: &mut dyn Around) -> Got<Q> {
    let (Some(from), Some(to)) = (q.code, code) else { return Ok(q) };
    if from == to {
        return Ok(q);
    }
    env.rates();
    let by = num::power(&rate(from, to, env.world())?, &int(q.dim[5].into())).ok_or(Stop::Bad)?;
    let unit = q.unit.map(|u| if u.a.code.is_some() { Shown { a: units().named(to).unwrap_or(u.a), ..u } } else { u });
    tamed(Q { n: q.n * by, code: Some(to), unit, ..q })
}

/// Two amounts in one currency, to be added: that of the first, or the user's own if they differ.
pub fn alike(a: Q, b: Q, env: &mut dyn Around) -> Got<(Q, Q)> {
    let own = env.world().ways.money.filter(|_| a.code != b.code && a.code.is_some() && b.code.is_some() && !a.asked);
    let to = own.or(a.code);
    Ok((in_money(a, to, env)?, in_money(b, to, env)?))
}

/// Money for an hour or less, asked for a day or more, or the other way round: that depends on the
/// hours somebody works, which nobody has said.
pub(super) fn paid(q: &Q, to: &Num) -> Got<()> {
    let day = int(86400);
    match q.unit {
        Some(Shown { b: Some(b), .. }) if q.dim[5] != 0 && (b.size < day) != (*to < day) => {
            say("That depends on the hours worked")
        }
        _ => Ok(()),
    }
}

pub(super) fn quantity(v: Val) -> Got<Q> {
    if let Val::Q(q) = v { Ok(q) } else { Err(Stop::Bad) }
}
pub(super) fn seconds(q: &Q) -> Got<i64> {
    num::round(&q.n, 0)
        .to_i64()
        .filter(|n| n.abs() < dates::FAR * 86400)
        .map_or_else(|| say("That is too far away"), Ok)
}
pub(super) fn factorial(q: &Q) -> Got<Q> {
    let n = if q.dim == NONE && q.n.is_integer() { q.n.to_i64() } else { None };
    let Some(n) = n.filter(|n| (0..=170).contains(n)) else {
        return say("A factorial needs a whole number from 0 to 170");
    };
    Ok(Q::number((2..=n).fold(Num::one(), |v, k| v * int(k))))
}
pub(super) fn raised(q: Q, by: &Num) -> Got<Q> {
    let no = || Stop::Say("That cannot be worked out".into());
    if q.dim == NONE {
        return Ok(Q::number(num::power(&q.n, by).ok_or_else(no)?));
    }
    if q.heat() {
        return say("A temperature cannot be raised to a power");
    }
    let mut dim = NONE;
    for (d, x) in dim.iter_mut().zip(q.dim) {
        let y = by * int(x.into());
        *d = y
            .is_integer()
            .then(|| y.to_i8())
            .flatten()
            .filter(|y| y.abs() < 60)
            .ok_or_else(|| Stop::Say(format!("There is no such root of {}", units::kind(q.dim))))?;
    }
    if q.n.is_zero() && !by.is_positive() {
        return Err(no());
    }
    let n = num::power(&q.n, by).ok_or_else(no)?;
    Ok(Q { n, dim, unit: None, share: false, form: None, asked: false, code: q.code.filter(|_| dim[5] != 0) })
}
/// Temperatures cannot be added from absolute zero: "20 °C and 10 °C" is thirty.
pub fn nought(q: &Q) -> Num {
    if q.dim == HEAT { q.unit.and_then(|u| u.zero().cloned()).unwrap_or_else(Num::zero) } else { Num::zero() }
}
