// Sums, units, currencies and the time elsewhere, from one line as people write
// it. It has its own parser: what is typed is never run as code. Without Qt, so that
// node can test it: node --test quickshell/.config/quickshell/island/tests/sums.test.mjs
//
//   solve("18% of 64")            { plain: "11.52", … }
//   solve("5 km in miles")        { plain: "3.1069", unit: "miles", note: "1 km = 0.62137 miles", … }
//   solve("30 usd in eur", { rates })   without the rates: { wants: "rates" }
//   solve("15:00 in tokyo", { zones, here })  without its zone: { wants: "zone", zone: "Asia/Tokyo" }
//
// It gives null for a line that is not a sum, or not yet.

// The dimension of a unit, as powers of length, time, mass, heat, data, money and angle.
const NONE = "0,0,0,0,0,0,0";
const kind = (l, t = 0, m = 0, k = 0, b = 0, c = 0, a = 0) => [l, t, m, k, b, c, a].join(",");
const LENGTH = kind(1), AREA = kind(2), VOLUME = kind(3), TIME = kind(0, 1), MASS = kind(0, 0, 1), HEAT = kind(0, 0, 0, 1),
	DATA = kind(0, 0, 0, 0, 1), MONEY = kind(0, 0, 0, 0, 0, 1), ANGLE = kind(0, 0, 0, 0, 0, 0, 1), SPEED = kind(1, -1),
	RATE = kind(0, -1, 0, 0, 1),
	PRESSURE = kind(-1, -2, 1), ENERGY = kind(2, -2, 1), POWER = kind(2, -3, 1), FORCE = kind(1, -2, 1), PER_AREA = kind(-2);
const joined = (a, b, sign) => { const y = b.split(","); return a.split(",").map((x, i) => Number(x) + sign * Number(y[i])).join(","); };
const flipped = a => a.split(",").map(x => -Number(x) || 0).join(",");

// Each has its name for one and for many, its size, and every way it is written.
const units = [], exact = new Map(), lower = new Map();
function add(map, name, unit) { const had = map.get(name) || []; if (!had.includes(unit)) map.set(name, [...had, unit]); }
function unit(of, size, one, many, names, more) {
	const u = Object.assign({ of, size, one, many: many || one }, more);
	units.push(u);
	for (const n of [one, u.many, ...names.split(",")]) {
		const name = n.trim().replace(/_/g, " ");
		if (!name) continue;
		add(exact, name, u); add(lower, name.toLowerCase(), u);
	}
	return u;
}
// `also` is what it is turned into when no other unit is named.
unit(LENGTH, 1e-3, "mm", "", "millimetre,millimetres,millimeter,millimeters", { also: "inch" });
unit(LENGTH, 1e-2, "cm", "", "centimetre,centimetres,centimeter,centimeters", { also: "inch" });
unit(LENGTH, 1, "m", "", "metre,metres,meter,meters", { also: "foot" });
unit(LENGTH, 1000, "km", "", "kilometre,kilometres,kilometer,kilometers,kms,k's", { also: "mile" });
unit(LENGTH, 1e-6, "µm", "", "um,μm,micron,microns,micrometre,micrometres,micrometer,micrometers", { also: "mm" });
unit(LENGTH, 1e-9, "nm", "", "nanometre,nanometres,nanometer,nanometers", { also: "µm" });
unit(LENGTH, 0.0254, "inch", "inches", "in,\",″", { also: "cm" });
unit(LENGTH, 0.3048, "foot", "feet", "ft,',′", { also: "m" });
unit(LENGTH, 0.9144, "yard", "yards", "yd,yds", { also: "m" });
unit(LENGTH, 1609.344, "mile", "miles", "mi", { also: "km" });
unit(LENGTH, 1852, "nautical mile", "nautical miles", "nmi", { also: "km" });
unit(LENGTH, 9.4607304725808e15, "light year", "light years", "ly,lightyear,lightyears", { also: "km" });
// These come before the cup, so that "20 c" is a temperature.
unit(HEAT, 1, "°C", "", "c,celsius,degrees_c,degrees_celsius,deg_c,centigrade", { zero: 273.15, also: "°F" });
unit(HEAT, 5 / 9, "°F", "", "f,fahrenheit,degrees_f,degrees_fahrenheit,deg_f", { zero: 459.67 * 5 / 9, also: "°C" });
unit(HEAT, 1, "K", "", "kelvin,kelvins", { zero: 0, also: "°C" });
unit(AREA, 1e-6, "mm²", "", "mm2,mm^2,square_mm", { also: "cm²" });
unit(AREA, 1e-4, "cm²", "", "cm2,cm^2,square_cm,square_centimetres,square_centimeters", { also: "square inch" });
unit(AREA, 1, "m²", "", "m2,m^2,sqm,sq_m,square_metre,square_metres,square_meter,square_meters", { also: "square foot" });
unit(
	AREA, 1e6, "km²", "", "km2,km^2,sq_km,square_km,square_kilometre,square_kilometres,square_kilometer,square_kilometers",
	{ also: "square mile" }
);
unit(AREA, 1e4, "hectare", "hectares", "ha", { also: "acre" });
unit(AREA, 4046.8564224, "acre", "acres", "ac", { also: "hectare" });
unit(AREA, 0.00064516, "square inch", "square inches", "sq_in,sqin,in2,in²,in^2", { also: "cm²" });
unit(AREA, 0.09290304, "square foot", "square feet", "sq_ft,sqft,ft2,ft²,ft^2", { also: "m²" });
unit(AREA, 2589988.110336, "square mile", "square miles", "sq_mi,sqmi,mi2,mi²,mi^2", { also: "km²" });
unit(AREA, 1e-8, "l/100 km", "", "l/100km,litres/100km,liters/100km,litres/100_km,liters/100_km", { also: "mpg", odd: true });
unit(PER_AREA, 1609.344 / 0.003785411784, "mpg", "", "miles/gallon,mi/gal", { also: "l/100 km", odd: true });
unit(PER_AREA, 1e6, "km/l", "", "km/litre,km/liter", { also: "l/100 km", odd: true });
unit(VOLUME, 1e-6, "ml", "", "millilitre,millilitres,milliliter,milliliters,cc,cm3,cm³,cm^3", { also: "fluid ounce" });
unit(VOLUME, 1e-5, "cl", "", "centilitre,centilitres,centiliter,centiliters", { also: "fluid ounce" });
unit(VOLUME, 1e-4, "dl", "", "decilitre,decilitres,deciliter,deciliters", { also: "cup" });
unit(VOLUME, 1e-3, "litre", "litres", "l,liter,liters,ltr", { also: "gallon" });
unit(VOLUME, 1, "m³", "", "m3,m^3,cubic_metre,cubic_metres,cubic_meter,cubic_meters", { also: "litre" });
unit(VOLUME, 236.5882365e-6, "cup", "cups", "c", { also: "ml" });
unit(VOLUME, 14.78676478125e-6, "tablespoon", "tablespoons", "tbsp,tbs", { also: "ml" });
unit(VOLUME, 4.92892159375e-6, "teaspoon", "teaspoons", "tsp", { also: "ml" });
unit(VOLUME, 473.176473e-6, "pint", "pints", "pt,us_pint,us_pints", { also: "ml" });
unit(VOLUME, 568.26125e-6, "UK pint", "UK pints", "imperial_pint,imperial_pints", { also: "ml" });
unit(VOLUME, 946.352946e-6, "quart", "quarts", "qt", { also: "litre" });
unit(VOLUME, 3.785411784e-3, "gallon", "gallons", "gal,us_gallon,us_gallons", { also: "litre" });
unit(VOLUME, 4.54609e-3, "UK gallon", "UK gallons", "imperial_gallon,imperial_gallons", { also: "litre" });
unit(TIME, 1e-3, "ms", "", "millisecond,milliseconds,msec", { also: "second" });
unit(TIME, 1, "second", "seconds", "s,sec,secs", { also: "minute" });
unit(TIME, 60, "minute", "minutes", "min,mins,m", { also: "hour" });
unit(TIME, 3600, "hour", "hours", "h,hr,hrs", { also: "minute" });
unit(TIME, 86400, "day", "days", "d", { also: "hour" });
unit(TIME, 604800, "week", "weeks", "wk,wks", { also: "day" });
unit(TIME, 2629746, "month", "months", "mo", { also: "day" });
unit(TIME, 31556952, "year", "years", "y,yr,yrs", { also: "day" });
unit(MASS, 1e-6, "mg", "", "milligram,milligrams,milligramme,milligrammes", { also: "g" });
unit(MASS, 1e-3, "g", "", "gram,grams,gramme,grammes,gr", { also: "ounce" });
unit(MASS, 1, "kg", "", "kilogram,kilograms,kilogramme,kilogrammes,kilo,kilos,kgs", { also: "pound" });
unit(MASS, 1000, "tonne", "tonnes", "t,ton,tons,metric_ton,metric_tons", { also: "pound" });
unit(MASS, 0.028349523125, "ounce", "ounces", "oz", { also: "g" });
unit(MASS, 0.45359237, "pound", "pounds", "lb,lbs", { also: "kg" });
unit(MASS, 6.35029318, "stone", "stone", "st,stones", { also: "kg" });
unit(VOLUME, 29.5735295625e-6, "fluid ounce", "fluid ounces", "fl_oz,floz,oz,ounce,ounces", { also: "ml" });
for (const [i, s, word] of [[1, "k", "kilo"], [2, "M", "mega"], [3, "G", "giga"], [4, "T", "tera"], [5, "P", "peta"]]) {
	const S = s.toUpperCase(), n = Math.pow(1000, i);
	unit(DATA, n, s + "B", "", `${word}byte,${word}bytes`, { also: S + "iB" });
	unit(
		DATA, Math.pow(1024, i), S + "iB", "",
		`${["kibi", "mebi", "gibi", "tebi", "pebi"][i - 1]}byte,${["kibi", "mebi", "gibi", "tebi", "pebi"][i - 1]}bytes`, { also: s + "B" }
	);
	unit(DATA, n / 8, s + "bit", "", `${s}b,${word}bit,${word}bits`, { also: s + "B" });
	unit(RATE, n / 8, s + "bit/s", "", `${s}b/s,${s}bps,${word}bits/second,${word}bit/second`, { also: s + "B/s" });
	unit(RATE, n, s + "B/s", "", `${s}Bps,${word}bytes/second,${word}byte/second`, { also: s + "bit/s" });
}
unit(DATA, 1, "byte", "bytes", "B", { also: "bit" });
unit(DATA, 0.125, "bit", "bits", "", { also: "byte" });
unit(SPEED, 1 / 3.6, "km/h", "", "kmh,kph,km/hour,kilometres/hour,kilometers/hour", { also: "mph" });
unit(SPEED, 0.44704, "mph", "", "miles/hour,mile/hour,mi/h", { also: "km/h" });
unit(SPEED, 1, "m/s", "", "mps,metres/second,meters/second,m/sec", { also: "km/h" });
unit(SPEED, 1852 / 3600, "knot", "knots", "kn,kt,kts", { also: "km/h" });
unit(SPEED, 0.3048, "ft/s", "", "feet/second,fps", { also: "m/s" });
unit(PRESSURE, 1, "Pa", "", "pascal,pascals", { also: "psi" });
unit(PRESSURE, 100, "hPa", "", "mbar,millibar,millibars,hectopascal,hectopascals", { also: "mmHg" });
unit(PRESSURE, 1000, "kPa", "", "kilopascal,kilopascals", { also: "psi" });
unit(PRESSURE, 1e5, "bar", "", "bars", { also: "psi" });
unit(PRESSURE, 6894.757293168, "psi", "", "", { also: "bar" });
unit(PRESSURE, 101325, "atm", "", "atmosphere,atmospheres", { also: "bar" });
unit(PRESSURE, 133.322387415, "mmHg", "", "torr", { also: "hPa" });
unit(ENERGY, 1, "J", "", "joule,joules", { also: "Wh" });
unit(ENERGY, 1000, "kJ", "", "kilojoule,kilojoules", { also: "kcal" });
unit(ENERGY, 1e6, "MJ", "", "megajoule,megajoules", { also: "kWh" });
unit(ENERGY, 3600, "Wh", "", "watt_hour,watt_hours", { also: "kJ" });
unit(ENERGY, 3.6e6, "kWh", "", "kilowatt_hour,kilowatt_hours", { also: "MJ" });
// What food packets call a calorie is a kilocalorie.
unit(ENERGY, 4184, "kcal", "", "Cal,calorie,calories,kilocalorie,kilocalories", { also: "kJ" });
unit(ENERGY, 1055.05585262, "BTU", "", "btus", { also: "kWh" });
unit(POWER, 1, "W", "", "watt,watts", { also: "hp" });
unit(POWER, 1000, "kW", "", "kilowatt,kilowatts", { also: "hp" });
unit(POWER, 1e6, "MW", "", "megawatt,megawatts", { also: "kW" });
unit(POWER, 745.6998715822702, "hp", "", "horsepower", { also: "kW" });
unit(FORCE, 1, "N", "", "newton,newtons", { also: "lbf" });
unit(FORCE, 4.4482216152605, "lbf", "", "", { also: "N" });
unit(ANGLE, Math.PI / 180, "°", "", "deg,degree,degrees", { also: "rad" });
unit(ANGLE, 1, "rad", "", "radian,radians", { also: "°" });
for (const [code, names] of Object.entries({
	EUR: "€,euro,euros", USD: "$,us$,dollar,dollars,us_dollar,us_dollars,bucks",
	GBP: "£,quid,sterling,pound,pounds,british_pound,british_pounds", JPY: "¥,yen",
	CHF: "franc,francs,swiss_franc,swiss_francs", CNY: "yuan,rmb,renminbi", AUD: "a$,australian_dollar,australian_dollars",
	CAD: "c$,canadian_dollar,canadian_dollars",
	NZD: "nz$", HKD: "hk$", SGD: "s$", SEK: "swedish_krona,swedish_kronor,kronor", NOK: "norwegian_krone,norwegian_kroner",
	DKK: "danish_krone,danish_kroner,kroner",
	CZK: "koruna,korunas,kč", PLN: "zloty,zlotys,złoty,zł", HUF: "forint,forints", RON: "leu,lei", ISK: "icelandic_krona",
	TRY: "₺,lira,turkish_lira", INR: "₹,rupee,rupees",
	KRW: "₩,won", MXN: "peso,pesos,mexican_peso,mexican_pesos", BRL: "r$,real,reais", ZAR: "rand", THB: "฿,baht", IDR: "rupiah",
	MYR: "ringgit", PHP: "₱,philippine_peso,philippine_pesos", ILS: "₪,shekel,shekels", BGN: "lev,leva"
})) unit(MONEY, 0, code, "", names, { code, also: code === "EUR" ? "USD" : "EUR" });

export const currencies = units.filter(u => u.code).map(u => u.code);
export function unitNamed(name) { return (exact.get(name) || lower.get(name.toLowerCase()) || [null])[0]; }
// Names several currencies share. They mean your own currency if it is one of these.
const DOLLAR = ["$", "dollar", "dollars"];
const shared = {
	AUD: [...DOLLAR, "bucks"], CAD: [...DOLLAR, "bucks"], NZD: [...DOLLAR, "bucks"], HKD: DOLLAR, SGD: DOLLAR, MXN: ["$"], CNY: ["¥"],
	SEK: ["kr", "krona", "kronor"],
	NOK: ["kr", "krone", "kroner"], DKK: ["kr", "krone", "kroner"], ISK: ["kr", "krona"], PHP: ["peso", "pesos"]
};
const named = (said, mine) => shared[mine]?.includes(said.toLowerCase()) ? [unitNamed(mine)]
	: exact.get(said) || lower.get(said.toLowerCase());
/** The units this one can be turned into, itself included: [{ one, many }]. */
export function alike(name) {
	const u = unitNamed(name);
	return u ? units.filter(x => u.odd ? x.odd : x.of === u.of && !x.odd) : [];
}
/** The parts of a line that converts a single number, { n, from, to }, or null. */
export function turned(text, pair) {
	const n = text.match(/\d[\d., \u00a0\u2009\u202f]*/g);
	return pair && n?.length === 1 ? { n: (/^\s*[-−]/.test(text) ? "-" : "") + n[0].trim(), from: pair[0], to: pair[1] } : null;
}
const called = (u, text) => Math.abs(Number(text)) === 1 ? u.one : u.many;
/** The name of a unit for n of it. */
export function word(name, n) { const u = unitNamed(name); return u ? called(u, n) : name; }
const longest = [...lower.keys(), ...exact.keys()].reduce((n, k) => Math.max(n, k.length), 0);

// The units for the result of a multiplication or division: the largest of these
// in which it is at least one.
const shownIn = {
	[LENGTH]: ["km", "m", "cm", "mm"], [AREA]: ["km²", "m²", "cm²"], [VOLUME]: ["m³", "litre", "ml"], [SPEED]: ["km/h"],
	[TIME]: ["day", "hour", "minute", "second", "ms"],
	[RATE]: ["GB/s", "MB/s", "kB/s"], [DATA]: [
		"TB", "GB", "MB", "kB", "byte"
	], [ENERGY]: ["kWh", "Wh", "J"], [POWER]: ["kW", "W"], [MASS]: ["kg", "g"], [PRESSURE]: ["bar", "Pa"], [FORCE]: ["N"], [ANGLE]: ["°"]
};

const radians = x => x.of === ANGLE ? x.n : x.n * Math.PI / 180;
const turns = {
	sin: x => Math.sin(radians(x)), cos: x => Math.cos(radians(x)), tan: x => {
		const c = Math.cos(radians(x));
		return Math.abs(c) < 1e-15 ? NaN : Math.sin(radians(x)) / c;
	}
};
const back = { asin: Math.asin, acos: Math.acos, atan: Math.atan };
const plainly = {
	ln: Math.log, log: x => Math.log(x) / Math.LN10, log10: x => Math.log(x) / Math.LN10, log2: x => Math.log(x) / Math.LN2, exp: Math.exp
};
const lists = {
	min: v => Math.min(...v), max: v => Math.max(...v), sum: v => v.reduce((a, b) => a + b, 0),
	avg: v => v.reduce((a, b) => a + b, 0) / v.length
};
lists.average = lists.mean = lists.avg;
// 2.5 and -2.5 are both rounded away from zero.
const rounded = x => x < 0 ? -Math.round(-x) : Math.round(x);
const keepers = { abs: Math.abs, round: rounded, floor: Math.floor, ceil: Math.ceil };
const functions = [
	"sqrt", "cbrt", "root", "fact", ...Object.keys(turns), ...Object.keys(back), ...Object.keys(plainly), ...Object.keys(lists),
	...Object.keys(keepers)
].sort((a, b) => b.length - a.length);
const constants = { pi: Math.PI, "π": Math.PI, tau: 2 * Math.PI, e: Math.E };
const words = {
	plus: "+", minus: "-", times: "*", "multiplied by": "*", "divided by": "/", over: "/", mod: "mod", of: "of", off: "off", on: "on",
	percent: "%", "per cent": "%", x: "*", and: "and"
};
const wordKeys = Object.keys(words).sort((a, b) => b.length - a.length);
const larger = { k: 1e3, thousand: 1e3, million: 1e6, billion: 1e9, trillion: 1e12 };

class Bad extends Error { }
class Wants extends Error { constructor(what) { super("wants"); this.what = what; } }
const no = () => { throw new Bad("not a sum"); };
// "20 c * 2" is no temperature, and it is not tried as cups either.
const hot = () => { throw Object.assign(new Bad("a temperature cannot be multiplied"), { hot: true }); };
const letter = c => !!c && /[a-zµμπ°§à-öø-ÿ]/i.test(c);

// The tokens: { t: "n", n } a number, { t: "u", all: [units it may be] }, { t: "f", f } a function, { t: "o", o } an operator.
function split(text, mine, comma = false) {
	const out = [], calls = [];
	// Who writes 1,5 separates the arguments of a function with ";".
	const parted = comma && text.includes(";");
	let i = 0;
	while (i < text.length) {
		const rest = text.slice(i), before = out[out.length - 1];
		let m = /^\s+/.exec(rest);
		if (m) { i += m[0].length; continue; }
		// "2 1/2 cups": a whole number and a fraction, as in a recipe or on a ruler. No other two numbers may stand side by side.
		m = before?.t === "n" || before?.t === "o" && "/^".includes(before.o) ? null
			: /^(\d{1,4})[ \u00a0\u2009\u202f](\d{1,2})\/(2|3|4|5|6|8|10|12|16|32|64)(?!\d|[.,:]\d|\s*[\/^])/.exec(rest);
		if (m && +m[2] && +m[2] < +m[3]) { out.push({ t: "n", n: +m[1] + m[2] / m[3] }); i += m[0].length; continue; }
		// Inside the brackets of a function a comma separates its arguments.
		const inside = !parted && calls.length > 0 && calls[calls.length - 1];
		m = /^0x[0-9a-f]+|^0b[01]+/i.exec(rest)
			|| (!inside && (/^[1-9]\d{0,2}(?:,\d{3})+(?:\.\d+)?(?![\d,])/.exec(rest) || /^\d+,\d+(?![\d,])/.exec(rest)
				// "1 234,5" and "1.234,56", as in much of Europe.
				|| /^\d{1,3}(?:[ \u00a0\u2009\u202f]\d{3})+,\d+(?![\d,])/.exec(rest)
					|| /^[1-9]\d{0,2}(?:\.\d{3})+,\d+(?![\d,.])/.exec(rest)))
			|| /^\d{1,3}(?:[ \u00a0\u2009\u202f]\d{3})+(?:\.\d+)?(?!\d)/.exec(rest)
			|| /^[1-9]\d{0,2}(?:\.\d{3}){2,}(?![\d.,])/.exec(rest)
			|| /^(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?/i.exec(rest);
		if (m) {
			let said = m[0].replace(/[ \u00a0\u2009\u202f]/g, "");
			// Where a comma stands before the decimals, "1,234 kg" is a little over one, and "1.299 €" is over a thousand. Without a
			// currency "1.234" stays as it is, because answers are written like that.
			if (comma && /^[1-9]\d{0,2}\.\d{3}$/.test(said)) {
				const name = /^\s*([^\s\d.,()+*\/^-]*)/.exec(text.slice(i + m[0].length))[1];
				if (before?.all?.[0].code || name && unitNamed(name)?.code) said = said.replace(".", "");
			} else if (comma && /^[1-9]\d{0,2},\d{3}$/.test(said)) said = said.replace(",", ".");
			else if (/^[1-9]\d{0,2}(,\d{3})+(\.|$)/.test(said)) said = said.replace(/,/g, "");
			else if (/^\d+(\.\d{3})+,|^\d+(\.\d{3}){2,}$/.test(said)) said = said.replace(/\./g, "");
			// "2e" is two e's, and "3 exp" no number at all.
			let n = Number(said.replace(",", "."));
			i += m[0].length;
			const more = /^\s*(thousand|million|billion|trillion|k)(?![a-z0-9/'])/.exec(text.slice(i));
			if (more) { n *= larger[more[1]]; i += more[0].length; }
			if (isNaN(n)) no();
			// "1.200" and "12.500" may be thousands. "1.749" is a price of fuel.
			out.push({ t: "n", n, thousands: n < 1000 && /^(?:[1-9]\d{1,2}[.,]\d{3}|[1-9][.,]\d\d0)$/.test(m[0]) });
			continue;
		}
		const next = names => { const l = rest.toLowerCase(); return names.find(n => l.startsWith(n) && !letter(rest[n.length])); };
		const f = next(functions);
		if (f && (/^\s*\(/.test(rest.slice(f.length)) || (!lower.has(f) && f !== "sum"))) {
			out.push({ t: "f", f });
			i += f.length;
			continue;
		}
		let found = null;
		for (let n = Math.min(longest, rest.length); n > 0 && !found; n--) {
			const said = rest.slice(0, n);
			if (letter(said[n - 1]) && letter(rest[n])) continue;
			const all = named(said, mine);
			if (all) found = { n, all };
		}
		const w = next(wordKeys);
		// The longer match wins, and an operator wins over a unit of the same length.
		if (found && !(w && w.length >= found.n)) { out.push({ t: "u", all: found.all }); i += found.n; continue; }
		if (w) { if (words[w] !== "and") out.push({ t: "o", o: words[w], word: w }); i += w.length; continue; }
		const c = next(Object.keys(constants));
		if (c) { out.push({ t: "n", n: constants[c], name: true }); i += c.length; continue; }
		if (rest.startsWith("**")) { out.push({ t: "o", o: "^" }); i += 2; continue; }
		const sign = { "×": "*", "·": "*", "÷": "/", "−": "-", "–": "-", ":": "/", ";": "," }[rest[0]] || rest[0];
		if (!"+-*/%^(),!²³√".includes(sign)) no();
		if (sign === "(") calls.push(before?.t === "f"); else if (sign === ")") calls.pop();
		// `after` a space, and with a `gap` behind it.
		const blank = at => /\s/.test(text[at] || "");
		out.push(sign === "√" ? { t: "f", f: "sqrt" } : { t: "o", o: sign, clock: rest[0] === ":", after: blank(i - 1), gap: blank(i + 1) });
		i++;
	}
	return out;
}

/** What can be read in two ways, of which one is far off: "1.200 EUR" is 1200 to many, "3 x 4 m" may be an area, and in
    "2x - 1" the x is an unknown. The same as doubtful() in utakata/crates/think/src/calc.rs. */
function doubtful(tokens) {
	return tokens.some((t, i) => {
		const before = tokens[i - 1], next = tokens[i + 1], u = next?.t === "u" && next.all[0];
		if (t.word === "x") return next?.o === "-" && next.gap;
		return t.thousands && (u && u.code || before?.t === "u" && before.all[0].code)
			|| t.t === "n" && before?.word === "x" && tokens[i - 2]?.t === "n" && u && u.of === LENGTH && u.size <= 1
				&& !"^²³".includes(tokens[i + 2]?.o ?? "no");
	});
}

const round = n => Math.abs(n - Math.round(n)) < 1e-9 * Math.max(1, Math.abs(n)) ? Math.round(n) : n;

// Works out one reading of the tokens; `pick` chooses the unit where a name has several.
function work(tokens, pick, ctx) {
	let i = 0;
	const used = { turn: false };
	const peek = () => tokens[i];
	const is = o => tokens[i]?.t === "o" && tokens[i].o === o;
	const take = o => is(o) ? (i++, true) : false;
	const size = u => {
		if (!u.code) return u.size;
		if (!ctx.rates) throw new Wants("rates");
		return ctx.rates[u.code] ? 1 / ctx.rates[u.code] : no();
	};
	const make = (n, u) => ({ n: n * size(u) + (u.zero || 0), of: u.of, u });
	const shown = v => v.u ? (v.n - (v.u.zero || 0)) / size(v.u) : v.n;
	const number = n => ({ n, of: NONE, u: null });
	const plain = v => v.of === NONE ? v.n : no();
	const scaled = (v, by) => v.u?.zero !== undefined ? make(shown(v) * by, v.u) : { n: v.n * by, of: v.of, u: v.u };
	const starts = t => !!t && (t.t !== "o" || t.o === "(");

	// "5 ft 7 in", "3 h 20 min": smaller units that follow are added to it.
	function measured(n) {
		let v = make(n, pick(tokens[i++])), last = v.u;
		while (peek()?.t === "n" && tokens[i + 1]?.t === "u" && last.zero === undefined && !last.code) {
			const u = pick(tokens[i + 1]);
			if (u.of !== last.of || u.size >= last.size) break;
			v = { n: v.n + tokens[i].n * u.size, of: v.of, u: v.u };
			i += 2; last = u;
		}
		return v;
	}
	function atom() {
		const t = tokens[i++];
		if (!t) no();
		if (t.t === "n") return peek()?.t === "u" ? measured(t.n) : number(t.n);
		if (t.t === "u") {
			const u = pick(t);
			// "$30" and "usd 30". A unit alone, like "km", is one of it.
			if (u.code && peek()?.t === "n") return make(tokens[i++].n, u);
			return make(1, u);
		}
		if (t.t === "f") {
			let args;
			if (take("(")) {
				args = [sum()];
				while (take(",")) args.push(sum());
				// The last bracket may not be typed yet.
				if (!take(")") && peek()) no();
			} else args = [power()];
			return call(t.f, args);
		}
		if (t.o === "(") {
			const v = sum();
			if (!take(")") && peek()) no();
			return v;
		}
		return no();
	}
	function call(f, args) {
		const a = args[0];
		if (lists[f]) {
			if (args.some(x => x.of !== a.of)) no();
			return a.u ? make(lists[f](args.map(x => (x.n - (a.u.zero || 0)) / size(a.u))), a.u) : number(lists[f](args.map(x => x.n)));
		}
		if (f === "root" && args.length === 2) return number(Math.pow(plain(a), 1 / plain(args[1])));
		if (f === "round" && args.length === 2) {
			const p = Math.pow(10, plain(args[1]));
			return scaled(a, 1).u ? make(rounded(shown(a) * p) / p, a.u) : number(rounded(a.n * p) / p);
		}
		if (args.length > 1) no();
		if (f === "sqrt" || f === "root") return a.n < 0 ? no() : raised(a, 0.5);
		if (f === "cbrt") return a.of === NONE ? number(Math.cbrt(a.n)) : raised(a, 1 / 3);
		if (f === "fact") return factorial(plain(a));
		if (keepers[f]) return a.u ? make(keepers[f](shown(a)), a.u) : number(keepers[f](a.n));
		if (turns[f]) { if (a.of !== NONE && a.of !== ANGLE) no(); used.turn = a.of === NONE; return number(round(turns[f](a))); }
		if (back[f]) return make(back[f](plain(a)) * 180 / Math.PI, unitNamed("°"));
		return number(plainly[f](plain(a)));
	}
	function factorial(n) {
		if (n < 0 || n > 170 || n !== Math.floor(n)) no();
		let v = 1;
		for (let k = 2; k <= n; k++) v *= k;
		return number(v);
	}
	function raised(v, by) {
		if (v.of === NONE) return number(Math.pow(v.n, by));
		const of = v.of.split(",").map(x => Number(x) * by);
		if (v.u?.zero !== undefined || of.some(x => Math.abs(x - Math.round(x)) > 1e-9)) no();
		return { n: Math.pow(v.n, by), of: of.map(Math.round).join(","), u: null };
	}
	function after() {
		let v = atom();
		for (;;) {
			if (take("!")) v = factorial(plain(v));
			else if (take("²")) v = raised(v, 2);
			else if (take("³")) v = raised(v, 3);
			// "10 % 3" is a remainder, "10%" and "10% + 3" are percentages.
			else if (is("%") && !(starts(tokens[i + 1]) && tokens[i + 1].t !== "u")) {
				i++;
				v = Object.assign(number(plain(v) / 100), { share: true });
			}
			// "(2 + 3) km" and "2 pi".
			else if (v.of === NONE && peek()?.t === "u" && !v.share) v = scaled(measured(1), v.n);
			else return v;
		}
	}
	function power() { const v = after(); return take("^") ? raised(v, plain(sign())) : v; }
	// "-10%" is still a percentage: 100 + (-10%) is 90.
	function sign() {
		// A plus belongs to a number only where a sum begins: "2x + 1" is not 2 times 1.
		if (is("+") && i > 0 && !"(,".includes(tokens[i - 1].o ?? "no")) no();
		if (!take("-")) return take("+") ? sign() : power();
		const v = sign();
		return Object.assign(scaled(v, -1), { share: v.share, ratio: v.ratio });
	}
	function by(a, b) {
		if (a.u?.zero !== undefined || b.u?.zero !== undefined) hot();
		if (a.of === NONE) return scaled(b, a.n);
		if (b.of === NONE) return scaled(a, b.n);
		return { n: a.n * b.n, of: joined(a.of, b.of, 1), u: null };
	}
	function into(a, b) {
		if (b.n === 0) no();
		if (b.of === NONE) return scaled(a, 1 / b.n);
		if (a.u?.zero !== undefined || b.u?.zero !== undefined) no();
		return { n: a.n / b.n, of: joined(a.of, b.of, -1), u: null };
	}
	function product() {
		let v = sign();
		for (;;) {
			if (take("*")) v = by(v, sign());
			else if (is("/") && v.of === NONE && !v.share && tokens[i + 1]?.t === "n" && tokens[i + 2]?.t === "u" && !"^²³".includes(tokens[i + 3]?.o ?? "no")) {
				// "3/4 mile" is a part of a mile, not one divided by miles. "1:30 h" is no sum.
				if (tokens[i].clock) no();
				const through = number(tokens[i + 1].n);
				i += 2;
				v = into(scaled(measured(1), v.n), through);
			}
			// "10% over 200" is no division, and "10% 200" no remainder: it may be "10% of 200" or "200 + 10%".
			else if (v.share && peek()?.word === "over" || is("%") && (peek().word || peek().gap && !peek().after)) no();
			else if (take("/")) v = into(v, sign());
			else if (take("%") || take("mod")) {
				const b = sign();
				if (b.of !== v.of || b.n === 0) no();
				v = { n: v.n % b.n, of: v.of, u: v.u };
			}
			else if (is("of")) {
				i++;
				const b = sign();
				// "18% of 64" and "1/2 of 90" give a part, "5 of 20" gives a percentage.
				if (v.share || (v.of === NONE && Math.abs(v.n) < 1)) v = by(v, b);
				else { if (v.of !== b.of) no(); v = Object.assign(into(v, b), { share: true, ratio: true }); }
			}
			else if (v.share && (is("off") || is("on"))) {
				const less = tokens[i++].o === "off", b = sign();
				v = scaled(b, less ? 1 - v.n : 1 + v.n);
			}
			// "2 (3 + 4)", "2 pi", "(1 + 2)(3 + 4)", "2 sqrt 9".
			else if (starts(peek()) && peek().t !== "u" && (peek().t !== "n" || peek().name)) v = by(v, power());
			else return v;
		}
	}
	function sum() {
		let v = product();
		for (;;) {
			const o = take("+") ? 1 : take("-") ? -1 : 0;
			if (!o) return v;
			const b = product();
			if (b.share && !v.share) v = scaled(v, 1 + o * b.n);
			else if (b.of !== v.of) no();
			else if (v.u?.zero !== undefined) v = make(shown(v) + o * shown(b) * size(b.u) / size(v.u), v.u);
			else v = Object.assign({ n: v.n + o * b.n, of: v.of, u: v.u || b.u }, { share: v.share && b.share });
		}
	}
	const v = sum();
	if (i < tokens.length || !isFinite(v.n)) no();
	return { v, used, size };
}

/** Three digits at a time, for looking at. */
export function grouped(text) {
	const m = /^(-?)(\d+)(.*)$/.exec(text);
	return m && m[2].length > 4 ? m[1] + m[2].replace(/\B(?=(\d{3})+$)/g, "\u2009") + m[3] : text;
}
// The decimals an amount of a currency has (the minor units of ISO 4217): there is no coin below one yen.
const whole = "BIF CLP DJF GNF ISK JPY KMF KRW PYG RWF UGX UYI VND VUV XAF XOF XPF".split(" "),
	fine = "BHD IQD JOD KWD LYD OMR TND".split(" ");
function cents(code) { return whole.includes(code) ? 0 : fine.includes(code) ? 3 : 2; }
function digits(n, places) { return String(Number(n.toFixed(Math.max(0, Math.min(20, places))))); }
// A result as it is copied: a sum with 12 significant digits, a unit with about 5,
// money with its cents: `code` is the currency.
function written(n, how, code) {
	if (n === 0 || Object.is(n, -0)) return "0";
	const size = Math.abs(n), tens = Math.floor(Math.log(size) / Math.LN10 + 1e-12);
	// Whole numbers are exact up to 2^53 - 1. Beyond that a rounded one gets an exponent, so that it does not look exact.
	if (how === "sum" && n === Math.floor(n))
		return size <= 9007199254740991 || Number(n.toPrecision(12)) === n ? String(n) : Number(n.toPrecision(12)).toExponential();
	if (size >= 1e15 || size < 1e-9) return String(Number(n.toPrecision(how === "sum" ? 12 : 6)));
	if (how === "sum") return String(Number(n.toPrecision(12)));
	// 45 * 1.749 is 78.705, held as a little less: it is still rounded up to 78.71.
	if (how === "money") {
		// Less than its smallest coin is still worth a few digits.
		const p = cents(code), one = 10 ** p;
		return size < (p ? 0.1 : 1) ? digits(n, 3 - tens) : (rounded(Number((n * one).toPrecision(15))) / one).toFixed(p);
	}
	return digits(n, size >= 1e6 ? 0 : Math.max(2, 4 - tens));
}
function look(text) {
	const m = /^(-?[\d.]+)e([+-]?\d+)$/.exec(text);
	return m ? m[1] + " × 10" + String(Number(m[2])).split("").map(c => "⁰¹²³⁴⁵⁶⁷⁸⁹"[c] || "⁻").join("") : grouped(text);
}

const months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
/** "2026-12-21" as "21 December". */
export function spoken(date) {
	const m = /^\d{4}-(\d\d)-(\d\d)$/.exec(date || "");
	return m ? Number(m[2]) + " " + months[Number(m[1]) - 1] : "";
}

// The same in the parts people use: "5 ft 10.9 in", "1 h 30 min".
function inParts(si, u) {
	if (si <= 0) return "";
	if (u.of === LENGTH && (u.one === "foot" || u.one === "yard")) {
		let inches = Math.round(si / 0.0254 * 10) / 10;
		const feet = Math.floor(inches / 12 + 1e-9);
		inches = Math.round((inches - feet * 12) * 10) / 10;
		return feet && inches ? feet + " ft " + inches + " in" : "";
	}
	if (u.of !== TIME || u.size > 86400 || si < 60 || si > 86400 * 60) return "";
	let left = Math.round(si);
	const out = [];
	for (const [n, w] of [[86400, "d"], [3600, "h"], [60, "min"], [1, "s"]]) {
		const k = Math.floor(left / n);
		left -= k * n;
		if (k) out.push(k + " " + w);
	}
	return out.length > 1 ? out.slice(0, 3).join(" ") : "";
}

// Every combination of what ambiguous units may mean, the likely ones first.
function readings(tokens, target) {
	const open = tokens.filter(t => t.t === "u" && t.all.length > 1).slice(0, 5), count = open.map(t => t.all.length);
	const out = [];
	for (const to of target ? target : [null]) {
		const total = count.reduce((a, b) => a * b, 1);
		for (let k = 0; k < total; k++) {
			let r = k;
			const chosen = new Map();
			open.forEach((t, j) => { chosen.set(t, t.all[r % count[j]]); r = Math.floor(r / count[j]); });
			out.push({ to, pick: t => chosen.get(t) || t.all[0] });
		}
	}
	return out;
}

const bases = { hex: 16, hexadecimal: 16, binary: 2, bin: 2, octal: 8, oct: 8 };
function convert(text, ctx) {
	// Finds the "in" that means "converted to": the last one with a unit after it.
	const seam = /\s+(?:in|into|to|as|=)\s+|\s*(?:→|->|=>)\s*/gi;
	const cuts = [];
	let m;
	while ((m = seam.exec(text)) !== null) { cuts.push([m.index, m.index + m[0].length]); seam.lastIndex = m.index + 1; }
	for (const [from, to] of cuts.reverse()) {
		const left = text.slice(0, from), right = text.slice(to).trim();
		if (!left.trim()) continue;
		if (/^(?:%|percent|per cent|a percentage)$/i.test(right)) {
			const got = reckon(left, null, ctx);
			if (got && got.v.of === NONE) {
				const p = written(got.v.n * 100, "sum");
				return { value: got.v.n * 100, plain: p, shown: look(p), unit: "%", note: "", kind: "sum" };
			}
			continue;
		}
		const base = Object.keys(bases).includes(right.toLowerCase()) ? bases[right.toLowerCase()] : 0;
		if (base) {
			const got = reckon(left, null, ctx), n = got?.v.of === NONE ? round(got.v.n) : NaN;
			if (n !== Math.floor(n) || Math.abs(n) > 9007199254740991) continue;
			const s = n.toString(base).toUpperCase();
			return { value: n, plain: s, shown: s, unit: right.toLowerCase(), note: "", kind: "sum" };
		}
		const all = /^(?:ft|feet)(?: and | )(?:in|inches)$/i.test(right) ? [unitNamed("foot")] : named(right, ctx.mine);
		if (!all) continue;
		// "5 ft 7 in cm": the single "in" is both the inches and the "into".
		const got = /(?:ft|feet|foot|['′])\s*\d+(?:[.,]\d+)?$/i.test(left) && /^\s+in\s+$/i.test(text.slice(from, to))
			&& reckon(left + " in", all, ctx)
			|| reckon(left, all, ctx);
		if (got) return result(got, got.to, ctx);
	}
	const got = reckon(text, null, ctx);
	// A unit without a number may be any word, so it is no sum.
	if (!got || (got.bare && !got.counted)) return null;
	// A measure alone, with nothing asked: converted to your own currency, or to `also`.
	const own = got.v.u?.code && ctx.mine && got.v.u.code !== ctx.mine;
	return result(got, got.bare && got.v.u ? unitNamed(own ? ctx.mine : got.v.u.also) : null, ctx);
}
function reckon(text, target, ctx) {
	const tokens = split(text, ctx.mine, ctx.comma);
	if (!tokens.length || doubtful(tokens)) return null;
	let wants = null;
	for (const r of readings(tokens, target)) {
		try {
			const got = work(tokens, r.pick, ctx);
			if (r.to && r.to.of !== got.v.of && r.to.of !== flipped(got.v.of)) continue;
			if (r.to && got.v.of === NONE) continue;
			const bare = tokens.every((t, k) => t.t === "u" || t.t === "n" || (k === 0 && t.o === "-")) && tokens.some(t => t.t === "u");
			return Object.assign(
				got,
				{
					to: r.to, bare, mixed: new Set(tokens.filter(t => t.t === "u").map(t => r.pick(t).code).filter(c => c)).size > 1,
					counted: tokens.some(t => t.t === "n")
				}
			);
		} catch (e) {
			if (e instanceof Wants) wants = wants || e; else if (!(e instanceof Bad)) throw e; else if (e.hot && !target) return null;
		}
	}
	if (wants) throw wants;
	return null;
}
function result(got, to, ctx) {
	const { v, size, used } = got;
	if (v.of === NONE) {
		const n = v.ratio ? v.n * 100 : v.n, p = written(n, "sum");
		return { value: n, plain: p, shown: look(p), unit: v.ratio ? "%" : "", note: used.turn ? "The angle in degrees" : "", kind: "sum" };
	}
	// A sum of several currencies is given in your own; a single currency stays as it is.
	let u = to || (v.u?.code && got.mixed && ctx.mine ? unitNamed(ctx.mine) : v.u);
	if (!u) {
		const list = (shownIn[v.of] || []).map(unitNamed);
		u = list.find(x => Math.abs(v.n) >= x.size) || list[list.length - 1];
		if (!u) return null;
	}
	const turned = u.of !== v.of ? 1 / v.n : v.n;
	const n = (turned - (u.zero || 0)) / size(u);
	if (!isFinite(n)) return null;
	const how = u.code ? "money" : got.bare || to || !v.u ? "unit" : "sum", p = written(how === "unit" ? round(n) : n, how, u.code);
	const out = { value: n, plain: p, shown: look(p), unit: called(u, p), note: "", kind: u.code ? "money" : "unit" };
	const from = v.u;
	if (to && from && from !== to) {
		if (from.of === to.of && from.zero === undefined) {
			const one = size(from) / size(to), o = one < 0.1 && !u.code ? [1, from, to, 1 / one] : null;
			out.note = o ? "1 " + to.one + " = " + look(written(o[3], "unit")) + " " + called(from, written(o[3], "unit"))
				: "1 " + from.one + " = " + look(written(one, u.code ? "rate" : "unit")) + " " + called(to, written(one, "unit"));
		}
		if (got.bare) out.pair = [from.one, to.one];
	}
	const parts = inParts(v.n, u);
	if (parts) out.note = parts + (out.note ? "   ·   " + out.note : "");
	if (u.code && ctx.date) out.date = ctx.date;
	return out;
}

// Time zones, and the places that name them.
const towns = new Map();
for (const line of `Europe/London london,uk,england,britain,edinburgh,manchester|Europe/Dublin dublin,ireland|Europe/Lisbon lisbon,porto,portugal|Atlantic/Reykjavik reykjavik,iceland
Europe/Paris paris,france,lyon,marseille|Europe/Berlin berlin,germany,munich,hamburg,cologne,frankfurt|Europe/Madrid madrid,barcelona,spain|Europe/Rome rome,milan,italy,naples|Europe/Amsterdam amsterdam,netherlands
Europe/Brussels brussels,belgium|Europe/Zurich zurich,geneva,switzerland,bern|Europe/Vienna vienna,austria|Europe/Prague prague,czechia|Europe/Warsaw warsaw,krakow,poland|Europe/Budapest budapest,hungary
Europe/Stockholm stockholm,sweden|Europe/Oslo oslo,norway|Europe/Copenhagen copenhagen,denmark|Europe/Helsinki helsinki,finland|Europe/Athens athens,greece|Europe/Bucharest bucharest,romania|Europe/Sofia sofia,bulgaria
Europe/Belgrade belgrade,serbia|Europe/Zagreb zagreb,croatia|Europe/Ljubljana ljubljana,slovenia|Europe/Kyiv kyiv,kiev,ukraine|Europe/Istanbul istanbul,ankara,turkey|Europe/Moscow moscow
Africa/Cairo cairo,egypt|Africa/Lagos lagos,nigeria|Africa/Nairobi nairobi,kenya|Africa/Johannesburg johannesburg,cape town,south africa|Africa/Casablanca casablanca,morocco
Asia/Jerusalem jerusalem,tel aviv,israel|Asia/Dubai dubai,abu dhabi|Asia/Riyadh riyadh,saudi arabia|Asia/Tehran tehran,iran|Asia/Karachi karachi,pakistan|Asia/Kolkata mumbai,delhi,new delhi,bangalore,kolkata,chennai,india
Asia/Kathmandu kathmandu,nepal|Asia/Dhaka dhaka,bangladesh|Asia/Bangkok bangkok,thailand|Asia/Ho_Chi_Minh hanoi,ho chi minh city,saigon,vietnam|Asia/Jakarta jakarta|Asia/Singapore singapore|Asia/Kuala_Lumpur kuala lumpur,malaysia
Asia/Manila manila,philippines|Asia/Hong_Kong hong kong|Asia/Shanghai shanghai,beijing,shenzhen,china|Asia/Taipei taipei,taiwan|Asia/Seoul seoul,korea,south korea|Asia/Tokyo tokyo,osaka,kyoto,japan
Australia/Perth perth|Australia/Adelaide adelaide|Australia/Brisbane brisbane|Australia/Sydney sydney,canberra|Australia/Melbourne melbourne|Pacific/Auckland auckland,wellington,new zealand|Pacific/Honolulu honolulu,hawaii
America/Anchorage anchorage,alaska|America/Los_Angeles los angeles,san francisco,seattle,la,sf,california,san diego,portland,las vegas|America/Vancouver vancouver|America/Phoenix phoenix|America/Denver denver,salt lake city
America/Chicago chicago,dallas,houston,austin,texas|America/New_York new york,nyc,boston,washington,miami,atlanta,philadelphia,detroit|America/Toronto toronto,montreal,ottawa|America/Halifax halifax|America/Mexico_City mexico city
America/Bogota bogota,colombia|America/Lima lima,peru|America/Santiago santiago,chile|America/Sao_Paulo sao paulo,são paulo,rio de janeiro,rio,brazil|America/Argentina/Buenos_Aires buenos aires,argentina|UTC utc,gmt`.split(/[|\n]/)) {
	const at = line.indexOf(" ");
	for (const n of line.slice(at + 1).split(",")) towns.set(n, line.slice(0, at));
}
const titled = n => /^(uk|la|sf|nyc|utc|gmt)$/.test(n) ? n.toUpperCase()
	: n.replace(/(^|\s)(?!de |and )(\S)/g, (m, a, b) => a + b.toUpperCase());
const two = n => String(n).padStart(2, "0");

function elsewhere(text, ctx) {
	let t = text.toLowerCase().replace(/^(?:what (?:is )?)?(?:the )?time(?: is it)?(?= )/, "time").replace(/^(.+?) time$/, "time in $1");
	const m = /^(now|time|noon|midnight|(\d{1,2})(?::(\d\d))?\s*(am|pm)?)(?:\s+(?:in\s+)?(.+?))??(?:\s+(?:in|to)\s+(.+))?$/.exec(t);
	if (!m) return null;
	let clock = null;
	if (m[2] !== undefined) {
		if (m[3] === undefined && !m[4]) return null;
		let h = Number(m[2]);
		if (m[4]) { if (h < 1 || h > 12) return null; h = h % 12 + (m[4] === "pm" ? 12 : 0); }
		clock = h * 60 + Number(m[3] || 0);
		if (h > 23 || Number(m[3] || 0) > 59) return null;
	} else if (m[1] === "noon") clock = 720; else if (m[1] === "midnight") clock = 0;
	const home = n => n === undefined || n === "here" || n === "my time" || n === "home";
	// "15:00 in tokyo" asks for the time there, "15:00 tokyo" for the time here.
	let from = m[5], to = m[6];
	if (from !== undefined && to === undefined && clock === null) { to = from; from = undefined; }
	if (home(from) && home(to)) return null;
	for (const n of [from, to]) if (!home(n) && !towns.has(n)) return null;
	const offset = n => {
		if (home(n)) return ctx.here || 0;
		const z = towns.get(n), o = z === "UTC" ? 0 : ctx.zones?.[z];
		if (o === undefined) throw new Wants({ zone: z });
		return o;
	};
	const a = offset(from), b = offset(to);
	if (a === null || b === null) return null;
	if (clock === null) { const d = new Date((ctx.now ?? Date.now()) + a * 60000); clock = d.getUTCHours() * 60 + d.getUTCMinutes(); }
	const there = clock + b - a, day = Math.floor(there / 1440), at = (there % 1440 + 1440) % 1440, apart = Math.abs(b - a);
	const p = two(Math.floor(at / 60)) + ":" + two(at % 60);
	const far = apart
		? (
			Math.floor(apart / 60) ? Math.floor(apart / 60) + (apart % 60 ? " h " + apart % 60 + " min" : apart === 60 ? " hour" : " hours")
			: apart + " min"
		)
		: "";
	return {
		value: at, plain: p, shown: p, unit: home(to) ? "here" : "in " + titled(to), kind: "time",
		note: (day > 0 ? "The next day   ·   " : day < 0 ? "The day before   ·   " : "")
			+ (far ? far + (b > a ? " ahead" : " behind") : "The same time")
	};
}

// A date, written without spaces. It is not meant as a subtraction or a division. With "/" the month may come first.
const dated = /(?:^|[^\d.,\/-])(?:(?:19|20|21)\d\d([-\/])(?:0[1-9]|1[0-2])\1(?:0[1-9]|[12]\d|3[01])|(?:0?[1-9]|[12]\d|3[01])-(?:0?[1-9]|1[0-2])-(?:19|20|21)\d\d|(?:0?[1-9]|[12]\d|3[01])\/(?:0?[1-9]|[12]\d|3[01])\/(?:19|20|21)\d\d)(?![\d-]|[.,]\d)/;
// A time of day with something before or after it. "12:30 + 1:15" is no sum of two ratios.
const timed = /(?:^|[^\d:.,])(?:[01]?\d|2[0-4]):[0-5]\d(?![\d:])/;
/** The length of "12:30-13:30", or null. "22:00 to 6:00" goes past midnight. With a minus, times turned round are the shorter
    way: "22:00 - 6:00" is 8 hours, and "17:30 - 9:15" takes the one from the other. */
function lasting(text) {
	const m = /^(\d{1,2}):([0-5]\d)\s*([-–—−]|to|until|till)\s*(\d{1,2}):([0-5]\d)$/i.exec(text);
	if (!m || [[m[1], m[2]], [m[4], m[5]]].some(([h, min]) => +h > 24 || +h === 24 && +min)) return null;
	const by = (m[4] - m[1]) * 60 + (m[5] - m[2]), on = by < 0 ? by + 1440 : by, min = m[3].length === 1 ? Math.min(on, Math.abs(by)) : on;
	if (!min) return null;
	const n = min < 60 ? min : min / 60, p = written(n, "unit"), parts = inParts(min * 60, unitNamed("hour"));
	return {
		value: n, plain: p, shown: p, unit: called(unitNamed(min < 60 ? "minute" : "hour"), p),
		note: [parts, by < 0 && min === on ? "Past midnight" : ""].filter(Boolean).join("   ·   "), kind: "unit"
	};
}
/** "15% tip on 60" gives the tip, and the total with it as a note. */
function tip(text, ctx) {
	const m = /^(?:an?\s+)?(\d+(?:[.,]\d+)?)\s*(?:%|percent|per cent)\s+tip\s+(?:on|of)\s+(.+)$/i.exec(text);
	if (!m) return undefined;
	const got = convert(m[1] + "% of (" + m[2] + ")", ctx), all = got && convert("(" + m[2] + ") + " + m[1] + "%", ctx);
	return all && {
		value: got.value, plain: got.plain, shown: got.shown, unit: got.unit,
		note: "Together " + all.shown + (all.unit ? " " + all.unit : ""), kind: got.kind, date: got.date
	};
}

/**
 * The answer to a line, or null. In ctx:
 *   rates  what one euro is worth, by code; date is the day they are from
 *   zones  minutes from UTC by zone, null for an unknown one; here is the same for this place
 *   now    the time, if it is not the present one
 *   last   the last answer, for "ans" and for a line that begins with a sign
 *   mine   the code of your own currency: others are converted to it when no unit is named, and added up in it
 */
export function solve(text, ctx = {}) {
	// Invisible marks for the direction of text come along when something is copied.
	let t = (text || "").replace(/[\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff]/g, "").trim().replace(/[?=]\s*$/, "")
		.replace(/°\s+(?=[cfk](?![a-z]))/gi, "°")
		.replace(/^(?:=|what(?:['’]s| is)|how much is|how many is|convert(?=\s+[-−]?[\d.$€£¥]))\s*/i, "").trim();
	// "how many cm in 5 inches", "how many minutes are there in an hour". It needs a number on the right.
	const many = t.length <= 200 && /^how many\s+(\S.*?)\s+(?:(?:are|is)\s+(?:there\s+)?in|in|is|are)\s+(?=[\d.$€£¥]|an?\s|one\s)(.+)$/i.exec(t);
	if (many) { if (!named(many[1])) return null; t = many[2].replace(/^(?:an?|one)\s+/i, "1 ") + " in " + many[1]; }
	if (!t || t.length > 200 || dated.test(t)) return null;
	try {
		const long = lasting(t) ?? tip(t, ctx);
		if (long !== undefined) return long;
		const time = elsewhere(t, ctx);
		if (time) return time;
		if (timed.test(t) && !/^\d+:\d+$/.test(t)) return null;
		if (ctx.last !== undefined && ctx.last !== null) {
			const last = "(" + ctx.last + ")";
			t = t.replace(/\bans\b/gi, last);
			if (/^(?:[+*/×÷^]|- )/.test(t)) t = last + " " + t;
		}
		t = t.replace(/\s+per\s+(?!cent\b)/gi, "/").replace(
			/^(.+?)\s+(?:is\s+)?(?:what|as(?:\s+a)?)\s*(?:%|percent|per cent|percentage)\s*of\s+(.+)$/i, "($1) / ($2) in %"
		);
		return convert(t, ctx);
	} catch (e) {
		if (e instanceof Wants) return e.what === "rates" ? { wants: "rates" } : { wants: "zone", zone: e.what.zone };
		if (e instanceof Bad) return null;
		throw e;
	}
}

// Every word a sum may contain, for begun().
const parts = new Set([
	...lower.keys(), ...wordKeys, ...functions, ...Object.keys(constants), ...Object.keys(larger), ...Object.keys(bases), "am", "pm", "in",
	"into", "to", "as", "per"
]);
/**
 * Whether a line may still become a sum: "5 km in", "5 km in mil", "30 usd + ". Everything
 * before its last words is understood, and those begin like a word a sum may contain.
 */
export function begun(text, ctx = {}) {
	const t = (text || "").replace(/^(?:=|what(?:['’]s| is)|how much is|how many is)\s*/i, "").replace(/^\s+/, "");
	if (t.length > 200 || !/\d|^[($€£¥₹√]|^[a-z]+\(/i.test(t)) return false;
	const known = said => {
		try {
			return split(
				said.replace(/^(\d+(?::\d\d)?)\s*[ap]m\b/i, "$1").replace(/\s(?:into|to|as|per|=|->|→)(?=\s|$)/gi, " in "), ctx.mine, ctx.comma
			).length > 0;
		} catch (e) {
			if (e instanceof Bad) return false;
			throw e;
		}
	};
	if (known(t)) return true;
	const clock = /^\d{1,2}(?::\d\d|(?::\d\d)?\s*[ap]m)\s/i.test(t);
	// The unfinished name may be up to three words: "3 fluid ou".
	for (let at = t.length, n = 0; n < 3; n++) {
		const m = /[^\s\d.,()+*\/^-]+\s*$/.exec(t.slice(0, at));
		if (!m) return false;
		at = m.index;
		const last = t.slice(at).toLowerCase();
		if (known(t.slice(0, at)) && ([...parts].some(p => p.startsWith(last)) || clock && [...towns.keys()].some(p => p.startsWith(last))))
			return true;
	}
	return false;
}

/** For the launcher, where most of what is typed is a name: whether there is something to work out. "-1", "50%",
    "log 2026-12" and "e-3" have a sign in them and nothing to do. */
export function asks(text) {
	const t = (text || "").trim();
	return /\d/.test(t) && /[-+*\/%^×÷²³√!(]|\s(?:in|to|of|as|plus|minus|times|x|off)\s/i.test(t)
		&& !/^[-+−]?[\d.,]+\s*%?$|^[a-z]+\d*\s+(?:19|20)\d\d-\d\d$|^(?!pi|tau)[a-z]+\d*[-\/]\d+$/i.test(t);
}
/** The answer to such a line as text, or null. */
export function sum(text) {
	const got = asks(text) ? solve(text) : null;
	return got && !got.wants ? got.plain + (got.unit && got.kind !== "time" ? " " + got.unit : "") : null;
}
