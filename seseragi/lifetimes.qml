import QtQuick
import Quickshell
import Quickshell.Io

// Tests every part without a screen: destroyed while it moves, used wrongly, taken by a
// hand, and in the examples of README.md. `qs -p seseragi/lifetimes.qml` ends with
// "ALL OK" or "FAILED".
ShellRoot {
	id: root
	property int failed: 0
	function check(what, good) { if (!good) failed++; console.log(good ? "ok    " : "FAILED", what); }
	function tick(n) { for (let i = 0; i < n; i++) Water.tick(1 / 60); }

	Component { id: countOne; Spring { property int times: 0; onSettled: times++ } }
	Component { id: countRow; Body { property int times: 0; onSettled: times++ } }
	Component { id: plain; Spring {} }
	Component {
		id: model
		QtObject {
			id: m
			property int count: 3
			property Instantiator kids: Instantiator { model: m.count; delegate: Spring { to: 0; Component.onCompleted: to = 100 } }
		}
	}
	Component { id: shrink; Spring { property var house: null; onValueChanged: if (house && value > 20) house.count = 0 } }
	Component { id: oozes; Ooze { basin: Qt.rect(-300, -200, 800, 600) } }
	// For from(): `to` is bound, and it may start from somewhere else.
	Component { id: bound; Spring { property bool up: false; to: up ? 1 : 0; epsilon: 0.002 } }
	Component { id: again; Spring { property int times: 0; onSettled: if (times++ < 3) to = to ? 0 : 100 } }

	Component { id: hands; Hand { property real t: 0; clock: () => t } }
	Component { id: ownHand; Hand { } }
	Component { id: waves; Wave { property int times: 0; onSettled: times++ } }
	Component { id: tints; Tint { } }
	Component { id: rolls; Roll { } }
	Component { id: strands; Item {
		id: host
		property alias foam: strand
		property alias soaps: soaps
		property alias spout: spout
		property int rests: 0
		property int homes: 0
		Foam {
			id: strand
			count: 5
			place: 2
			area: Qt.size(800, 500)
			home: Qt.rect(340, 0, 120, 30)
			onSettled: host.rests++
			onGone: host.homes++
		}
		Spout { id: spout; foam: strand }
		Repeater { id: soaps; model: strand.count; Soap { required property int modelData; foam: strand; index: modelData } } } }
	Component { id: pools; Pool { width: 400; height: 100 } }
	Component { id: drops; Drop { } }
	Component { id: pours; Pour { } }
	Component {
		id: ponds
		Pond {
			id: pond
			property int times: 0
			property bool second: false
			property alias one: one
			property alias two: two
			pad: 10; holds: second ? two : one; onSettled: times++
			Item { id: one; implicitWidth: 101.3; implicitHeight: 40 }
			Item { id: two; implicitWidth: 300; implicitHeight: 200 }
		}
	}
	FileView { id: readme; path: Qt.resolvedUrl("README.md"); blockLoading: true }
	Item { id: stage }

	Timer {
		id: end
		interval: 10
		onTriggered: {
			tick(3);
			check("bubbles: destroyed while they move, nothing of them is left", !Water.springs.some(s => s instanceof Foam));
			console.log(root.failed ? "FAILED " + root.failed : "ALL OK");
			Qt.exit(root.failed);
		}
	}

	Component.onCompleted: {
		// A list that empties itself in the middle of a frame, before and after
		// the one that empties it.
		const a = model.createObject(root), s = shrink.createObject(root, { house: a }), b = plain.createObject(root);
		s.to = 100; b.to = 100;
		const c = model.createObject(root), t = shrink.createObject(root, { house: c });
		t.to = 100;
		tick(200);
		check("the others arrive when some vanish mid-frame", b.value === 100 && s.value === 100 && t.value === 100);
		check("and the clock stands still", Water.moving === 0 && Water.springs.length === 0);
		const d = plain.createObject(root); d.to = 50; tick(200);
		check("later ones still move", d.value === 50);
		const e = again.createObject(root); e.to = 100; tick(1000);
		check("one that sets off again as it lands", e.times === 4 && Water.moving === 0);
		const f = plain.createObject(root);
		Water.springs.push({ advance() { throw new Error("broken on purpose"); } });
		f.to = 10;
		tick(200);
		check("one that fails does not stop the rest", f.value === 10 && Water.moving === 0);
		const one = countOne.createObject(root), row = countRow.createObject(root, {to: [0,0]});
		one.to = 80; row.to = [20,40];
		Water.reduced = true;
		tick(3);
		check("turning motion off mid-flight finishes both once",
			one.value === 80 && one.times === 1 && row.values[1] === 40 && row.times === 1 && Water.moving === 0);
		one.to = 30; row.to = [50,60];
		check("a reduced transition still runs its completion",
			one.times === 2 && row.times === 2 && one.value === 30 && row.values[0] === 50 && !Water.clock.running);
		one.jump(5);
		check("an explicit jump stays silent", one.times === 2);
		Water.reduced = false;
		one.to = 10; row.to = [0,0]; tick(200);
		check("motion resumes cleanly", one.times === 3 && row.times === 3 && Water.moving === 0);
		const g = bound.createObject(root); g.from(1); tick(200);
		check("from() flows down to a bound `to`", g.value === 0 && g.to === 0);
		g.up = true; tick(200);
		check("and the binding still leads afterwards", g.to === 1 && g.value === 1);
		const h = bound.createObject(root, { up: true }); h.from(0); h.up = false; tick(200);
		check("from() keeps the binding through a change mid-flight", h.to === 0 && h.value === 0 && Water.moving === 0);
		const y = oozes.createObject(root);
		check("honey says that it lies there before anything has landed", y.covered === 1 && y.sunk === 1 && !y.active);
		y.lean = Qt.point(1500, 0); y.touch(1500); let had = [y.covered, y.sunk], grows = had[0] < 0.5 && had[1] === 0;
		for (let i = 0; i < 12; i++) { tick(1); grows = grows && y.covered >= had[0] && y.sunk >= had[1]; had = [y.covered, y.sunk]; }
		check("honey runs out and never back", grows && had[0] > 0.5 && y.active);
		y.touch(0); y.x = 40;
		check("a second drop leaves the first where it was", y.older.length === 1 && y.older[0].x === 0 && y.covered < 0.5);
		tick(26); check("the first ends by itself", y.older.length === 0 && y.active);
		tick(60); check("and both lie flat", !y.active && y.covered === 1 && y.sunk === 1 && Water.moving === 0);
		y.lean = Qt.point(0, 0); y.touch(0); tick(3); const reached = y.covered; y.x += 60; y.basin = Qt.rect(-360, -200, 800, 600);
		check(
			"carried on while it runs, its basin stays where it is in the same frame",
			y.form[0] === 100 && y.covered > 0 && y.covered !== reached
		);
		y.x -= 60; y.basin = Qt.rect(-300, -200, 800, 600); tick(60);
		y.touch(900); tick(3); Water.reduced = true; tick(1);
		check("honey is at rest at once when motion is turned off", !y.active && y.covered === 1 && Water.moving === 0);
		y.touch(900); check("and does not begin", !y.active && y.sunk === 1);
		Water.reduced = false; y.touch(900); tick(2); y.stop(); tick(1); check("stopped, it is gone", !y.active && Water.moving === 0);
		y.destroy();
		usedWrongly(); byHand(); newParts(); bubbles(); bodies(); examples();
		// Destroyed while they move. That happens only after this function, so `end` checks it.
		const last = strands.createObject(root);
		last.foam.out = true;
		tick(8);
		check("bubbles: under way", Water.moving > 0);
		last.destroy();
		end.start();
	}

	function bubbles() {
		const h = strands.createObject(root), f = h.foam, all = () => Array.from({ length: h.soaps.count }, (_, i) => h.soaps.itemAt(i));
		tick(2); check("bubbles: in the pill there are none", !f.moving && !h.spout.visible && all().every(s => !s.visible));
		f.out = true; tick(12); check("bubbles: they hang from the pill", f.moving && h.spout.visible);
		f.out = false; tick(6); f.out = true; tick(200);
		check(
			"bubbles: turned round, they are out and at rest",
			h.rests === 1 && h.homes === 0 && Water.moving === 0 && !h.spout.visible && all().some(s => s.visible)
		);
		const x = f.at(2).x;
		f.place = 3;
		tick(10);
		check("bubbles: one step, on the way", f.at(2).x < x && f.moving);
		f.place = 2;
		tick(200);
		f.take(400, 230); f.drag(300, 230); tick(3); const to = f.letGo(); f.place = to; tick(200);
		check("bubbles: a hand lets go of them at a whole one", to >= 0 && to < 5 && f.place === to && Water.moving === 0);
		f.burst(to);
		tick(6);
		check("bubbles: torn", h.soaps.itemAt(to).hole > 0);
		tick(200);
		check("bubbles: closed again, clear", f.at(to).empty === 1 && f.at(to).tear < 0 && Water.moving === 0);
		f.refill(to); tick(200); check("bubbles: and full", f.at(to).empty === 0);
		f.place = 4;
		tick(5);
		f.count = 1;
		f.place = 0;
		tick(200);
		check("bubbles: one left", f.from === 0 && f.till === 0);
		f.count = 0;
		tick(200);
		check("bubbles: none left", f.till < f.from && Water.moving === 0);
		f.count = 5; f.poke(9, 0, 0, 1); f.burst(-1); f.refill(77); tick(200);
		Water.reduced = true;
		f.place = 3;
		check("bubbles: without motion they are there", Math.abs(f.at(3).x - 400) < 1 && Water.moving === 0);
		f.out = false;
		check("bubbles: and gone", f.till < f.from && h.homes === 1);
		Water.reduced = false;
		h.destroy();
	}
	function usedWrongly() {
		const a = plain.createObject(root); a.to = NaN;
		check(
			"a goal that is no number is said, and the clock rests",
			a.value === 0 && Water.moving === 0 && Water.said.some(t => t.includes("Spring: `to` is NaN"))
		);
		a.to = 10; tick(3); a.to = NaN; tick(3);
		check("also halfway", Water.moving === 0 && !a.moving); a.to = 20; tick(200);
		check("and it goes on once it is one again", a.value === 20);
		const n = Water.said.length;
		a.feel = [0.4]; a.to = 50; a.to = 60;
		check(
			"a wrong character is said once, and it is simply there", a.value === 60 && Water.moving === 0 && Water.said.length === n + 1
		);
		a.feel = Water.flow; a.to = 0; tick(3); a.feel = undefined; tick(1);
		check("also when it turns wrong halfway", a.value === 0 && !a.moving && Water.moving <= 0);
		const b = countRow.createObject(root); b.to = [0, NaN]; b.to = 5; tick(2);
		check("a row with something in it that is no number", Water.moving === 0 && Water.said.some(t => t.includes("Body")));
	}
	function byHand() {
		const s = plain.createObject(root, { to: 0, epsilon: 0.001 }),
			h = hands.createObject(root, { spring: s, gain: -0.01, low: -1, high: 1, give: 0.2 });
		s.to = 1; tick(4); const at = s.value;
		h.take(500); check("a hand takes it where it is", s.held && s.value === at && !s.moving);
		tick(2); check("and the clock has nothing to do", Water.moving === 0);
		s.to = 0; tick(5); check("a new goal waits until it is let go", s.value === at);
		for (let i = 1; i <= 10; i++) { h.t += 0.01; h.moveTo(500 - 6 * i); }
		check("it goes where the hand goes", Math.abs(s.value - at - 0.6) < 1e-9 || s.value > 1);
		check("at the hand's speed", Math.abs(h.speed + 600) < 1);
		h.move(-500); check("past the end it gives less and less", s.value > 1 && s.value < 1.2);
		h.move(500); h.t += 0.3; let end = -9;
		h.letGo(e => { end = e; s.to = 0; });
		check("a hand that rested throws nothing", s.velocity <= 0 && Math.abs(end - at - 0.6) < 0.3 && s.moving && !h.held);
		tick(300); check("and it comes to rest at its goal", s.value === 0 && Water.moving === 0);
		h.take(0); for (let i = 1; i <= 8; i++) { h.t += 0.01; h.move(-5); } h.letGo(e => end = e); const v = s.value;
		check("thrown, it goes on as fast as the hand", v > 0.44 && end > 0.4 + 0.5); tick(300);
		// The hands above had a made-up clock. This one uses the real one.
		const own = ownHand.createObject(root, { spring: s });
		own.take(0);
		own.move(3);
		check("a hand by the real clock", own.held && s.value === 3);
		own.letGo();
		check("lets go", !own.held);
		tick(300);
		const f = plain.createObject(root, { follow: true, feel: Water.snap }); let x = 0;
		for (let i = 0; i < 60; i++) { f.to = x += 15; tick(1); }
		check("one that follows keeps up with what moves", Math.abs(f.value - x) < 1);
		tick(200);
		check("and rests", f.value === x && Water.moving === 0);
	}
	function newParts() {
		const w = waves.createObject(root, { count: 6, from: 2, gap: 0.03 }); w.on = true; tick(6);
		check("a wave goes outward", w.values[2] > w.values[3] && w.values[3] > w.values[4] && w.values[1] === w.values[3]);
		w.on = false; tick(300); check("and back", w.values.every(x => x === 0) && w.times === 1 && Water.moving === 0);
		w.on = true; tick(300); check("and is all there", w.values.every(x => x === 1));
		w.count = 9;
		check("more of them are there at once", w.values.length === 9 && w.values[8] === 1);
		Water.reduced = true;
		w.on = false;
		check("without motion too", w.values[0] === 0 && w.times === 3);
		Water.reduced = false;
		const c = tints.createObject(root, { to: "#ff0000" }); check("a colour begins as itself", Qt.colorEqual(c.value, "#ff0000"));
		c.to = "#0066ff";
		tick(6);
		check("and flows", c.moving && !Qt.colorEqual(c.value, "#ff0000") && !Qt.colorEqual(c.value, "#0066ff"));
		tick(200);
		check("to exactly the other", Qt.colorEqual(c.value, "#0066ff"));
		c.to = "#0066ff";
		c.to = "transparent";
		tick(6);
		check("what fades keeps its colour", c.value.b > 0.9 && c.value.a < 0.9);
		tick(200);
		check("until it is gone", c.value.a === 0 && Water.moving === 0);
		const r = rolls.createObject(stage, { text: "9:59" }); const wide = r.implicitWidth;
		check("a number stands still at first", Water.moving === 0 && wide > 0);
		r.text = "10:00";
		tick(3);
		check("rolls", r.moving && r.implicitWidth > wide);
		tick(200);
		check("and stands", !r.moving && Water.moving === 0);
		r.text = "80%";
		r.text = "";
		tick(200);
		check("also with nothing to say", r.implicitWidth === 0);
		const p = pools.createObject(
			stage, { a: Qt.rect(20, 20, 100, 34), b: Qt.rect(124, 20, 34, 34), f: Qt.rect(300, 20, 34, 34), reach: 26 }
		);
		check("liquid of one colour", p.toned === 0); p.toneB = "red"; check("and of more", p.toned === 1);
		const d = drops.createObject(root, { width: 100, height: 20, feel: Water.drop });
		d.x = 3000;
		d.now();
		let top = 0;
		for (let i = 0; i < 200; i++) { tick(1); top = Math.max(top, d.right); }
		check("a drop sent far swings no further than it may", top > 3101 && top < 3113 && d.left === 3000);
		const o = pours.createObject(root),
			lies = x => o.shown && !o.moving && o.headX === x && o.tailX === x && o.thread <= o.headH && Water.moving === 0;
		o.go(0, 0, 40, 30, 9);
		tick(6);
		check("honey wells up where it is sent", o.moving && o.headX === 20 && o.there > 0.2 && o.there < 1);
		tick(60);
		check("and lies there", lies(20));
		o.go(300, 0, 40, 30, 9); tick(6); const met = o.headX; check("its front runs ahead of its body", met > 20 && o.tailX < met - 20);
		o.go(0, 0, 40, 30, 9);
		check("turned round it goes on from where it is", o.headX === met);
		tick(60);
		check("and comes back", lies(20));
		o.hop(900, 0, 40, 30, 9);
		let between = 0;
		for (let i = 0; i < 60; i++) { tick(1); if (o.headX > 40 && o.headX < 900) between++; }
		check("a hop runs over nothing", !between && lies(920));
		o.leave();
		tick(60);
		check("it sinks in", !o.shown && Water.moving === 0);
		Water.reduced = true;
		o.go(0, 0, 40, 30, 9);
		check("and without motion it is there", lies(20));
		Water.reduced = false;
		o.hold(100, 140, 0, 30, 9, 40, true, 0); check("held by its sides it lies between them", lies(120));
		o.hold(100, 200, 0, 30, 9, 40, true, 0.9);
		check(
			"drawn out to the right its front is there, and it thins",
			o.headX + o.headW === 200 && Math.abs(o.tailX - o.tailW - 100) < 8 && Water.moving === 0
		);
		const thread = o.tailH;
		o.hold(100, 200, 0, 30, 9, 40, false, 0);
		check(
			"and to the left, thicker while nothing has gone ahead", o.headX - o.headW === 100 && o.tailX > o.headX && o.tailH > thread + 1
		);
		o.hold(100, 130, 0, 30, 9, 40, true, 0); check("and may be pressed together", o.headW === 15 && o.headX === 115);
		o.go(0, 0, 40, 30, 9);
		tick(60);
		o.go(300, 0, 40, 30, 9);
		tick(6);
		o.within = Qt.rect(100, 0, 240, 30);
		check("it stays inside what it is told to", o.tailX - o.tailW >= 100 && o.headX > o.tailX);
		o.within = Qt.rect(0, 0, 40, 30);
		tick(60);
		check("and lies where it is sent all the same", lies(320));
		o.within = Qt.rect(0, 0, 0, 0); o.hold(100, 130, 0, 30, 9, 40, true, 0);
		o.go(300, 0, 40, 30, 9); tick(3); check("let go it flows on from there", o.moving && o.headX > 115 && o.headX < 320); o.destroy();
	}
	function bodies() {
		tick(60); const q = ponds.createObject(stage);
		check(
			"a body has the size of what it holds, in whole dots, and is simply there",
			q.width === 122 && q.height === 60 && q.one.x === 10 && !q.two.visible && Water.moving === 0
		);
		q.second = true; tick(4); const wide = q.width, seen = q.two.x;
		check(
			"another thing in it: it flows to that size, and what is written stands still",
			wide > 125 && wide < 318 && q.moving && seen === 10 && q.two.visible && q.body.width === wide
		);
		q.second = false; check("turned round it goes on from there", Math.abs(q.width - wide) < 40); tick(200);
		check("and comes back", q.width === 122 && !q.moving && !q.two.visible && q.one.opacity === 1 && Water.moving === 0);
		q.one.implicitHeight = 44; check("a small change is followed as it is", q.height === 64 && !q.moving); q.one.implicitHeight = 40;
		q.stays = Item.Top;
		q.second = true;
		let still = true;
		for (let i = 0; i < 60; i++) { tick(1); still = still && q.two.parent.x + (q.goalWidth - q.width) / 2 === -q.body.x; }
		check("held by its middle, what is written stays in the middle", still && q.width === 320 && q.two.x === 10);
		q.stays = Item.TopLeft;
		q.second = false;
		tick(200);
		q.second = true; tick(4); const flowing = q.width; q.open = false;
		check("closed while its size flows it goes on from there", !q.gone && Math.abs(q.width - flowing) < 1);
		tick(2);
		check("and flows on while it closes", q.width > flowing && q.width < 320 && !q.gone);
		tick(200);
		check("until it is gone", q.gone && q.shown === 0);
		q.open = true;
		check("and opens anew", !q.gone);
		q.second = false;
		tick(200);
		q.seed = Qt.rect(-50, -40, 80, 30); q.seedRadius = 9; q.open = false; tick(4); const half = q.body.x;
		check("closed it goes back into what it came from", half < 0 && half > -50);
		q.open = true;
		tick(1);
		check("also turned round halfway", Math.abs(q.body.x - half) < 20 && q.shown > 0.05);
		q.open = false;
		tick(200);
		check(
			"until it is that, and nothing is drawn",
			q.body.x === -50 && q.body.width === 80 && q.corner === 9 && q.shown === 0 && Water.moving === 0
		);
		q.second = true;
		q.open = true;
		q.fit();
		check("opened with something else in it, it has that size at once", q.width === 320 && q.two.opacity === 1);
		tick(200);
		check(
			"and lies where it belongs",
			q.body.x === 0 && q.body.width === 320 && q.body.height === 220 && q.corner === 16 && Water.moving === 0
		);
		q.wide = 500;
		tick(3);
		check("a size of its own", q.moving && q.width < 500);
		tick(200);
		check("is flowed to as well", q.width === 500);
		q.holds = null; tick(200); check("with nothing in it it stays as large as it was", q.width === 500 && q.height === 220);
		Water.reduced = true;
		q.open = false;
		check("and without motion it is gone", q.shown === 0 && Water.moving === 0);
		q.open = true;
		Water.reduced = false;
		q.wide = 0; q.holds = q.one; tick(3); q.destroy();
		const e = pools.createObject(stage, { a: Qt.rect(20, 20, 100, 34), more: [Qt.rect(130, 20, 20, 20)] });
		check("liquid of more than six boxes", e.many && e.four.m11 === 130 && e.four.m31 === 20 && e.last.width === 0);
		e.destroy();
	}
	function examples() {
		const all = readme.text().split("```qml\n").slice(1).map(t => t.split("```")[0].replace(/^import .*$/gm, ""));
		check("there are examples", all.length > 8);
		for (const code of all) {
			let made = null;
			try {
				made = Qt.createQmlObject(
					"import QtQuick\nItem {\nwidth: 600; height: 400\nproperty bool open: false; property int chosen: 1; property int volume: 40\n"
						+ code + "\n}",
					stage, Qt.resolvedUrl("example.qml")
				);
			} catch (e) {
				console.log(e.qmlErrors?.map(x => x.lineNumber + ": " + x.message).join("; ") ?? e);
			}
			check("example: " + code.trim().split("\n")[0], made !== null);
			if (made) { made.open = true; made.chosen = 2; made.volume = 71; tick(3); made.open = false; tick(400); }
		}
		check("and all of them come to rest", Water.moving === 0);
	}
}
