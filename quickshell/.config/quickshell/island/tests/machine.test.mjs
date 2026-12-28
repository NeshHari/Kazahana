import test from "node:test";
import assert from "node:assert/strict";
import { size, rate, part, percent, lasting, roof, laid, line, busy, fewer } from "../machine.mjs";

test("sizes read like a person would say them", () => {
	assert.equal(size(0), "0 B");
	assert.equal(size(999), "999 B");
	assert.equal(size(1500), "1.5 KB");
	assert.equal(size(999999), "1.0 MB");
	assert.equal(size(16 * 1024 ** 3, 1024), "16 GB");
	assert.equal(size(null), "");
	assert.equal(part(7.4 * 1024 ** 3, 16 * 1024 ** 3, 1024), "7.4 of 16 GB");
	assert.equal(part(4e8, 2e9), "400 MB of 2.0 GB");
	assert.equal(rate(0), "0 KB/s");
	assert.equal(rate(12), "< 1 KB/s");
	assert.equal(rate(undefined), "0 KB/s");
	assert.equal(rate(2.44e6), "2.4 MB/s");
	assert.equal(percent(1.2), "100%");
	assert.equal(percent(NaN), "0%");
});
test("times", () => {
	assert.equal(lasting(20), "less than a minute");
	assert.equal(lasting(11400), "3 h 10 min");
	assert.equal(lasting(86400), "1 day");
	assert.equal(lasting(86400 * 3 + 7200), "3 days 2 h");
});
test("the scale is a round number above the highest", () => {
	assert.equal(roof(0), 50000);
	assert.equal(roof(1.2e6), 2e6);
	assert.equal(roof(5e6), 5e6);
	assert.equal(roof(5.1e6), 1e7);
});
test("readings lie at their second, a late one leaves no hole, a pause does", () => {
	const at = s => ({ at: 1e6 + s * 1000, v: s });
	assert.deepEqual(laid([], 3, r => r.v), [null, null, null]);
	assert.deepEqual(laid([at(0), at(1), at(3)], 5, r => r.v), [null, 0, 1, 2, 3]);
	assert.deepEqual(laid([at(0), at(1), at(5)], 5, r => r.v), [1, null, null, null, 5]);
	assert.deepEqual(laid([at(-900), at(1)], 2, r => r.v), [null, 1]);
});
test("the line goes through what was read, never past it, and leaves holes open", () => {
	const d = line([0, 1, 1, 0, null, 0.5, 0.2], 60, 101.5, 1, false, false);
	assert.equal(d.match(/M/g).length, 2);
	const ys = [...d.matchAll(/(-?[\d.]+) (-?[\d.]+)/g)].map(m => +m[2]);
	assert.ok(Math.min(...ys) >= 1.5 && Math.max(...ys) <= 101.5, d);
	assert.ok(line([1, 1], 10, 11.5, 1, true, true).startsWith("M0.0 0L0.0 10.0"));
	assert.equal(line([null, 1, null], 10, 10, 1, false, false), "");
});
test("what it is doing", () => {
	assert.equal(busy(0.01, null, ""), "Hardly anything to do");
	assert.equal(busy(0.3, { cpu: 0.2 }, "Firefox"), "Mostly Firefox");
	assert.equal(busy(0.95, { cpu: 0.2 }, "Firefox"), "As much as it can");
});
test("a large screen offers six sizes and not eight, with the one in use and the recommended one among them", () => {
	const third = 160 / 120, all = [1, 1.25, third, 1.5, 1.6, 2, 2.5, 3];
	assert.deepEqual(fewer(all, [2, 2], 6), [1, 1.25, 1.5, 2, 2.5, 3]);
	assert.deepEqual(fewer(all, [2, 1.6], 6), [1, 1.25, 1.6, 2, 2.5, 3]);
	assert.deepEqual(fewer(all, [third, 2], 6), [1, third, 1.5, 2, 2.5, 3]);
	assert.deepEqual(fewer([1, 1.25, 1.5], [1], 6), [1, 1.25, 1.5]);
});
