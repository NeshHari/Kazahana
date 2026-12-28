// What Utakata's page works out has to be what Utakata does: the examples are those of its README, of
// utakata/crates/think/WORDS.md and of the tests of solve.rs. node --test site/sums.test.mjs
import assert from "node:assert";
import { readFileSync } from "node:fs";
import test from "node:test";
import { find, grips, moved, read, said, seek, step } from "./sums.mjs";

const answer = (text, line) => { const l = read(text).lines.at(line ?? -1); return l?.shown ? said(l).replace(/\u202f/g, " ") : ""; };
const NOTE = "math\nrent: 900 EUR\npower: 65 EUR";

test("the answers are Utakata's", () => {
	for (
		const [line, is] of [
			["total / 3", "321.67 EUR"], ["rent * 12", "10 800.00 EUR"], ["132 EUR between 5 people", "26.40 EUR"],
			["loan 200000 EUR at 4% over 30 years", "954.83 EUR/month"], ["20% of 80", "16"], ["80 + 19%", "95.2"], ["20% off 80", "64"],
			["(7 + 3) * 2", "20"], ["2^10", "1 024"], ["3 nights at 95 EUR", "285.00 EUR"], ["Dinner on Friday", ""], ["power", "65.00 EUR"]
		]
	) assert.equal(answer(`${NOTE}\n${line}`), is, line);
	assert.equal(answer("Trip\n2 + 2"), ""); assert.equal(answer("Trip\n2 + 2 ="), "4");
	assert.equal(said(read("sum\ncoffee 3.50 EUR\ntaxi 12 EUR\n2 * 4 EUR").foot), "23.50 EUR");
	assert.equal(answer("sum\ncoffee 3.50 EUR"), "");
	// These stand in Utakata's own list too.
	const words = readFileSync(new URL("../utakata/README.md", import.meta.url), "utf8");
	for (
		const l of [
			"132 EUR between 5 people     26.40 EUR", "loan 200000 EUR at 4% over 30 years   954.83 EUR/month",
			"rent * 12                    10 800.00 EUR"
		]
	) assert.ok(words.includes(l), l);
});
test("a step is as large as Utakata's", () => {
	for (
		const [from, n, to] of [
			["900", 1, "910"], ["900", -90, "0"], ["900", 11, "1010"], ["4.5", 1, "4.6"], ["20", 1, "21"], ["80", -1, "79"],
			["990", 1, "1000"], ["39.99", 1, "40.99"], ["4.50", 1, "4.60"], ["84.50", -1, "84.40"], ["250000", 1, "251000"],
			["145", 1, "150"]
		]
	) assert.equal(moved(from, n), to, from);
	assert.equal(step("0"), 1);
	assert.deepEqual(grips("80 EUR + 19% x2").length, 2);
});
test("an answer that is set finds the number behind it", () => {
	const ways = (text, goal) => seek(text, text.split("\n").length - 1, goal).map(
		w => `${w.name}${w.name ? " " : ""}${w.from} → ${w.to}${w.exact ? "" : " ~"}`
	);
	assert.deepEqual(ways("math\nrent: 900 EUR\nrent * 12", 15000), ["rent 900 → 1250"]);
	assert.deepEqual(ways("math\n1000 / 8", 250), ["8 → 4", "1000 → 2000"]);
	assert.deepEqual(ways("math\nrent: 900 EUR\nrent * 12", 11000), ["rent 900 → 916.67 ~"]);
	assert.deepEqual(ways("math\nrent: 900 EUR\nrent * 12", 10800), []);
	// 12.08 comes out even and the rent does not, but it is the rent that is meant.
	assert.deepEqual(ways("math\nrent: 1250 EUR\nrent * 12", 15100), ["rent 1250 → 1258.33 ~", "12 → 12.08"]);
	assert.equal(ways("math\nrent: 1250 EUR\nyearly: rent * 12", 15100)[0], "rent 1250 → 1258.33 ~");
	// The number that is held stays the one, whatever else would come out more even.
	for (const [n, to] of [[1000 / 7.5, "7.5"], [1000 / 7.123, "7.123"]])
		assert.deepEqual(seek("math\n1000 / 8", 1, n, undefined, { line: 1, at: [7, 8] }).map(w => w.to), [to]);
});
test("a note is found by what one remembers of it", () => {
	const now = new Date(2026, 11, 26, 15).getTime(), day = 864e5;
	const notes = [
		{ title: "Ferry to Naoshima", text: "9:12 from Uno", at: now - 8 * day },
		{ title: "Weekend", text: "- [x] film\n- [ ] book the ferry", at: now - day },
		{ title: "Harbour", text: "![](a.png)", at: new Date(2026, 3, 9).getTime() },
		{ title: "Rent", text: "math\nrent: 850 EUR", at: new Date(2025, 5, 1).getTime() }
	];
	const all = q => find(notes, q, now).map(n => n.title);
	assert.deepEqual(all("ferry"), ["Ferry to Naoshima", "Weekend"]);
	assert.deepEqual(all("ferry last week"), ["Ferry to Naoshima"]);
	assert.deepEqual(all("last week fery"), ["Ferry to Naoshima"]);
	assert.deepEqual(all("todo"), ["Weekend"]);
	assert.deepEqual(all("photos since March"), ["Harbour"]);
	assert.deepEqual(all("rent 2025"), ["Rent"]);
	assert.deepEqual(all('"the ferry"'), ["Weekend"]); assert.deepEqual(all("ferry train"), []);
	assert.equal(all("").length, 4);
});
