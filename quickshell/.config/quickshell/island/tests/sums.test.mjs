import { test } from "node:test";
import assert from "node:assert/strict";
import { asks, begun, solve, sum, grouped, spoken, unitNamed, currencies, alike, turned, word } from "../sums.mjs";

const ctx = {
	rates: { EUR: 1, USD: 1.25, JPY: 160, GBP: 0.8 }, date: "2026-12-21",
	zones: { "Asia/Tokyo": 540, "America/New_York": -300, "Asia/Kolkata": 330 }, here: 60, now: Date.UTC(2026, 11, 22, 12, 5)
};
const is = (line, plain, unit = "", more = {}) => {
	const got = solve(line, Object.assign({}, ctx, more));
	assert.ok(got && got.plain !== undefined, `${line}: ${JSON.stringify(got)}`);
	assert.equal(got.plain + (got.unit ? " " + got.unit : ""), plain + (unit ? " " + unit : ""), line);
};
const none = line => assert.equal(solve(line, ctx), null, line);

test("sums, in the order they are worked out", () => {
	for (const [line, plain] of [
		["2+2", "4"], ["(1+2)*3^2", "27"], ["10 / 4", "2.5"], ["-2^2", "-4"], ["2^3^2", "512"], ["2^-1", "0.5"], ["2**10", "1024"],
		["12 x 4", "48"], ["6 × 7 ÷ 2", "21"],
		["2(3+4)", "14"], ["(1+2)(3+4)", "21"], ["0.1+0.2", "0.3"], ["1/3", "0.333333333333"], ["3!", "6"], ["5²", "25"], ["- 5 + 8", "3"],
		["7 plus 3 times 2", "13"], ["9 divided by 2", "4.5"], ["10 mod 4", "2"],
		["what is 6*7?", "42"], ["6*7=", "42"], ["2 million / 4", "500000"], ["3k + 1", "3001"], ["1e3 + 1", "1001"], ["0xff + 1", "256"], ["(2+3", "5"]]) is(line, plain);
});
test("a comma is a decimal sign, a thousand's or between two arguments", () => {
	is("1,5*2", "3");
	is("1,000 + 1", "1001");
	is("1,234,567 + 0", "1234567");
	is("1 000 000 / 4", "250000");
	is("max(1,2,3)", "3");
	is("min(4; 2)", "2");
	is("round(2.345, 2)", "2.35");
});
test("percent as people mean it", () => {
	is("18% of 64", "11.52");
	is("80 + 15%", "92");
	is("80 - 15%", "68");
	is("80 + 10% + 10%", "96.8");
	is("10% + 5%", "0.15");
	is("50 * 10%", "5");
	is("10 % 3", "1");
	is("20% off 80", "64");
	is("15% on 80", "92");
	is("5 of 20", "25", "%");
	is("5 is what % of 20", "25", "%");
	is("5 as % of 20", "25", "%");
	is("1/2 of 90", "45");
	is("0.25 in %", "25", "%");
	is("50 usd + 10%", "55.00", "USD");
});
// The same lines as in utakata/crates/think/tests/sums.rs.
test("a negative percentage works", () => {
	is("100 + (-10%)", "90");
	is("100 - -10%", "110");
	is("-150% of 20", "-30");
	is("-10% + 5%", "-0.05");
	is("-10 % 3", "-1");
	is("-(5 of 20)", "-25", "%");
	is("-(2 + 3)", "-5");
});
test("functions and constants", () => {
	is("sqrt(16) + 1", "5");
	is("√9", "3");
	is("cbrt 27", "3");
	is("sin 30", "0.5");
	is("sin((pi/2) rad)", "1");
	is("cos(180)", "-1");
	is("atan(1)", "45", "°");
	is("ln(e)", "1");
	is("log(1000)", "3");
	is("log2(8)", "3");
	is("2 pi", "6.28318530718");
	is("abs(-3)", "3");
	is("avg(1,2,6)", "3");
	is("round 2.6", "3");
	is("255 in hex", "FF", "hex");
	is("5 in binary", "101", "binary");
});
test("units, by their names and by their signs", () => {
	for (const [line, plain, unit] of [
		["5 km in miles", "3.1069", "miles"], ["1 mile to km", "1.6093", "km"], ["72 f", "22.222", "°C"], ["-40 f in c", "-40", "°C"],
		["100c in f", "212", "°F"], ["0 K in c", "-273.15", "°C"], ["20 c + 5 c", "25", "°C"],
		["2 cups in ml", "473.18", "ml"], ["2 c in ml", "473.18", "ml"], ["3 days in hours", "72", "hours"], ["12 in in cm", "30.48", "cm"],
		["7 in", "17.78", "cm"], ["5 ft 7 in in cm", "170.18", "cm"], ["5'7\" in cm", "170.18", "cm"],
		["1 h 30 min in min", "90", "minutes"],
		["90 m in h", "1.5", "hours"], ["90 m in feet", "295.28", "feet"], ["1 GiB in bytes", "1073741824", "bytes"],
		["1 gb in mb", "1000", "MB"], ["100 mbps in MB/s", "12.5", "MB/s"], ["32 psi in bar", "2.2063", "bar"],
		["2 kwh in mj", "7.2", "MJ"], ["500 kcal in kj", "2092", "kJ"],
		["16 oz in g", "453.59", "g"], ["16 oz in ml", "473.18", "ml"], ["60 miles per hour in km/h", "96.561", "km/h"], ["8 l/100km in mpg", "29.402", "mpg"], ["30 mpg in l/100km", "7.8405", "l/100 km"], ["2 m^2 in sq ft", "21.528", "square feet"], ["180 deg in rad", "3.1416", "rad"], ["1 km in km", "1", "km"], ["mile in km", "1.6093", "km"]]) is(line, plain, unit);
	assert.equal(solve("180 cm in ft").note.split("   ")[0], "5 ft 10.9 in");
	assert.equal(solve("90 min").note.split("   ")[0], "1 h 30 min");
	assert.deepEqual(solve("5 km").pair, ["km", "mile"]);
});
test("units worked with", () => {
	is("5 km + 300 m", "5.3", "km");
	is("5 km + 300 m in miles", "3.2933", "miles");
	is("5 km - 2 km", "3", "km");
	is("100 km / 2 h", "50", "km/h");
	is("90 km/h * 20 min", "30", "km");
	is("20 gb / 50 mbps", "53.333", "minutes");
	is("3 m * 4 m", "12", "m²");
	is("10 km / 2 km", "5");
	is("2 kw * 3 h", "6", "kWh");
	is("3 * 5 kg", "15", "kg");
	is("sqrt(16 m^2)", "4", "m");
	for (const line of ["5 km in kg", "5 km + 3", "5 km + 2 kg", "20 c * 5 c"]) none(line);
});
test("money, by the rates it is given", () => {
	is("30 usd in eur", "24.00", "EUR");
	is("$30", "24.00", "EUR");
	is("€ 20 in dollars", "25.00", "USD");
	is("£5.50 in yen", "1100", "JPY");
	is("10 pounds in eur", "12.50", "EUR");
	is("10 pounds in kg", "4.5359", "kg");
	is("30 usd + 20 eur in usd", "55.00", "USD");
	is("1 jpy in eur", "0.00625", "EUR");
	assert.equal(solve("30 usd in eur", ctx).date, "2026-12-21");
	assert.deepEqual(solve("30 usd in eur"), { wants: "rates" });
	assert.equal(solve("5 km in miles").date, undefined, "nothing is asked for a length");
	assert.equal(solve("10 pounds in kg").wants, undefined, "nor for a weight that has a currency's name");
	none("30 thb in eur");
	assert.ok(currencies.includes("EUR") && currencies.includes("ZAR"));
});
test("money, with your own currency", () => {
	const gbp = { mine: "GBP" }, eur = { mine: "EUR" }, cad = { mine: "CAD", rates: Object.assign({ CAD: 1.6 }, ctx.rates) };
	is("100 usd", "64.00", "GBP", gbp);
	is("£100", "125.00", "EUR", gbp);
	is("20 usd + 5 gbp", "17.80", "GBP", gbp);
	is("20 usd + 5 usd", "25.00", "USD", gbp);
	is("100 gbp in usd", "156.25", "USD", gbp);
	is("30 usd * 2", "60.00", "USD", gbp);
	is("100 usd", "80.00", "EUR", eur); is("100 eur", "125.00", "USD", eur);
	is("$16", "10.00", "EUR", cad);
	is("16 dollars + 10 eur", "32.00", "CAD", cad);
	is("10 eur in $", "16.00", "CAD", cad);
	is("12.50 usd", "16.00", "CAD", cad);
	assert.deepEqual(solve("100 usd", Object.assign({}, ctx, gbp)).pair, ["USD", "GBP"]);
	is("5 km", solve("5 km", ctx).plain, "miles", gbp);
});
test("the time elsewhere", () => {
	is("15:00 in tokyo", "23:00", "in Tokyo");
	is("3pm in new york", "09:00", "in New York");
	is("15:00 tokyo", "07:00", "here");
	is("9:00 new york in tokyo", "23:00", "in Tokyo");
	is("time in tokyo", "21:05", "in Tokyo");
	is("tokyo time", "21:05", "in Tokyo");
	is("noon in mumbai", "16:30", "in Mumbai");
	assert.match(solve("20:00 in tokyo", ctx).note, /^The next day/);
	assert.deepEqual(solve("15:00 in seoul", ctx), { wants: "zone", zone: "Asia/Seoul" });
	for (const line of ["15 in tokyo", "25:00 in tokyo", "15:00 in nowhere", "13pm in tokyo"]) none(line);
	assert.equal(solve("15:00 in seoul", { zones: { "Asia/Seoul": null } }), null, "a zone this machine does not know");
});
test("a sum can go on from the last answer", () => {
	is("+ 5", "17", "", { last: 12 });
	is("* 2", "24", "", { last: 12 });
	is("ans / 4", "3", "", { last: 12 });
	is("- 2", "10", "", { last: 12 });
	is("-2 + 1", "-1", "", { last: 12 });
});
test("text that is no sum gives nothing, and nothing typed is ever run", () => {
	for (
		const line of [
			"", "   ", "firefox", "2+", "2 +* 3", "alert(1)+1", "constructor", "__proto__", "toString()", "process.exit()", "[]+1", "1/0",
			"7 zip", "5 km to", "()", ")", "1..2", "171!", "9".repeat(300), "sqrt(-1)", "hello in miles", "%", "in", "km", "1 = 2"
		]
	) none(line);
	for (const c of "+-*/%^().,!²√°'\"$€") assert.doesNotThrow(() => solve(c + "1" + c, ctx), c);
});
test("for the launcher: only what has something to work out in it", () => {
	assert.equal(sum("10/4"), "2.5");
	assert.equal(sum("1,5*2"), "3");
	assert.equal(sum("5 km in miles"), "3.1069 miles");
	assert.equal(sum("(1+2)*3^2"), "27");
	assert.equal(sum("18% of 64"), "11.52");
	for (const line of ["firefox", "3d", "7 zip", "vs code", "half-life 2", "2+", "alert(1)+1", "15", "node-18"])
		assert.equal(sum(line), null, line);
});
test("figures to look at", () => {
	assert.equal(grouped("1234567.5"), "1\u2009234\u2009567.5");
	assert.equal(grouped("-12345"), "-12\u2009345");
	assert.equal(grouped("1234"), "1234");
	assert.equal(solve("2^100").shown, "1.26765060023 × 10³⁰");
	assert.equal(spoken("2026-12-21"), "21 December");
	assert.equal(spoken(null), "");
});
test("no two units go by one name unless they are told apart by what is asked", () => {
	for (const name of ["km", "in", "kg", "mb", "gb", "ml", "kwh", "psi", "usd", "min"]) assert.ok(unitNamed(name), name);
	assert.equal(unitNamed("mb").one, "MB"); assert.equal(unitNamed("Mb").one, "Mbit"); assert.equal(unitNamed("c").one, "°C");
});
test("which units a line converts, and what else it could mean", () => {
	assert.deepEqual(turned("1 234,5 km in miles", ["km", "miles"]), { n: "1 234,5", from: "km", to: "miles" });
	assert.equal(turned("-4 c in f", ["°C", "°F"]).n, "-4");
	assert.equal(turned("5 km + 3 km", ["km", "km"]), null); assert.equal(turned("5 km", null), null);
	const km = alike("km").map(u => u.one);
	assert.ok(km.includes("km") && km.length > 4 && !km.includes("kg"));
	assert.ok(alike("usd").length > 3);
	assert.deepEqual(alike("nothing"), []);
	assert.equal(word("mile", 1), "mile"); assert.equal(word("mile", 2), "miles"); assert.equal(word("km", 5), "km");
});
// Below: lines, typed quickly, that once got a wrong answer or none.
test("a fraction of a unit is a fraction, not a division by the unit", () => {
	is("1/2 cup in ml", "118.29", "ml");
	is("1/4 h in min", "15", "minutes");
	is("3/4 mile in km", "1.207", "km");
	is("5/16 in in mm", "7.9375", "mm");
	is("1/2 kg + 1 kg", "1.5", "kg");
	is("1/2 km", "0.5", "km");
	is("60 km / 2 h", "30", "km/h"); is("1/2 of 90", "45"); is("1/2 pi", "1.57079632679");
	none("1:30 h in min"); none("1/0 km");
});
test("a comma after a leading 0 is a decimal sign", () => { is("0,125 * 8", "1"); is("0,500 + 1", "1.5"); is("1,125 + 1", "1126"); });
test("figures grouped as they are in Europe, and as they are copied", () => {
	is("1 234,5 + 1", "1235.5");
	is("1 234,5 km in miles", "767.08", "miles");
	is("1.234,56 + 1", "1235.56");
	is("1.000.000 / 4", "250000");
	is("1.234 + 1", "2.234");
	is("1\u00a0000\u00a0000 + 1", "1000001");
	is("max(1 000, 5)", "1000");
	assert.equal(turned("1\u00a0234 km in miles", ["km", "miles"]).n, "1\u00a0234");
});
test("a whole number is given whole, and one too long for that says so", () => {
	is("1234567 * 7654321", "9449772114007");
	is("2^50", "1125899906842624");
	is("18!", "6402373705728000");
	is("1e18 + 0", "1000000000000000000");
	is("4.35 * 100", "435");
	assert.equal(solve("20!").shown, "2.43290200818 × 10¹⁸");
	assert.equal(solve("20! / 1", {}).plain, "2.43290200818e+18");
	is("2.43290200818e+18 / 1e18", "2.43290200818");
});
test("feet and inches into something, with one \"in\" for both", () => {
	for (const line of ["5 ft 7 in cm", "5ft7 in cm", "5 foot 7 in cm", "5' 7 in cm", "5'7 in cm"]) is(line, "170.18", "cm");
	is("6 ft 2 in m", "1.8796", "m"); is("6 ft 2 in - 3 in", "5.91666666667", "feet");
});
test("a difference in °F added to °C, and the other way round", () => {
	is("20 c + 9 f", "25", "°C");
	is("68 f + 5 c", "77", "°F");
	is("20 c - 5 c", "15", "°C");
	is("25° C in F", "77", "°F");
});
test("halves round away from zero, negative ones too", () => {
	is("round(-2.5)", "-3");
	is("round(2.5)", "3");
	is("round(-2.345, 2)", "-2.35");
	is("round(-2.4)", "-2");
});
test("the time elsewhere, asked in whole words", () => {
	for (const line of ["what's the time in tokyo?", "what is the time in tokyo", "what’s the time in tokyo", "what time is it in tokyo?"])
		is(line, "21:05", "in Tokyo");
});
test("names that every object has are no number bases", () => {
	for (const line of ["5 in constructor", "5 in __proto__", "5 in toString", "5 as valueOf"]) none(line);
});
test("invisible characters copied along do no harm", () => {
	is("\u200e5 + 3\u200f", "8");
	is("\u20662\u2069+2\ufeff", "4");
	none("\u200b");
});
test("a whole and a part of one", () => {
	is("2 1/2 cups in ml", "591.47", "ml");
	is("2 1/2 cups", "591.47", "ml");
	is("5 1/2 - 1", "4.5");
	is("5 ft 2 1/2 in in cm", "158.75", "cm");
	is("1 3/8 in in mm", "34.925", "mm");
	is("max(1 1/2, 1)", "1.5");
	is("1/2 of 90", "45"); is("1 234/5", "246.8"); is("2-1/2", "1.5"); is("1/2 cup in ml", "118.29", "ml");
	// Two fractions, a date, a part that is more than a whole: these may be something else.
	for (const line of ["1 1/2/3", "10/4 1/2", "2^1 1/2", "24 12/26", "2 3/2", "7 24/12", "1 0/2", "2 1/2 1/2"]) none(line);
});
test("a tip is the tip, and says what it comes to", () => {
	is("15% tip on 60", "9"); is("a 20 percent tip on 45", "9"); is("12.5% tip on 80 usd", "10.00", "USD"); is("10% tip on 20 + 30", "5");
	assert.equal(solve("15% tip on 60").note, "Together 69"); assert.equal(solve("12.5% tip on 80 usd", ctx).note, "Together 90.00 USD");
	is("15% on 60", "69"); is("15% of 60", "9");
	for (const line of ["tip on 60", "15 tip on 60", "15% tip", "15% tip on the bill", "15% tip on "]) none(line);
});
test("a very long line is no sum, and is dropped at once", () => {
	for (const line of ["how many a" + " ".repeat(60000) + "x", "how many " + "in ".repeat(20000), "(".repeat(60000), "1 + ".repeat(20000)]) {
		const from = performance.now();
		assert.equal(solve(line), null); assert.ok(performance.now() - from < 200, line.slice(0, 12));
	}
});
test("how many of one in so much of another, and \"convert\"", () => {
	is("how many cm in 5 inches", "12.7", "cm");
	is("how many cm are in 5 inches?", "12.7", "cm");
	is("how many minutes in an hour", "60", "minutes");
	is("how many days are there in 3 weeks", "21", "days");
	is("how many inches is 1 m", "39.37", "inches");
	is("how many yen in 5 euros", "800", "JPY");
	is("convert 5 km to miles", "3.1069", "miles"); is("Convert -40 c to f", "-40", "°F"); is("how many is 5*3", "15");
	for (
		const line of [
			"how many days in february", "how many feet in miles", "how many people in 5 km", "how many cm in 5", "how many kg in 5 km",
			"how many", "convert", "convert 2 png to jpg", "convert km to miles", "converter 3"
		]
	) none(line);
});
test("a date is no sum, and two times of day give the time between them", () => {
	for (const line of ["2026-12-24", "24-12-2026", "2026-12-24 + 3", "4-7-2026"]) { none(line); assert.equal(sum(line), null, line); }
	is("2026 - 12 - 24", "1990");
	is("10-12-5", "-7");
	is("5000-10-20", "4970");
	is("2026-13-24", "1989");
	is("2026-12", "2014");
	is("555-1234", "-679");
	is("24-12-26", "-14");
	is("12:30-13:30", "1", "hour");
	is("9:00 - 17:30", "8.5", "hours");
	is("9:15 to 10:00", "45", "minutes");
	is("23:30–00:15", "45", "minutes");
	is("20:00-24:00", "4", "hours");
	assert.equal(solve("9:00-17:30").note, "8 h 30 min");
	assert.equal(solve("23:30-00:15").note, "Past midnight");
	assert.equal(sum("12:30-13:30"), "1 hour");
	// Ratios stay ratios.
	is("4:3", "1.33333333333"); is("16:9 - 4:3", "0.444444444444"); is("12:30", "0.4"); none("12:30 to tokio");
});
test("a sum that is still being typed is one that has begun, and a name with a number is not", () => {
	for (
		const whole of [
			"5 km in miles", "18% of 64", "30 usd in eur", "15:00 in tokyo", "3 pm in new york", "12 * (3 + 4)", "sqrt(16) + 1",
			"5 ft 7 in to cm", "3 fluid ounces in ml", "$30 in eur", "100 km per hour in mph", "255 in hex", "(2 + 3) * 4"
		]
	)
		for (let n = whole.search(/[\d($]/) + 1; n <= whole.length; n++) assert.ok(begun(whole.slice(0, n)), whole.slice(0, n));
	for (
		const line of [
			"", "cat", "km", "7 zip", "1password", "2 little pigs", "area 51", "hal 9000", "5 km in constructor", "blade runner 2049",
			"15:00 in nowhere", "x".repeat(300)
		]
	) assert.equal(begun(line), false, line);
});

test("where a comma stands before the decimals", () => {
	const comma = { comma: true };
	is("1.299 € + 99 €", "1398.00", "EUR", comma);
	is("€1.299 * 2", "2598.00", "EUR", comma);
	is("1.299,50 EUR * 2", "2599.00", "EUR", comma);
	is("1,799 € * 40", "71.96", "EUR", comma);
	is("1.299 €/3", "433.00", "EUR", comma);
	is("1,234 kg in g", "1234", "g", comma);
	is("1.234 kg in g", "1234", "g", comma);
	is("1,234.56 * 2", "2469.12", "", comma);
	is("1,234 kg in g", "1 234 000".replace(/ /g, ""), "g");
	is("ans * 2", "2.468", "", Object.assign({ last: "1.234" }, comma));
});

// The same lines as in utakata/crates/think/tests/life.rs: what could mean several things gets no answer in either.
test("nothing is guessed", () => {
	for (
		const line of [
			"10% 200", "10% over 200", "20% 80 + 5", "2x + 1", "2x - 1", "5 + + 3", "20 c * 2", "50c * 3", "3 * 20 f", "10% of 20 c",
			"3 x 4 m", "10 x 15 cm", "12 x 2.5 m", "3 x 4 x 2 m", "1.200 EUR * 12", "$1.200 * 12", "100.000 EUR / 12", "1.200 EUR",
			"24/12/2026", "12/24/2026", "24/12/2026 + 1", "2026/12/24", "12:30 + 1:15", "9:30 * 2", "24:30 - 1:00", "25:00 - 1:00"
		]
	) none(line);
	none("12 + 1:15");
	// What is close to these and has one meaning.
	is("10 % 3", "1"); is("10%3", "1"); is("10% * 200", "20"); is("10% / 2", "0.05"); is("+5 - 3", "2"); is("3 * (+2)", "6");
	is("2 x -3", "-6"); is("2 c * 3 in ml", "1419.53", "ml"); is("20 c / 2", "10", "°C"); is("3 x 4", "12");
	is("12 * 2.5 m", "30", "m"); is("3 x 4 km", "12", "km"); is("3 x 4 m²", "12", "m²"); is("3 m x 4 m", "12", "m²");
	is("1.749 EUR * 45", "78.71", "EUR"); is("1,200 EUR * 12", "14400.00", "EUR"); is("1.200 kg * 12", "14.4", "kg");
	is("max(1,5; 2)", "2", "", { comma: true });
});
test("times of day turned round are the shorter way with a minus, and go past midnight with \"to\"", () => {
	is("17:30 - 9:15", "8.25", "hours"); is("22:00 - 6:00", "8", "hours"); is("6:00 - 22:00", "16", "hours");
	is("24:00 - 1:00", "1", "hour"); is("22:00 - 24:00", "2", "hours"); is("24:00 - 22:00", "2", "hours");
	is("0:00 - 24:00", "24", "hours"); is("17:30 to 9:15", "15.75", "hours"); is("22:00 to 6:00", "8", "hours");
	assert.equal(solve("17:30 - 9:15").note, "8 h 15 min"); assert.equal(solve("22:00 - 6:00").note, "Past midnight");
	none("9:00 - 9:00");
});
test("the launcher takes no name with a number for a sum", () => {
	for (
		const line of [
			"7zip", "2048", "mp3", "mp4 to mp3", "gimp 3", "h264", "notes 2026", "notes-2026", "notes_2026.md", "room 12-14",
			"step 2 of 5", "open 24/7", "log 2026-12", "python 3.12", "2 in 1", "9 to 5", "1920x1080", "c++ 20", "utf-8", "x-3", "-1", "+1",
			"50%", "100 %", "24.12.2026", "24/12/2026", "192.168.1.1", "blink-182", "c/2026", "e-3", "7 days to"
		]
	) assert.equal(sum(line), null, line);
	assert.ok(asks("12-14") && asks("50% of 3") && asks("pi/2") && !asks("50%") && !asks(undefined));
});
