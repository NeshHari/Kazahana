import QtQuick
import qs.seseragi

// What a list shows, together with what has just left it: a row that is removed stays until it has
// closed, and a new one opens, so that the others move together and apart instead of jumping. Each
// row is known by its key and stays the same object.
//     Stays { id: come; items: Day.alarms; live: root.live }
//     ListView {
//         model: ScriptModel { values: come.all }
//         delegate: Item {
//             id: slot
//             required property var modelData
//             height: 60 * modelData.part
//             Row { height: 54; opacity: slot.modelData.seen; text: slot.modelData.item.name }
//         }
//     }
//
// Each has `item`, its latest value; `at`, its place among the items, -1 while it leaves; `there`;
// `part`, how far it is open, 0 to 1, and a little more on the way; and `seen`, its opacity. At
// rest `all` holds just the items.
QtObject {
	id: root
	property var items: []
	// The key of an item.
	property var key: it => it.id
	// What the items belong to, such as a day or a page. When that changes, the new ones are there at
	// once.
	property var of: null
	// While false nothing is animated.
	property bool live: true
	readonly property var all: kept
	readonly property bool moving: kept.some(s => s.open.moving)
	// Where item number `at` is in `all`, for a list's currentIndex.
	function place(at: int): int { return kept.findIndex(s => s.at === at); }

	// Private.
	property var kept: []
	property bool ready: false
	property bool cut: false
	readonly property Component one: Component {
		QtObject {
			id: stay
			property string key: ""
			property var item: null
			property int at: -1
			readonly property bool there: at >= 0
			readonly property real part: Math.max(0, open.value)
			// Whether it runs to a new place, instead of being put there.
			readonly property bool runs: root.settled && there && open.value > 0.5
			readonly property real seen: Math.max(0, Math.min(1, open.value * 1.6 - 0.6))
			readonly property Spring open: Spring {
				to: stay.there ? 1 : 0
				feel: Water.calm
				epsilon: 0.003
				onSettled: if (!stay.there) Qt.callLater(root.sweep)
			}
		}
	}
	function take() {
		const still = !ready || !live || cut, had = new Map(kept.map(s => [s.key, s])), next = [], seen = new Set();
		(items ?? []).forEach((it, i) => {
			let k = String(key(it));
			while (seen.has(k)) k += " ";
			seen.add(k);
			const was = had.get(k), s = was ?? one.createObject(root, { key: k, item: it, at: i });
			if (was) { s.item = it; s.at = i; }
			else if (!still) s.open.from(0);
			next.push(s);
		});
		// A row that leaves stays behind the one it was behind.
		if (!still) kept.forEach((s, i) => {
			if (seen.has(s.key)) return;
			s.at = -1;
			next.splice(i ? next.indexOf(kept[i - 1]) + 1 : 0, 0, s);
		});
		show(next);
		if (still) for (const s of next) s.open.from(1);
		else if (next.some(s => !s.there)) Qt.callLater(sweep);
	}
	// Drops the rows that have closed. It is called later, when this may be going away itself.
	function sweep() { if (ready && kept.some(s => !s.there && !s.open.moving)) show(kept.filter(s => s.there || s.open.moving)); }
	function show(next: var) {
		if (next.length === kept.length && next.every((s, i) => s === kept[i])) return;
		const out = kept.filter(s => !next.includes(s));
		kept = next;
		// Later, once the rows have let go of them.
		for (const s of out) s.destroy(1000);
	}
	function rest() { cut = false; }
	// Not at first, while the rows are only being laid out.
	property bool settled: false
	readonly property Timer laid: Timer { interval: 120; onTriggered: root.settled = true }
	function lay() { settled = false; if (live) laid.restart(); else laid.stop(); }
	onItemsChanged: if (ready) take()
	onOfChanged: if (ready) { cut = true; lay(); take(); Qt.callLater(rest); }
	onLiveChanged: if (ready) { lay(); if (!live) take(); }
	Component.onCompleted: { take(); ready = true; lay(); }
	Component.onDestruction: ready = false
}
