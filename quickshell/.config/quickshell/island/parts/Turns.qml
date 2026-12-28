import QtQuick
import qs
import qs.seseragi

// Makes parts of a panel in the first three pictures after it has set out, so that it sets out at once. Until then it is
// still behind the edge and not to be read (Bar.qml, seenAt), so nobody sees a part missing. The panel has to have
// its size without them.
//
//     Turns { id: turns; of: root }
//     Loader { id: some; active: false; Component.onCompleted: turns.wait(() => some.active = true, 3, 1) }
//
// The first number says how much work it is beside the others, the second how far down it stands: a panel comes with its
// lower end ahead, so what stands lowest is made first. `of` is the panel: the more of it can be read, the more parts are
// there, however late a picture comes. Leave it out for what is not in sight.
FrameAnimation {
	id: root
	property var waits: []
	property Item of: null
	readonly property real seen: { let o = of ? 1 : 0; for (let p = of; p; p = p.parent) o *= p.opacity; return o; }
	// How many parts may still wait at that.
	function may(): int { return Desk.rail ? 0 : seen > 0.95 ? 0 : seen > 0.6 ? 1 : 2; }
	onSeenChanged: if (seen > 0.1 && waits.length) { begin(); if (left > may()) { part(left - may()); fed = true; } }
	property int left: 3
	// The first picture is the one it sets out in.
	property bool out: false
	// This picture had its part already.
	property bool fed: false
	function wait(make: var, work: real, place: real) {
		if (Water.reduced || seen > 0.1 || !left) { make(); return; }
		waits.push({ make: make, work: work, place: place });
		running = true;
	}
	// All of them now, for whoever needs one.
	function now() { left = 0; running = false; for (const w of waits.splice(0)) w.make(); }
	function begin() {
		if (out) return;
		out = true; waits.sort((a, b) => a.place - b.place);
		if (Desk.rail) left = 2;
	}
	// From the left it comes with its side ahead, and all lines are in sight at once: one half is made as soon as the
	// first picture is out, the other before the next one.
	property Connections sent: Connections {
		target: root.of?.Window.window ?? null; enabled: Desk.rail && root.running && !root.out
		function onFrameSwapped() { if (root.waits.length && !root.out) { root.begin(); root.part(1); } }
	}
	function part(due: int) {
		if (due >= left) { now(); return; }
		let work = waits.reduce((sum, w) => sum + w.work, 0) / left * due;
		left -= due;
		while (waits.length && work > 0) { const w = waits.pop(); work -= w.work; w.make(); }
	}
	onTriggered: {
		const first = !out; begin();
		if (fed) fed = false; else if (!first || Desk.rail) part(1);
	}
}
