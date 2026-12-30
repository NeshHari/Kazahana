import QtQuick
import Quickshell
import qs
import qs.parts
import qs.seseragi
import qs.seseragi.effects

// The workspaces and what is on each. Every workspace shows its number: with the icons of its programs
// beside it on a shared background, or alone and fainter if it is empty. Windows with the same icon
// share one, with a dot under it for each of them. The background is red where a window wants
// attention. Four programs or more are stacked: the front one, one behind it, and how many more
// there are. Under the pointer they come apart, and stay so while it is on the row. A drop in the
// accent colour lies under the workspace in use and runs from one to the next. In a row, or in a
// column in the left bar.
//
// A click goes there, and on a program of the workspace in use to its window. The wheel goes to the
// next workspace. A program can be dragged to another workspace.
Item {
	id: root
	property bool upright: false
	property var mine: null
	// The longest it may get; the icons move closer together then.
	property real room: 9999
	// The one under the pointer, or -1, and where its middle is.
	signal looked(int which, real middle)

	readonly property int at: mine?.ws ?? 0
	readonly property var list: Desk.ws.map((w, i) => {
		const by = new Map();
		for (const x of w.wins) {
			const looks = Programs.iconOf(x.app) || x.app, had = by.get(looks);
			if (had) {
				had.ids.push(x.id);
				if (x.front || x.focus) had.used = had.ids.length - 1;
				had.front = had.front || !!x.front;
				had.focus = had.focus || !!x.focus;
				had.urgent = had.urgent || !!x.urgent;
				if (x.front || x.focus) had.id = x.id;
			}
			else by.set(
				looks,
				{
					app: x.app, id: x.id, ids: [x.id], used: x.front || x.focus ? 0 : -1, front: !!x.front, focus: !!x.focus,
					urgent: !!x.urgent
				}
			);
		}
		return [...by.values()];
	})
	readonly property int icon: 18
	readonly property int gap: 2
	readonly property int step: icon + 4
	// The closest spacing at which they can still be told apart and hit.
	readonly property int tight: 13
	// How much of the icon behind shows beside the one in front.
	readonly property int peep: 10
	// On the side the column may be too short for the one that is apart. It and those after it then draw
	// together, so much around number and icons, and so much around the number of an empty one.
	readonly property int slack: 8
	readonly property int slackBare: 9
	// The workspace whose programs lie apart, or -1.
	property int apart: -1
	// Where the programs of a workspace lie: up to `most` side by side, more of them stacked, or where
	// they are apart, as many as `space` holds. { at: a place for each, or -1; long: how far they
	// reach; rest: how many are hidden; over: which lies on top; red: a hidden one wants
	// attention; pack: how far its ground is drawn together, from 0 to 1;
	// mute: there is no room to say how many are hidden }
	function lie(i: int, most: int, space: real): var {
		const all = list[i], n = all.length, at = all.map(() => -1);
		const over = Math.max(0, all.some(a => a.focus) ? all.findIndex(a => a.focus) : all.findIndex(a => a.front));
		const told = (long, rest) => ({
			at: at, long: long, rest: rest, over: over, red: all.some((a, k) => a.urgent && at[k] < 0), pack: 0,
			mute: crowded && i !== apart
		});
		if (n <= most || i === apart) {
			// Where room is short they move closer first, and only then are some hidden.
			// On the side they may show as little as a stacked one does, if all of them are seen that way.
			const even = (space - icon) / (n - 1), closest = upright && even >= peep ? peep : tight;
			const by = i === apart && n > 1 ? Math.max(closest, Math.min(step, even)) : step;
			const fits = i === apart && (n - 1) * by + icon > space + 0.5 ? Math.max(1, Math.floor((space - more(9) - icon) / by) + 1) : n;
			// The one in front is always shown.
			for (let k = 0; k < fits; k++) at[k === fits - 1 && over >= fits ? over : k] = k * by;
			return told(fits ? (fits - 1) * by + icon : 0, n - fits);
		}
		at[over] = 0;
		if (!most || n < 2) return told(icon, n - 1);
		// Behind it one that wants attention, or else the next.
		const red = all.findIndex((a, k) => a.urgent && k !== over);
		at[red >= 0 ? red : over ? 0 : 1] = peep;
		return told(icon + peep, n - 2);
	}
	function more(rest: int): real { return !rest ? 0 : rest > 9 && !upright ? 24 : 17; }
	function bare(): real { return upright ? 27 : 29; }
	// Very many full ones: with one icon and the number of the hidden ones for each, they would run into the
	// clock. Only the one that is apart says the number then.
	readonly property bool crowded: list.reduce((sum, l) => sum + (l.length ? bare() + icon + more(l.length - 1) : 26) + gap, 8) > room
	// Where even that is too long, on a low or narrow screen beside a timer: the empty ones draw together first,
	// then on the side the full ones. In the end only the one in use shows a program, and the others their number alone.
	// { strip, bare: how far the numbers without a program are drawn together, from 0 to 1; full: the same for the
	// others }, or null.
	readonly property var thrift: {
		const n = list.length, full = list.filter(l => l.length).length, here = (list[at] ?? []).length > 0;
		const empty = upright ? 26 : 22, large = upright ? slack : 0;
		const long = some => some * (bare() + icon) + (n - some) * empty + (here ? 0 : 26 - empty) + n * gap + 8;
		const part = (lacks, much) => much > 0 ? Math.max(0, Math.min(1, lacks / much)) : 0;
		const lacks = long(full) - room, empties = slackBare * (n - full - (here ? 0 : 1));
		if (lacks <= 0) return null;
		if (lacks <= empties + large * full) return { strip: false, bare: part(lacks, empties), full: part(lacks - empties, large * full) };
		const pack = part(long(here ? 1 : 0) - room, slackBare * (n - 1) + (here ? large : 0));
		return { strip: true, bare: pack, full: pack };
	}
	// Nothing lies apart then: there is no room for it.
	onThriftChanged: if (thrift) apart = -1
	function need(i: int, its: var): real {
		return its.long
			? Math.max(26, bare() - slack * its.pack + its.long + (its.mute ? 0 : more(its.rest)) + (its.red && !upright ? 4 : 0))
			: i === at ? 26 : (upright ? 26 : 22) - slackBare * its.pack;
	}
	// How many may lie side by side: three, and fewer where the row would get too long. The one that is
	// apart does not count, so that nothing before it moves away under the pointer.
	readonly property int most: {
		for (let m = 3; m > 0; m--)
			if (
				list.reduce(
					(sum, l, i) => sum
						+ (l.length ? Math.max(26, bare() + (l.length > m ? icon + peep + more(l.length - 2) : l.length * step - 4)) : 26)
						+ gap,
					8
				) <= room
			) return m;
		return 0;
	}
	// So long it is with one of each workspace to be seen, and how many more there are.
	readonly property real least: list.reduce(
		(sum, l, i) => sum + (l.length ? Math.max(26, bare() + icon + more(l.length - 1)) : 26) + gap, 10
	)
	readonly property var lies: {
		if (thrift) return list.map((l, i) => {
			const shows = l.length > 0 && (!thrift.strip || i === at);
			const its = shows ? lie(i, 0, 0) : { at: l.map(() => -1), long: 0, rest: l.length, over: 0, red: false, mute: true };
			return Object.assign(its, { pack: shows ? thrift.full : thrift.bare });
		});
		const all = list.map((_, i) => i === apart ? null : lie(i, most, 0));
		if (all[apart] !== null) return all;
		// The open one takes the room there is, and before it is cut short, those after it are stacked.
		const free = () => room - 8 - bare() - gap - all.reduce((sum, its, i) => sum + (its ? need(i, its) + gap : 0), 0);
		if (free() < list[apart].length * step - 4)
			for (let i = apart + 1; i < all.length; i++) if (list[i].length > 1) all[i] = lie(i, 0, 0);
		// Those before it stay as they are, or it would move away under the pointer.
		const lacks = upright ? (list[apart].length - 1) * tight + icon - free() : 0;
		let pack = 0;
		if (lacks > 0) {
			const after = all.map((its, i) => i > apart ? i : -1).filter(i => i >= 0 && (all[i].long || i !== at));
			const slacks = after.reduce((sum, i) => sum + (all[i].long ? slack : slackBare), slack);
			pack = Math.min(1, lacks / slacks);
			for (const i of after) all[i].pack = pack;
		}
		all[apart] = lie(apart, most, Math.max(icon + step * 2, free() + slack * pack));
		all[apart].pack = pack;
		return all;
	}
	readonly property var lengths: lies.map((its, i) => need(i, its))
	readonly property var starts: { let x = 5; return lengths.map(l => { const s = x; x += l + gap; return s; }); }
	readonly property real goal: starts.length ? starts[starts.length - 1] + lengths[lengths.length - 1] + 5 : 34
	// They are one body: each pulls its neighbours along a little. There is always one seat more than
	// workspaces, empty and at the end: a new one opens there, and one that goes closes into it.
	property int seats: 1
	readonly property int filled: list.length
	onFilledChanged: seats = Math.max(seats, filled + 1)
	Component.onCompleted: seats = Math.max(seats, filled + 1)
	// This may be read before `seats` has grown for a new one, so it makes room for that itself.
	function filling(some: var, rest: real): var {
		return Array.from({ length: Math.max(seats, some.length + 1) }, (_, i) => some[i] ?? rest);
	}
	Body { id: places; to: root.filling(root.starts, root.goal - 5) }
	Body { id: sizes; to: root.filling(root.lengths, 0) }
	readonly property alias places: places
	readonly property alias blob: blob
	readonly property real length: {
		const n = places.values.length - 1;
		return n < 0 ? 34 : places.values[n] + (sizes.values[n] ?? 0) + 5;
	}
	width: upright ? 34 : length; height: upright ? length : 34

	// The pointer's highlight, below the drop and quieter, as strong as under the status signs. On the
	// workspace in use it runs in under the drop and fades, and the drop itself gets a little stronger.
	Honey { id: light; anchors.fill: parent; radius: 13 }
	readonly property color tone: Theme.hover
	function shine() {
		const it = hovered >= 0 && hovered < list.length ? spaces.itemAt(hovered) : null;
		if (it) light.over(it, Theme.alpha(tone, hovered === at ? 0 : held ? 1 : 0.8)); else light.off(light.under);
	}
	onHoveredChanged: { shine(); part(); }
	// A pointer that only passes along the row opens nothing. What is open stays while the pointer is
	// on the row, so that nothing moves to and fro under it; only another with hidden programs takes
	// its place.
	function part() {
		const goes = hovered < 0 ? apart >= 0 : !thrift && hovered !== apart && (lies[hovered]?.long ?? 0) < (list[hovered]?.length ?? 0) * step - 4;
		if (goes && !carried && !touch.pressed) wait.restart(); else wait.stop();
	}
	Timer { id: wait; interval: root.hovered < 0 ? 240 : 110; onTriggered: root.apart = root.hovered }
	onListChanged: { if (apart >= list.length) apart = -1; if (hovered !== apart) part(); }
	// The preview below it moves to its new middle.
	onApartChanged: if (hovered >= 0 && !carried) looked(hovered, starts[hovered] + lengths[hovered] / 2)
	onAtChanged: shine()
	onToneChanged: shine()
	// Pressed, and not dragged away with a program.
	readonly property bool held: touch.pressed && !carried
	onHeldChanged: shine()
	Spring { id: kindled; to: root.hovered >= 0 && root.hovered === root.at ? 1 : 0; epsilon: 0.004; feel: Water.snap }
	// How much of the accent the drop has, and the accent as it can be read on that.
	readonly property real depth: Theme.gilt ? 0.94 : Theme.lightTheme ? 0.24 : 0.28
	readonly property color inked: Theme.gilt ? Theme.overAccent : Theme.readable(Theme.mark, 4.5, [Theme.mix(Theme.base, Theme.accent, depth + 0.06)])
	// The drop. It runs along the row, whichever way that lies.
	Drop { id: blob; x: root.starts[root.at] ?? 5; width: root.lengths[root.at] ?? 26; height: 26; feel: [0.42, 0.02]; stretch: 0.55 }
	Item {
		x: root.upright ? 30 : 0; y: root.upright ? 0 : 4
		transformOrigin: Item.TopLeft
		rotation: root.upright ? 90 : 0
		visible: root.list.length > 0
		Trail {
			of: bead.tail
			hollow: 1
			color: Theme.companion
			strength: 0.4
			velocity: Qt.point(blob.rightward ? Math.max(0, blob.l.velocity) : Math.min(0, blob.r.velocity), 0)
		}
		Bead { id: bead; drop: blob; y: -1; ink: Theme.alpha(Theme.accent, root.depth + 0.06 * kindled.value) }
	}

	Repeater {
		id: spaces
		model: ScriptModel { values: Array.from({ length: root.seats }, (_, i) => i) }
		Item {
			id: space
			required property int modelData
			readonly property int index: modelData
			readonly property bool there: index < root.list.length
			Spring { id: come; to: space.there ? 1 : 0; epsilon: 0.004; feel: space.there ? Water.flow : Water.snap }
			opacity: come.value; visible: opacity > 0.01
			readonly property var apps: root.list[index] ?? []
			readonly property bool now: index === root.at
			readonly property int count: apps.length
			readonly property var lies: root.lies[index] ?? null
			readonly property bool urgent: apps.some(a => a.urgent)
			readonly property real start: places.values[index] ?? 0
			readonly property real size: sizes.values[index] ?? 0
			// How much of the drop lies on it. Its number comes with that.
			readonly property real wet: Math.max(
				0, Math.min(1, (Math.min(blob.right, start + size) - Math.max(blob.left, start)) / Math.max(1, size))
			)
			readonly property bool over: root.hovered === index
			x: root.upright ? 4 : start; y: root.upright ? start : 4
			width: root.upright ? 26 : size; height: root.upright ? size : 26
			// It gives under the finger, as every button does, and the highlight with it.
			Spring { id: give; to: root.held && space.over ? 0.955 : 1; epsilon: 0.001; feel: Water.snap }
			scale: give.value
			// How empty it is: its number stands alone then, in the middle.
			Spring { id: empty; to: space.count ? 0 : 1; epsilon: 0.004; feel: Water.snap }
			// Its number has the whole place, also where there is no room for its programs.
			Spring { id: alone; to: space.lies?.long ? 0 : 1; epsilon: 0.004; feel: Water.snap }
			Spring { id: packed; to: space.lies?.pack ?? 0; epsilon: 0.004; feel: Water.flow }
			Rectangle {
				anchors.fill: parent; radius: 13
				color: Theme.alpha(Theme.text, 0.07 + 0.05 * near.value)
				opacity: (1 - empty.value) * (1 - space.wet); visible: opacity > 0.01
			}
			Rectangle {
				anchors.fill: parent; radius: 13
				color: Theme.alpha(Theme.red, 0.2)
				opacity: warn.value * (1 - space.wet); visible: opacity > 0.01
				Spring { id: warn; to: space.urgent ? 1 : 0; epsilon: 0.004; feel: Water.still }
			}
			Spring { id: near; to: space.over ? 1 : 0; epsilon: 0.004; feel: Water.snap }
			Figure {
				x: root.upright ? 0 : 7 * (1 - alone.value)
				y: root.upright ? 3 * (1 - alone.value) * (1 - packed.value) : 0
				width: root.upright ? parent.width : 12 + (parent.width - 12) * alone.value
				height: root.upright ? 18 + (parent.height - 18) * alone.value : parent.height
				horizontalAlignment: Text.AlignHCenter
				size: Theme.type.body; text: space.index + 1
				color: Theme.mix(Theme.mix(Theme.mix(Theme.soft, Theme.faint, empty.value), Theme.text, near.value), root.inked, space.wet)
				scale: 1 - 0.12 * empty.value * (1 - space.wet)
			}
			// A seat for each program, made as it comes and kept, so that coming apart makes nothing new.
			property int seats: 4
			onCountChanged: seats = Math.max(seats, count)
			Component.onCompleted: seats = Math.max(seats, count)
			function drawn(): var {
				const all = [];
				for (let k = 0; k < count; k++) {
					const it = icons.itemAt(k);
					all.push(it?.visible ? Math.round((root.upright ? it.y : it.x) * 10) / 10 : null);
				}
				return all;
			}
			// The program at a place along the row, the one on top first.
			function under(p: real): var {
				// What is seen there counts first, and only then what is within two pixels.
				for (const about of [0, 2]) {
					let best = null;
					for (let k = 0; k < icons.count; k++) {
						const it = icons.itemAt(k), from = root.upright ? it?.y : it?.x;
						if (it?.on && p >= from - about && p < from + root.icon + about && (!best || it.z >= best.z)) best = it;
					}
					if (best) return best.its;
				}
				return null;
			}
			Repeater {
				id: icons
				model: ScriptModel { values: Array.from({ length: space.seats }, (_, k) => k) }
				Item {
					id: one
					required property int modelData
					readonly property int index: modelData
					readonly property var its: space.apps[index] ?? null
					readonly property real place: space.lies?.at[index] ?? -1
					readonly property bool on: place >= 0
					z: !on ? 0 : space.lies.over === index ? 2 : 1
					// A hidden one lies under the last visible one, and comes out from there.
					readonly property real lies: on ? place : Math.min(index * root.step, Math.max(0, (space.lies?.long ?? 0) - root.icon))
					property string app: ""
					onItsChanged: if (its) app = its.app
					Component.onCompleted: if (its) app = its.app
					readonly property bool away: root.carried?.app === app && root.carried?.from === space.index
					Spring { id: there; to: !one.on ? 0 : away ? 0.7 : 1; epsilon: 0.004; feel: one.on ? Water.drop : Water.snap }
					Spring { id: shift; to: (root.upright ? 23 - 7 * (space.lies?.pack ?? 0) : 22) + one.lies; feel: Water.flow }
					Spring { id: clear; to: !space.now || !root.busy || one.its?.focus ? 1 : 0.62; epsilon: 0.004; feel: Water.still }
					// Its windows, where there are several: up to four dots, the one in use long and in the accent.
					readonly property int several: on && its && its.ids.length > 1 && (!space.lies.rest || space.lies.over === index)
						? Math.min(4, its.ids.length)
						: 0
					Spring { id: dotted; to: one.several ? 1 : 0; epsilon: 0.004; feel: Water.snap }
					x: root.upright ? 4 : shift.value
					// In the left bar the dots stand in the round end of its ground, and need more room.
					y: (root.upright ? shift.value : 4) - (root.upright ? 3.5 : 1.5) * dotted.value
					width: root.icon; height: root.icon
					visible: there.value > 0.01
					scale: there.value
					opacity: Math.min(1, there.value) * clear.value
					// On a drop that is filled with the accent it lies on a round piece of the bar.
					Loader {
						active: Theme.gilt; anchors.centerIn: parent
						sourceComponent: Rectangle { width: root.icon + 3; height: width; radius: width / 2; color: Theme.base; opacity: space.wet }
					}
					AppIcon { anchors.fill: parent; app: one.app }
					Row {
						id: dots
						property int seen: 2
						Connections { target: one; function onSeveralChanged() { if (one.several) dots.seen = one.several; } }
						Component.onCompleted: if (one.several) seen = one.several
						anchors.horizontalCenter: parent.horizontalCenter
						y: parent.height + 1; spacing: 2
						opacity: dotted.value; visible: opacity > 0.01
						Repeater {
							model: dots.seen
							Rectangle {
								required property int index
								readonly property bool used: Math.min(3, one.its?.used ?? -1) === index
								width: used ? 6 : 3; height: 3; radius: 1.5
								color: used ? space.now ? root.inked : Theme.soft : Theme.faint
							}
						}
					}
					Rectangle {
						x: parent.width - 5; y: -3; width: 8; height: 8; radius: 4
						Spring { id: wanted; to: one.its?.urgent ? 1 : 0; epsilon: 0.004; feel: wanted.to ? Water.drop : Water.snap }
						scale: wanted.value; visible: scale > 0.01
						color: Theme.red; border { width: 1.5; color: Theme.base }
					}
				}
			}
			Label {
				id: hidden
				readonly property int goes: space.lies?.mute ? 0 : space.lies?.rest ?? 0
				property int rest: 0
				onGoesChanged: if (goes) rest = goes
				Component.onCompleted: rest = goes
				Spring { id: told; to: hidden.goes ? 1 : 0; epsilon: 0.004; feel: Water.snap }
				opacity: told.value; visible: opacity > 0.01
				width: root.upright ? parent.width : root.more(rest) + (space.lies?.red ? 5 : 1); height: root.upright ? 14 : parent.height
				x: root.upright ? 0 : parent.width - width - 4; y: root.upright ? parent.height - 17 : 0
				horizontalAlignment: Text.AlignHCenter
				text: "+" + rest + (space.lies?.red ? "!" : "")
				color: space.lies?.red ? Theme.red : Theme.soft
				font.pixelSize: Theme.type.note
			}
		}
	}
	// For the check: how it lies, and where each icon is drawn now.
	function said(): var {
		const drawn = [];
		for (let i = 0; i < list.length; i++) drawn.push(spaces.itemAt(i).drawn());
		return {
			apart: apart, most: most, room: room, length: goal, starts: starts, lengths: lengths, lies: lies,
			places: places.values.slice(0, list.length), drawn: drawn, carries: carried?.app ?? ""
		};
	}
	readonly property bool busy: (list[at] ?? []).some(a => a.focus)

	// The program being dragged to another workspace.
	property var carried: null
	property int hovered: -1
	Item {
		visible: root.carried !== null
		x: touch.x + touch.mouseX - 13; y: touch.y + touch.mouseY - 13; width: 26; height: 26; z: 2
		AppIcon { anchors.fill: parent; app: root.carried?.app ?? "" }
	}
	MouseArea {
		id: touch
		// As far as the edge of the screen, as the signs (Sign.qml).
		anchors { fill: parent; topMargin: root.upright ? 0 : -8; leftMargin: root.upright ? -8 : 0 }
		hoverEnabled: true; cursorShape: Qt.PointingHandCursor; preventStealing: true
		property var grip: null
		property point down
		function space(e): int {
			const p = root.upright ? e.y : e.x, v = root.starts;
			for (let i = 0; i < v.length; i++) if (p < v[i] + root.lengths[i] + root.gap / 2 + (i === v.length - 1 ? 9 : 0)) return i;
			return -1;
		}
		function program(e, i: int): var {
			const it = i < 0 ? null : spaces.itemAt(i);
			return it ? it.under(root.upright ? e.y - it.y : e.x - it.x) : null;
		}
		function look(i: int) {
			if (i === root.hovered) return;
			root.hovered = i;
			root.looked(root.carried ? -1 : i, i < 0 ? 0 : root.starts[i] + root.lengths[i] / 2);
		}
		onPositionChanged: e => {
			const inside = containsMouse && e.x >= -12 && e.y >= -12 && e.x < width + 12 && e.y < height + 12;
			look(inside ? space(e) : -1);
			if (pressed && grip && !root.carried && Math.hypot(e.x - down.x, e.y - down.y) > 8) { root.carried = grip; root.looked(-1, 0); }
		}
		onExited: if (!pressed) look(-1)
		onPressed: e => {
			const i = space(e), a = program(e, i);
			down = Qt.point(e.x, e.y);
			grip = a ? { app: a.app, id: a.id, ids: a.ids, from: i } : null;
		}
		onReleased: e => {
			const i = space(e), c = root.carried;
			root.carried = null;
			Qt.callLater(root.part);
			if (c) {
				const inside = e.x >= -12 && e.y >= -12 && e.x < width + 12 && e.y < height + 12;
				if (inside && i >= 0 && i !== c.from) Desk.moveWindow(c.id, i);
				if (!containsMouse) look(-1);
				return;
			}
			if (i < 0) return;
			root.looked(-1, 0);
			if (i !== root.at) { Desk.view(i); return; }
			// Again on the same program: the next of its windows.
			if (grip) Desk.focusWindow(grip.ids[(grip.ids.indexOf(Desk.active?.id) + 1) % grip.ids.length]);
		}
		onCanceled: { root.carried = null; look(-1); }
		Notches { id: notches; every: 60 }
		onWheel: e => {
			const by = notches.up(e) || (e.accepted ? 0 : notches.left(e));
			if (!by) return;
			const next = Math.max(0, Math.min(Desk.ws.length - 1, root.at - by));
			if (next !== root.at) Desk.view(next);
		}
	}
}
