//! Every unit and every currency, in one table. A line has: the name of one, the name of many, the
//! size, all other spellings, and the unit it is turned into when it stands alone. A name may have
//! spaces. For a new unit, add a line here and an example to WORDS.md.
//!
//! The island has its own table (`sums.mjs`). A unit that both know should have the same size in both.
use crate::num::{self, Num, ratio};
use std::{collections::HashMap, sync::OnceLock};

/// A kind of quantity, as powers of length, time, mass, temperature, data, money, angle and working
/// days.
pub type Dim = [i8; 8];
pub const NONE: Dim = [0; 8];
pub const LENGTH: Dim = [1, 0, 0, 0, 0, 0, 0, 0];
pub const AREA: Dim = [2, 0, 0, 0, 0, 0, 0, 0];
pub const VOLUME: Dim = [3, 0, 0, 0, 0, 0, 0, 0];
pub const TIME: Dim = [0, 1, 0, 0, 0, 0, 0, 0];
pub const MASS: Dim = [0, 0, 1, 0, 0, 0, 0, 0];
pub const HEAT: Dim = [0, 0, 0, 1, 0, 0, 0, 0];
pub const DATA: Dim = [0, 0, 0, 0, 1, 0, 0, 0];
pub const MONEY: Dim = [0, 0, 0, 0, 0, 1, 0, 0];
pub const ANGLE: Dim = [0, 0, 0, 0, 0, 0, 1, 0];
pub const WORKDAYS: Dim = [0, 0, 0, 0, 0, 0, 0, 1];
pub const SPEED: Dim = [1, -1, 0, 0, 0, 0, 0, 0];
const RATE: Dim = [0, -1, 0, 0, 1, 0, 0, 0];
const OFTEN: Dim = [0, -1, 0, 0, 0, 0, 0, 0];
pub const PRESSURE: Dim = [-1, -2, 1, 0, 0, 0, 0, 0];
const ENERGY: Dim = [2, -2, 1, 0, 0, 0, 0, 0];
const POWER: Dim = [2, -3, 1, 0, 0, 0, 0, 0];
pub const FORCE: Dim = [1, -2, 1, 0, 0, 0, 0, 0];
const PER_AREA: Dim = [-2, 0, 0, 0, 0, 0, 0, 0];

#[derive(Debug)]
pub struct Unit {
    pub dim: Dim,
    pub size: Num,
    pub one: String,
    pub many: String,
    /// Where its zero is, for temperatures.
    pub zero: Option<Num>,
    pub also: String,
    /// The three letters, for a currency.
    pub code: Option<&'static str>,
}
pub type U = &'static Unit;
impl PartialEq for Unit {
    fn eq(&self, o: &Unit) -> bool {
        std::ptr::eq(self, o)
    }
}

const TABLE: &[(Dim, &str)] = &[
    (
        LENGTH,
        "mm||0.001|millimetre,millimetres,millimeter,millimeters|inch
cm||0.01|centimetre,centimetres,centimeter,centimeters|inch
m||1|metre,metres,meter,meters|foot
km||1000|kilometre,kilometres,kilometer,kilometers,kms,k's|mile
µm||0.000001|um,μm,micron,microns,micrometre,micrometres,micrometer,micrometers|mm
nm||0.000000001|nanometre,nanometres,nanometer,nanometers|µm
inch|inches|0.0254|in,\",″|cm
foot|feet|0.3048|ft,',′|m
yard|yards|0.9144|yd,yds|m
mile|miles|1609.344|mi|km
nautical mile|nautical miles|1852|nmi|km
light year|light years|9460730472580800|ly,lightyear,lightyears|km",
    ),
    // Before the cup: in "20 c" the c is Celsius.
    (
        HEAT,
        "°C||1|c,celsius,degrees c,degrees celsius,deg c,centigrade|°F
°F||5/9|f,fahrenheit,degrees f,degrees fahrenheit,deg f|°C
K||1|kelvin,kelvins|°C",
    ),
    (
        AREA,
        "mm²||0.000001|mm2,mm^2,square mm|cm²
cm²||0.0001|cm2,cm^2,square cm,square centimetres,square centimeters|square inch
m²||1|m2,m^2,sqm,sq m,square metre,square metres,square meter,square meters|square foot
km²||1000000|km2,km^2,sq km,square km,square kilometre,square kilometres,square kilometer,square kilometers|square mile
hectare|hectares|10000|ha|acre
acre|acres|4046.8564224|ac|hectare
square inch|square inches|0.00064516|sq in,sqin,in2,in²,in^2|cm²
square foot|square feet|0.09290304|sq ft,sqft,ft2,ft²,ft^2|m²
square mile|square miles|2589988.110336|sq mi,sqmi,mi2,mi²,mi^2|km²
l/100 km||0.00000001|l/100km,litres/100km,liters/100km,litres/100 km,liters/100 km|mpg",
    ),
    (
        PER_AREA,
        "mpg||1609344000000/3785411.784|miles/gallon,mi/gal|l/100 km
km/l||1000000|km/litre,km/liter|l/100 km",
    ),
    (
        VOLUME,
        "ml||0.000001|millilitre,millilitres,milliliter,milliliters,cc,cm3,cm³,cm^3|fluid ounce
cl||0.00001|centilitre,centilitres,centiliter,centiliters|fluid ounce
dl||0.0001|decilitre,decilitres,deciliter,deciliters|cup
litre|litres|0.001|l,liter,liters,ltr|gallon
m³||1|m3,m^3,cubic metre,cubic metres,cubic meter,cubic meters|litre
cup|cups|0.0002365882365|c|ml
tablespoon|tablespoons|0.00001478676478125|tbsp,tbs|ml
teaspoon|teaspoons|0.00000492892159375|tsp|ml
pint|pints|0.000473176473|pt,us pint,us pints|ml
UK pint|UK pints|0.00056826125|imperial pint,imperial pints|ml
quart|quarts|0.000946352946|qt|litre
gallon|gallons|0.003785411784|gal,us gallon,us gallons|litre
UK gallon|UK gallons|0.00454609|imperial gallon,imperial gallons|litre",
    ),
    (
        TIME,
        "ms||0.001|millisecond,milliseconds,msec|second
second|seconds|1|s,sec,secs|minute
minute|minutes|60|min,mins,m|hour
hour|hours|3600|h,hr,hrs|minute
day|days|86400|d|hour
week|weeks|604800|wk,wks|day
month|months|2629746|mo|day
year|years|31556952|y,yr,yrs|day",
    ),
    (WORKDAYS, "working day|working days|1|workday,workdays,business day,business days,weekday,weekdays|working day"),
    (
        MASS,
        "mg||0.000001|milligram,milligrams,milligramme,milligrammes|g
g||0.001|gram,grams,gramme,grammes,gr|ounce
kg||1|kilogram,kilograms,kilogramme,kilogrammes,kilo,kilos,kgs|pound
tonne|tonnes|1000|t,ton,tons,metric ton,metric tons|pound
ounce|ounces|0.028349523125|oz|g
pound|pounds|0.45359237|lb,lbs|kg
stone|stone|6.35029318|st,stones|kg",
    ),
    (VOLUME, "fluid ounce|fluid ounces|0.0000295735295625|fl oz,floz,oz,ounce,ounces|ml"),
    // For type and screens. After the pint, which is written "pt" as well.
    (
        LENGTH,
        "point|points|0.0254/72|pt,pts|mm
pica|picas|0.0254/6|pc|mm
px||0.0254/96|pixel,pixels|mm
em||0.0254/6|rem,ems|px",
    ),
    (
        DATA,
        "kB||1000|kilobyte,kilobytes|KiB
KiB||1024|kibibyte,kibibytes|kB
kbit||125|kb,kilobit,kilobits|kB
MB||1000000|megabyte,megabytes|MiB
MiB||1048576|mebibyte,mebibytes|MB
Mbit||125000|Mb,megabit,megabits|MB
GB||1000000000|gigabyte,gigabytes|GiB
GiB||1073741824|gibibyte,gibibytes|GB
Gbit||125000000|Gb,gigabit,gigabits|GB
TB||1000000000000|terabyte,terabytes|TiB
TiB||1099511627776|tebibyte,tebibytes|TB
Tbit||125000000000|Tb,terabit,terabits|TB
PB||1000000000000000|petabyte,petabytes|PiB
PiB||1125899906842624|pebibyte,pebibytes|PB
Pbit||125000000000000|Pb,petabit,petabits|PB
byte|bytes|1|B|bit
bit|bits|0.125||byte",
    ),
    (
        RATE,
        "kbit/s||125|kb/s,kbps,kilobits/second,kilobit/second|kB/s
kB/s||1000|kBps,kilobytes/second,kilobyte/second|kbit/s
Mbit/s||125000|Mb/s,Mbps,megabits/second,megabit/second|MB/s
MB/s||1000000|MBps,megabytes/second,megabyte/second|Mbit/s
Gbit/s||125000000|Gb/s,Gbps,gigabits/second,gigabit/second|GB/s
GB/s||1000000000|GBps,gigabytes/second,gigabyte/second|Gbit/s
Tbit/s||125000000000|Tb/s,Tbps,terabits/second,terabit/second|TB/s
TB/s||1000000000000|TBps,terabytes/second,terabyte/second|Tbit/s",
    ),
    (
        OFTEN,
        "Hz||1|hertz|rpm
kHz||1000|kilohertz|Hz
MHz||1000000|megahertz|kHz
GHz||1000000000|gigahertz|MHz
rpm||1/60||Hz",
    ),
    (
        SPEED,
        "km/h||1/3.6|kmh,kph,km/hour,kilometres/hour,kilometers/hour|mph
mph||0.44704|miles/hour,mile/hour,mi/h|km/h
m/s||1|mps,metres/second,meters/second,m/sec|km/h
knot|knots|1852/3600|kn,kt,kts|km/h
ft/s||0.3048|feet/second,fps|m/s",
    ),
    (
        PRESSURE,
        "Pa||1|pascal,pascals|psi
hPa||100|mbar,millibar,millibars,hectopascal,hectopascals|mmHg
kPa||1000|kilopascal,kilopascals|psi
bar||100000|bars|psi
psi||6894.757293168||bar
atm||101325|atmosphere,atmospheres|bar
mmHg||133.322387415|torr|hPa",
    ),
    // The calorie on food packets is a thousand of the physicist's.
    (
        ENERGY,
        "J||1|joule,joules|Wh
kJ||1000|kilojoule,kilojoules|kcal
MJ||1000000|megajoule,megajoules|kWh
Wh||3600|watt hour,watt hours|kJ
kWh||3600000|kilowatt hour,kilowatt hours|MJ
kcal||4184|Cal,calorie,calories,kilocalorie,kilocalories|kJ
BTU||1055.05585262|btus|kWh",
    ),
    (
        POWER,
        "W||1|watt,watts|hp
kW||1000|kilowatt,kilowatts|hp
MW||1000000|megawatt,megawatts|kW
hp||745.6998715822702|horsepower|kW",
    ),
    (
        FORCE,
        "N||1|newton,newtons|lbf
lbf||4.4482216152605||N",
    ),
    (
        ANGLE,
        "°||3.14159265358979323846264338327950288419716939937510/180|deg,degree,degrees|rad
rad||1|radian,radians|°",
    ),
];
const MONIES: &[(&str, &str)] = &[
    ("EUR", "€,euro,euros"),
    ("USD", "$,us$,dollar,dollars,us dollar,us dollars,bucks"),
    ("GBP", "£,quid,sterling,pound,pounds,british pound,british pounds"),
    ("JPY", "¥,yen"),
    ("CHF", "franc,francs,swiss franc,swiss francs"),
    ("CNY", "yuan,rmb,renminbi"),
    ("AUD", "a$,australian dollar,australian dollars"),
    ("CAD", "c$,canadian dollar,canadian dollars"),
    ("NZD", "nz$"),
    ("HKD", "hk$"),
    ("SGD", "s$"),
    ("SEK", "swedish krona,swedish kronor,kronor"),
    ("NOK", "norwegian krone,norwegian kroner"),
    ("DKK", "danish krone,danish kroner,kroner"),
    ("CZK", "koruna,korunas,kč"),
    ("PLN", "zloty,zlotys,złoty,zł"),
    ("HUF", "forint,forints"),
    ("RON", "leu,lei"),
    ("ISK", "icelandic krona"),
    ("TRY", "₺,lira,turkish lira"),
    ("INR", "₹,rupee,rupees"),
    ("KRW", "₩,won"),
    ("MXN", "peso,pesos,mexican peso,mexican pesos"),
    ("BRL", "r$,real,reais"),
    ("ZAR", "rand"),
    ("THB", "฿,baht"),
    ("IDR", "rupiah"),
    ("MYR", "ringgit"),
    ("PHP", "₱,philippine peso,philippine pesos"),
    ("ILS", "₪,shekel,shekels"),
    ("BGN", "lev,leva"),
];

struct Entry {
    name: Vec<char>,
    bytes: usize,
    all: Vec<U>,
}
pub struct Units {
    all: Vec<U>,
    exact: HashMap<String, Vec<U>>,
    lower: HashMap<String, Vec<U>>,
    /// By first letter, the longest name first.
    first: HashMap<char, Vec<Entry>>,
}

/// One lower-case letter for each letter, so that positions stay the same.
pub fn small(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

pub fn units() -> &'static Units {
    static ALL: OnceLock<Units> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut u = Units { all: vec![], exact: HashMap::new(), lower: HashMap::new(), first: HashMap::new() };
        let size = |s: &str| {
            let (a, b) = s.split_once('/').unwrap_or((s, "1"));
            num::read(a).zip(num::read(b)).map(|(a, b)| a / b).unwrap_or_else(|| num::int(1))
        };
        let mut add = |unit: Unit, names: &str| {
            let unit: U = Box::leak(Box::new(unit));
            u.all.push(unit);
            for n in [unit.one.as_str(), &unit.many].into_iter().chain(names.split(',')).filter(|n| !n.is_empty()) {
                for (map, name) in [(&mut u.exact, n.to_string()), (&mut u.lower, n.chars().map(small).collect())] {
                    let had: &mut Vec<U> = map.entry(name).or_default();
                    if !had.contains(&unit) {
                        had.push(unit);
                    }
                }
            }
        };
        for (dim, lines) in TABLE {
            for line in lines.lines() {
                let p: Vec<&str> = line.split('|').collect();
                let [one, many, big, names, also] = p[..] else { continue };
                let zero = match one {
                    "°C" => Some(ratio(27315, 100)),
                    "°F" => Some(ratio(45967 * 5, 900)),
                    "K" => Some(num::int(0)),
                    _ => None,
                };
                add(
                    Unit {
                        dim: *dim,
                        size: size(big),
                        one: one.into(),
                        many: if many.is_empty() { one } else { many }.into(),
                        zero,
                        also: also.into(),
                        code: None,
                    },
                    names,
                );
            }
        }
        for (code, names) in MONIES {
            add(
                Unit {
                    dim: MONEY,
                    size: num::int(1),
                    one: (*code).into(),
                    many: (*code).into(),
                    zero: None,
                    also: if *code == "EUR" { "USD" } else { "EUR" }.into(),
                    code: Some(code),
                },
                names,
            );
        }
        for (name, all) in &u.lower {
            let chars: Vec<char> = name.chars().collect();
            u.first.entry(chars[0]).or_default().push(Entry { bytes: name.len(), name: chars, all: all.clone() });
        }
        for list in u.first.values_mut() {
            list.sort_by(|a, b| b.name.len().cmp(&a.name.len()).then(a.bytes.cmp(&b.bytes)).then(a.name.cmp(&b.name)));
        }
        u
    })
}

pub fn letter(c: char) -> bool {
    c.is_alphabetic() || matches!(c, '°' | '§' | 'µ' | 'μ')
}

/// What is only counted: "5/day".
pub fn once() -> U {
    static ONCE: OnceLock<Unit> = OnceLock::new();
    ONCE.get_or_init(|| Unit {
        dim: NONE,
        size: num::int(1),
        one: String::new(),
        many: String::new(),
        zero: None,
        also: String::new(),
        code: None,
    })
}

impl Units {
    /// Everything that is written exactly like this.
    pub fn every(&'static self, name: &str) -> Option<&'static [U]> {
        self.exact.get(name).map(Vec::as_slice)
    }
    pub fn all(&self) -> &[U] {
        &self.all
    }
    /// Every name there is, in no order.
    pub fn names(&self) -> impl Iterator<Item = (&str, U)> {
        self.exact.iter().filter_map(|(n, u)| Some((n.as_str(), *u.first()?)))
    }
    /// Whether it is a unit just as it is written, like `cm` or `GB`.
    pub fn whole(&self, name: &str) -> bool {
        self.exact.contains_key(name)
    }
    pub fn named(&self, name: &str) -> Option<U> {
        self.exact.get(name).or_else(|| self.lower.get(&name.chars().map(small).collect::<String>()))?.first().copied()
    }
    /// The longest name this text begins with: its length, and all it may mean.
    pub fn longest(&'static self, text: &str) -> Option<(usize, &'static [U])> {
        let first = small(text.chars().next()?);
        'next: for e in self.first.get(&first)? {
            let mut at = 0;
            let mut last = first;
            let mut chars = text.chars();
            for want in &e.name {
                let Some(c) = chars.next() else { continue 'next };
                if small(c) != *want {
                    continue 'next;
                }
                at += c.len_utf8();
                last = c;
            }
            if letter(last) && chars.next().is_some_and(letter) {
                continue;
            }
            return Some((at, self.exact.get(&text[..at]).unwrap_or(&e.all)));
        }
        None
    }
}

/// The decimals an amount of this currency has (the minor units of ISO 4217): there is no coin below one yen.
pub fn cents(code: &str) -> i64 {
    match code {
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX" | "UYI" | "VND"
        | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}
/// The units to show a result in when two units were multiplied or divided: the first in which it
/// is at least 1.
pub fn usual(dim: Dim) -> &'static [&'static str] {
    match dim {
        LENGTH => &["km", "m", "cm", "mm"],
        AREA => &["km²", "m²", "cm²"],
        VOLUME => &["m³", "litre", "ml"],
        SPEED => &["km/h"],
        TIME => &["day", "hour", "minute", "second", "ms"],
        RATE => &["GB/s", "MB/s", "kB/s"],
        DATA => &["TB", "GB", "MB", "kB", "byte"],
        ENERGY => &["kWh", "Wh", "J"],
        POWER => &["kW", "W"],
        MASS => &["kg", "g"],
        PRESSURE => &["bar", "Pa"],
        FORCE => &["N"],
        ANGLE => &["°"],
        HEAT => &["K"],
        WORKDAYS => &["working day"],
        _ => &[],
    }
}

/// The name of a kind of quantity, to say why two do not fit.
pub fn kind(dim: Dim) -> &'static str {
    match dim {
        NONE => "a number",
        LENGTH => "a length",
        AREA => "an area",
        VOLUME => "a volume",
        TIME => "a time",
        MASS => "a weight",
        HEAT => "a temperature",
        DATA => "an amount of data",
        MONEY => "money",
        ANGLE => "an angle",
        SPEED => "a speed",
        RATE => "a data rate",
        OFTEN => "a frequency",
        PRESSURE => "a pressure",
        ENERGY => "an energy",
        POWER => "a power",
        FORCE => "a force",
        WORKDAYS => "working days",
        _ => "something else",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_line_of_the_table_can_be_read() {
        assert_eq!(units().all().len(), TABLE.iter().map(|(_, l)| l.lines().count()).sum::<usize>() + MONIES.len());
        for u in units().all() {
            assert!(units().named(&u.also).is_some(), "{} would rather be {}", u.one, u.also);
        }
    }
    #[test]
    fn told_apart_by_their_letters() {
        let u = units();
        assert_eq!(u.named("mb").map(|u| &u.one[..]), Some("MB"));
        assert_eq!(u.named("Mb").map(|u| &u.one[..]), Some("Mbit"));
        assert_eq!(u.named("c").map(|u| &u.one[..]), Some("°C"));
        assert_eq!(u.longest("km/h x").map(|x| x.0), Some(4));
        assert_eq!(u.longest("kmx").map(|x| x.0), None);
    }
}
