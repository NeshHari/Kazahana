import { test } from "node:test";
import assert from "node:assert/strict";
import * as S from "../signs.mjs";

const none = S.read(undefined), tray = n => Array.from({ length: n }, (_, i) => "tray:p" + (i + 1));
const list = (said, trays, more = {}) => S.row(said, trays).map(
	id => ({ id, says: true, urgent: false, loose: 40, tight: 25, ...more[id] })
);

test("without a choice the row is as it was", () => {
	assert.deepEqual(S.row(none), S.ITEMS);
	assert.deepEqual(S.row(none, tray(2)), ["tray:p1", "tray:p2", ...S.ITEMS]);
	const p = S.plan(none, list(none, tray(3)));
	assert.deepEqual([p.shown.length, p.hidden, p.arrow, p.brief, p.below], [14, [], false, false, false]);
});
test("damaged and unknown data does no harm", () => {
	for (
		const bad of [
			null, 3, "x", [], { order: 4, places: [], names: "n" },
			{
				order: [null, {}, "nobody", "tray:", "desk"], places: { bell: "gone", nobody: "off", __proto__: "off" },
				names: { bell: "x", "tray:a": 3 }
			}
		]
	)
		assert.deepEqual(S.read(bad), none);
	const said = S.read({ order: ["layout", "layout", "nobody", "bell"], places: { sound: "off", title: "tucked" }, more: 1 });
	assert.deepEqual(said, { order: ["layout", "bell"], places: { sound: "off", title: "tucked" }, names: {} });
	assert.deepEqual([...S.row(said)].sort(), [...S.ITEMS].sort());
});
test("the fourth program of the tray tucks away, unless it was asked for", () => {
	let p = S.plan(none, list(none, tray(6)));
	assert.deepEqual([p.hidden, p.arrow], [["tray:p4", "tray:p5", "tray:p6"], true]);
	const said = S.put(none, "tray:p6", "shown");
	p = S.plan(said, list(said, tray(6)));
	assert.deepEqual(p.hidden, ["tray:p3", "tray:p4", "tray:p5"]);
});
test("tucked away waits behind the arrow, off is nowhere, urgent comes out but never from off", () => {
	const said = S.read({ places: { battery: "tucked", sound: "off", weather: "tucked" } });
	let p = S.plan(said, list(said, []));
	assert.deepEqual(p.hidden, ["weather", "battery"]);
	assert.ok(!p.shown.includes("sound"));
	p = S.plan(said, list(said, [], { battery: { urgent: true }, sound: { urgent: true } }));
	assert.deepEqual(p.hidden, ["weather"]); assert.ok(p.shown.includes("battery") && !p.shown.includes("sound"));
	assert.equal(S.plan(none, list(none, []), { beyond: true }).arrow, true, "something is tucked away at the other end");
});
test("without room first the words go, then the least important, and none is lost", () => {
	const all = list(none, tray(2));
	for (let room = 700; room >= 60; room -= 7) {
		const p = S.plan(none, all, { room }), long = 12 + (p.arrow ? 24 : 0) + p.shown.length * (p.brief ? 25 : 40);
		assert.ok(long <= room, `${long} in ${room}`);
		assert.equal(p.shown.length + p.hidden.length, all.length);
		assert.equal(p.arrow, p.hidden.length > 0);
	}
	const p = S.plan(none, all, { room: 250 });
	assert.ok(p.shown.includes("layout") && p.shown.includes("battery"));
	assert.ok(p.hidden.includes("tray:p1") && p.hidden.includes("awake"));
	const said = S.put(none, "tray:p2", "shown");
	assert.ok(S.plan(said, all, { room: 250 }).shown.includes("tray:p2"), "asked for by hand, it stays");
});
test("opened it flows out, without words if need be, and else hangs in a second row", () => {
	const all = list(none, tray(8)), closed = S.plan(none, all, { room: 700 });
	const of = open => S.plan(none, all, { room: 700, open });
	assert.deepEqual([of(900).dense, of(900).below], [false, false]);
	assert.deepEqual([of(740).dense, of(740).below], [true, false]);
	assert.deepEqual([of(650).dense, of(650).below], [false, true]);
	for (const o of [900, 740, 650]) assert.deepEqual(of(o).shown, closed.shown, "what is shown stays as it is");
});
test("moved within the row, and as at first where it was not", () => {
	let said = S.put(none, "bell", "shown", "layout");
	assert.deepEqual(S.row(said).slice(-3), ["battery", "bell", "layout"]);
	said = S.put(said, "keyboard", undefined, "");
	assert.equal(S.row(said).at(-1), "keyboard"); assert.equal(said.places.keyboard, undefined);
	assert.deepEqual(S.put(said, "title", "off", "bell").order, said.order, "the other end has no order");
	said = S.put(none, "tray:p2", "tucked", "tray:p1", tray(2));
	assert.deepEqual(S.row(said, []).slice(0, 2), ["tray:p2", "tray:p1"], "a program keeps its place while it does not run");
	assert.deepEqual(S.row(said, ["tray:new"]).slice(0, 3), ["tray:p2", "tray:p1", "tray:new"]);
});
test("which place it is carried over", () => {
	const at = near => S.slot([20, 30, 40], near);
	assert.deepEqual([-50, 0, 10, 11, 35, 36, 70, 71, 500].map(at), [0, 0, 0, 1, 1, 2, 2, 3, 3]);
});
test("on either side of the arrow, and right before it", () => {
	const row = ["a", "b", "c", "d"], open = ["a", "b", "more", "c"];
	assert.deepEqual(S.aim(open, 0, row, "d"), { where: "tucked", next: "a" });
	assert.deepEqual(S.aim(open, 2, row, "d"), { where: "tucked", next: "c" });
	assert.deepEqual(S.aim(open, 3, row, "d"), { where: "shown", next: "c" });
	assert.deepEqual(S.aim(open, 4, row, "d"), { where: "shown", next: "" });
	assert.deepEqual(S.aim(["more", "c"], 0, row, "d"), { where: "tucked", next: undefined });
});
test("programs of the tray are known by what stays the same", () => {
	assert.equal(S.key("spotify-client", "Spotify"), "tray:spotify-client");
	assert.equal(S.key("chrome_status_icon_1", "", "Discord - 3 unread"), "tray:Discord");
	assert.equal(S.key("chrome_status_icon_2", "Slack (4)"), S.key("chrome_status_icon_1", "Slack"));
	assert.deepEqual(S.keys([{ id: "a" }, { id: "a" }, { id: "b" }, { id: "" }]), ["tray:a", "tray:a #2", "tray:b", "tray:program"]);
	assert.equal(S.called("tray:nm-applet"), "Nm");
	assert.equal(S.called("tray:spotify-client"), "Spotify");
	assert.equal(S.called("tray:x", "My Program"), "My Program");
	assert.equal(S.called("tray:x", "My\r\nown\tProgram"), "My own Program");
});
test("an icon that is not there is never asked for", () => {
	const known = n => n === "mail";
	assert.deepEqual(S.icons("image://icon/mail", known), ["image://icon/mail"]);
	assert.deepEqual(S.icons("image://icon/gone", known), []);
	assert.deepEqual(S.icons("", known), []);
	assert.deepEqual(S.icons("image://icon/a b?path=/opt/x", known), ["file:///opt/x/a%20b.svg", "file:///opt/x/a%20b.png", "file:///opt/x/a%20b"]);
	assert.deepEqual(S.icons("image://icon//opt/x/a.png", known), ["file:///opt/x/a.png"]);
	assert.deepEqual(S.icons("image://qspixmap/1/2", known), ["image://qspixmap/1/2"]);
});
