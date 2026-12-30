import Quickshell
import Quickshell.Wayland
import QtQuick
import qs.parts
import qs.panels
import qs.seseragi
import qs.seseragi.effects
import qs.bar
import "seseragi/water.mjs" as Motion

// The strip, on top or on the left: workspaces at one end, the state of things at
// the other, and in the middle the island with what is going on. What stands in
// it is in bar/; here is where it stands, and what comes out of it.
PanelWindow {
	id: root

	readonly property bool here: Desk.isHere(screen)
	readonly property var mine: Desk.on(screen)
	// What this screen shows: each workspace has a layout of its own.
	readonly property string layout: Desk.ws[mine?.ws]?.layout ?? (here ? Desk.layout : "")
	readonly property int windows: Desk.ws[mine?.ws]?.wins.length ?? 1
	readonly property bool open: here && Desk.panel !== "" && !Panels.about(Desk.panel)?.over
	// It wants the keyboard as long as anything is open, also a panel in a layer of its own
	// (Shabon.qml), and hands on to that what is pressed. Were the keyboard that layer's own, the
	// first key would be lost: it gets none before it is drawn, and Qt drops a key that it reads
	// together with the news that the keyboard went from one window to another.
	// What was chosen in it is on its way: it only stands there still.
	readonly property bool wants: here && Desk.panel !== "" && !Desk.changing
	// What hangs below the pill like a drop: the desktop one has just come to, a notification, or the volume.
	// A notice waits until the wallpapers, which fill the screen, are away again.
	readonly property string hangs: !here || open ? "" : Desk.leaves ? "leaves" : reached.running && !wants ? "desk" : Notices.current && !wants ? "notice"
		: levels ? "level" : ""
	// The volume or the brightness is out. It stays for as long as the pointer is on it, and a moment after. Not
	// osd.running itself: restart() stops a timer first, and in that instant the springs would set out for the
	// pill, so that the bar would close halfway and come out again.
	property bool levels: false
	readonly property bool holds: hanger.kind === "level" && (hanger.item?.held ?? false)
	onHoldsChanged: if (!holds) { if (here && !open) osd.restart(); else levels = false; }
	property bool landed: false
	// Come from another desktop, it is in its place at once, under that one's picture.
	readonly property bool stands: landed || Arrival.coming
	// This window comes to lie over Watari's picture, a moment before the curtain lies over this.
	Binding { target: root.contentItem; property: "opacity"; value: !Arrival.coming || Arrival.laid.includes(root.screen?.name) ? 1 : 0 }
	// Come from another desktop, it says which this is, as soon as that is seen.
	Timer { id: reached; interval: 2400 }
	// The desktop one is on the way to can be read there.
	Timer { running: root.hangs === "leaves"; interval: Water.reduced ? 60 : 360 / Math.max(0.05, Water.speed); onTriggered: Desk.signed = true }
	Binding { target: Desk; property: "clear"; value: shown.value < 0.01 && hanger.kind === ""; when: root.here }
	Binding {
		target: Desk; property: "sign"; when: root.here && Desk.signed
		value: {
			const at = root.open ? Qt.rect(island.panelX, island.panelY, island.panelWidth, island.panelHeight) : Qt.rect(drop.x, drop.y, drop.width, drop.height);
			return Qt.rect(root.screen.x + at.x, root.screen.y + at.y, at.width, at.height);
		}
	}
	// Not while pictures of windows still lie there: they are over this, and only what is between them would be seen of it.
	property bool greets: false
	Connections { target: Arrival; function onSeen() { root.greets = true; root.greet(); } function onFlyingChanged() { root.greet(); } }
	function greet() { if (greets && Arrival.flying === 0) { greets = false; if (here) reached.restart(); } }
	// A window has the whole screen: a film, a game, the layout Full. The strip
	// is out of the way then, but still opens when asked.
	readonly property bool covered: mine !== null
		&& (
			mine.over === true
			|| (
				Desk.seen(mine.ws).some(
					w => w.full && w.front || w.x <= mine.x && w.y <= mine.y && w.w >= mine.w && w.h >= mine.h
				)
			)
		)
	// Deep focus: nothing but the window, until it is over or the strip is asked for.
	readonly property bool deep: Focus.on(layout)
	readonly property bool away: (Desk.hidden || covered || deep) && !unfolds || !stands
	// What is tucked away in the status row is out (bar/Status.qml), by a key also where the strip was away.
	readonly property bool unfolds: rightPill.inside?.opened ?? false
	Connections { target: Desk; function onUnfold() { if (root.here) rightPill.inside?.toggle(true); } }
	readonly property bool picks: rightPill.inside?.wants ?? false
	onPicksChanged: { claim(); if (picks && !wants) rightPill.inside.forceActiveFocus(); }
	// What it opens into is drawn smaller on a smaller screen, so that it never
	// takes the screen over: Dots.qml has how much.
	readonly property real size: Dots.panel(screen?.height ?? 1080, screen?.width ?? 1920)

	// Which edge it stands at. It goes to the other one as soon as what stands at its two ends is made for that: made in
	// one go they take longer than a picture lasts, so they are made over a few, while the pill draws breath.
	readonly property bool rail: stood
	property bool stood: false
	property bool turns: false
	// Before `turns`: the two ends are to know it as they begin.
	property bool parts: false
	function turn() {
		if (!landed || Water.reduced || away) { stood = Desk.rail; turns = parts = false; return; }
		if (Desk.rail === stood) { turns = parts = false; return; }
		parts = true; turns = true;
		swell(0.12);
		turned();
	}
	function turned() { if (turns && leftPill.made && rightPill.made) { stood = Desk.rail; turns = false; parts = false; } }
	Component.onCompleted: stood = Desk.rail
	Timer { running: root.turns; interval: 500; onTriggered: { root.stood = Desk.rail; root.turns = false; root.parts = false; } }
	// The destination edge catches the strip. Do not sweep the panel through
	// the windows between the two edges, or replay this on startup.
	Spring { id: dock; to: 0; feel: [0.31, 0.018]; epsilon: 0.1 }
	// It comes in the shape it has there: the island is not turned on its side
	// first and pressed into a clock after.
	// How much room there is from top to bottom. Gone to the side, the window is only as high as on top until the
	// desktop has answered: what stands by its height reckons with the screen until then, or it leaps as the answer comes.
	property bool answered: false
	readonly property real tallness: rail && !answered ? screen.height : height
	onHeightChanged: if (rail) answered = true
	Timer { running: root.rail && !root.answered; interval: 1000; onTriggered: root.answered = true }
	Connections { target: Desk; function onRailChanged() { root.turn(); } }
	onRailChanged: {
		if (!rail) answered = false;
		if (!landed || Water.reduced) return;
		dock.jump(-44);
		dock.to=0;
		wide.from(rail ? 38 : resting.width + 28);
		tall.from(rail ? resting.height + 18 : 34);
	}
	anchors { top: true; left: true; right: !rail; bottom: rail }
	// As high as the island can get, all the time: making it higher first is
	// what one would wait for. Nothing is drawn while nothing changes.
	implicitHeight: rail ? screen.height : Dots.window(screen.height)
	implicitWidth: screen.width
	// xmonad keeps the room for the strip itself (topRoom, in MyLayouts.hs).
	exclusionMode: Desk.kind === "xmonad" ? ExclusionMode.Ignore : ExclusionMode.Normal
	exclusiveZone: Desk.kind === "xmonad" || Desk.hidden ? 0 : 46
	WlrLayershell.layer: WlrLayer.Overlay
	WlrLayershell.namespace: "island"
	// The keyboard. Qt compares its new place with the last one this window was
	// told of, not with one still in its queue. Asked for and given back, or given
	// back and asked for, within a few milliseconds, the second can get lost, and
	// then a panel has no keys while Qt believes it has, or the other way round.
	// So the wish changes only once the one before it has been answered: what is
	// open by then decides.
	property bool asks: false
	readonly property bool keyed: everything.Window.active
	// Behind the lock nothing of this window reaches the desktop, no wish either: a
	// panel closed there would take what is typed right after it opens. So the
	// keyboard is given back in the dusk before it, and asked for again after.
	function claim() { if (keyed === asks || Idle.away && !keyed) asks = (wants || picks) && !Idle.away; }
	Connections { target: Idle; function onAwayChanged() { root.claim(); } }
	onWantsChanged: claim()
	onKeyedChanged: claim()
	readonly property Item listens: everything.Window.activeFocusItem
	onListensChanged: Sounds.listen(listens)
	WlrLayershell.keyboardFocus: asks ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
	color: "transparent"
	// Everything else goes to the windows below.
	mask: Region {
		item: root.open ? everything : strip
		Region { item: root.open ? null : island }
		Region { item: root.hangs ? drop : null }
		Region { item: peek.visible ? peek : null }
		Region { item: rightPill.inside?.under ?? null }
	}

	Item { id: everything; anchors.fill: parent }
	// Over all the rest, or what takes the press would keep it from here. It only watches: that gets it all the same.
	Item {
		anchors.fill: parent; z: 1000
		PointHandler { acceptedButtons: Qt.AllButtons; onActiveChanged: if (active) Desk.look(root.screen) }
	}
	// Where the widgets lie that are not to be seen, all made (StreamView.qml). As each is made it is
	// drawn once in one dot and not quite clear: so its letters and shaders are ready at the first look.
	Item {
		id: haven
		width: 1; height: 1; clip: true
		opacity: 0.004; enabled: false; visible: river.item?.warming ?? false
		transformOrigin: Item.TopLeft; scale: root.size
		readonly property real drawnAt: root.size
	}
	// What a panel comes out with, and what most of them have in them.
	Ahead {
		Item {
			id: first
			width: 32; height: 32
			Depth { of: first; radius: 8 }
			Glass { width: 32; height: 32; box: Qt.rect(2, 2, 24, 24); radius: 8; picture: haze }
			Sheen { width: 32; height: 32; visible: true; strength: 0.1 }
			Pool {
				width: 32; height: 32
				a: Qt.rect(8, 0, 16, 8)
				radiusA: 4
				b: Qt.rect(8, 9, 16, 8)
				radiusB: 4
				c: Qt.rect(4, 18, 24, 12)
				radiusC: 4
				color: Theme.base
				edge: Theme.line
				shade: Theme.base
			}
			Clip { width: 16; height: 16; radius: 4; color: Theme.base }
			Pour { id: pours; Component.onCompleted: hold(2, 26, 2, 8, 4, 12, true, 0.5) }
			Poured { pour: pours; color: Theme.accent; glow: 0.1 }
		}
	}
	Ahead { name: "notifications"; Fledged { } }

	// Who gets the keys: whether this window has them, and the item they go to
	// with what it lies in ("!" is one that is switched off). "ground": to how many
	// the window's own ground hands them on, which has to be none (Sounds.qml, listen).
	function keys(): var {
		const w = everything.Window, chain = [];
		for (let x = w.activeFocusItem; x && chain.length < 8; x = x.parent) chain.push(String(x).split("(")[0] + (x.enabled ? "" : "!"));
		// One that is on its way back from the panel before this one does not count.
		return {
			open: wants, active: w.active && asks, panel: Desk.panel, chain: chain, ground: w.contentItem?.Keys.forwardTo.length ?? 0
		};
	}
	// How many frames this window was drawn, and where its parts are: for the check.
	property var counted: ({ frames: 0 })
	Connections { target: everything.Window.window; function onFrameSwapped() { root.counted.frames++; if (shown.moving) Yutori.shown(); } }
	Binding { target: Activities; property: "bar"; value: root; when: root.here; restoreMode: Binding.RestoreNone }
	function said(): var {
		const of = i => i.visible ? [i.x, i.y, i.width, i.height].map(Math.round) : null, inside = leftPill.inside,
			state = rightPill.inside;
		return {
			rail: rail, island: of(island), one: of(one), two: of(two), left: of(leftPill), right: of(rightPill),
			hangs: hangs, out: hang.value, small: [one.small, two.small],
			drop: of(drop), panel: open ? of(slab) : null, window: [width, height],
			spaces: inside ? inside.starts.map((x, i) => Math.round(x + inside.lengths[i] / 2)) : [], tells: state?.places() ?? {},
			programs: inside ? inside.list.map(l => l.map(a => a.app)) : [],
			row: inside?.said() ?? null, more: state?.said() ?? null, aside: aside, folds: [leftPill.folds, rightPill.folds],
			// Which desktop this is: where its name stands, how far it is read, and in which direction.
			name: inside?.tag && inside.name.visible
				? {
					at: of(inside.name).map((v, i) => i === 0 ? v + Math.round(leftPill.x) : i === 1 ? v + Math.round(leftPill.y) : v),
					read: Math.round(inside.name.read * 100) / 100, turned: inside.name.rotation, fresh: inside.name.fresh
				}
				: null,
			// The time's middle, and how much of the date is read.
			middle: (rail ? island.y + resting.y : island.x + resting.x) + resting.middle, date: resting.dated };
	}
	// Where the pill is, for what comes out of it in a layer of its own (Shabon.qml), and how it swells then.
	readonly property rect pill: Qt.rect(island.x, island.y, island.width, island.height)
	function swell(by: real) { if (!open) { wide.push(by * (rail ? 260 : 700)); tall.push(by * (rail ? 700 : 260)); } }
	// A panel is out, from the start and until it is well on its way back: what is on the
	// wallpaper steps aside for it (Backdrop.qml).
	readonly property bool out: open || shown.value > 0.4
	Item { id: strip; width: root.rail ? (root.away ? 1 : 46) : parent.width; height: root.rail ? parent.height : root.away ? 1 : 46 }

	Connections {
		target: Desk
		function onPanelChanged() { Qt.callLater(island.listen); }
	}
	MouseArea { anchors.fill: parent; enabled: root.open; onClicked: Desk.close() }
	Loader {
		active: Quickshell.env("ISLAND_FRAMES") === "1" && root.here
		x: 18; y: 50
		sourceComponent: Frames { }
	}
	Loader { active: Quickshell.env("ISLAND_TRACE") === "1"; sourceComponent: ByHand { rail: root.rail } }
	Loader {
		active: Quickshell.env("ISLAND_LETTERS") === "1" && root.here
		sourceComponent: Letters { window: everything.Window.window; panel: island; ground: slab; open: root.open }
	}
	Loader {
		active: Quickshell.env("ISLAND_PACE") === "1" && root.here
		sourceComponent: Pace {
			window: everything.Window.window
			under: shade.Window.window
			readonly property var stream: island.kind === "stream" ? island.content : null
			of: () => [stream?.place ?? 0, shown.value, stream?.plate.from ?? 0, stream?.plate.till ?? 0]
			marks: () => {
				const r = stream?.row;
				return r ? r.starts.slice(1).map(
					(x, i) => [island.panelX + (r.x + (x + r.starts[i]) / 2) * root.size, island.panelY + (r.y + r.height / 2) * root.size]
				)
					: [];
			}
		}
	}
	Loader {
		active: Quickshell.env("ISLAND_TRACE") === "1" && root.here
		sourceComponent: Trace {
			of: () => ({
				panelX: island.panelX, panelY: island.panelY, panelW: island.panelWidth, panelH: island.panelHeight,
				pillX: island.x, pillY: island.y, pillW: island.width, pillH: island.height,
				dropX: drop.x, dropY: drop.y, dropW: drop.width, dropH: hang.value > 0.002 ? drop.height : 0, dropSeen: hanger.opacity,
				dropHas: hanger.breadth * hanger.scale,
				leftY: leftPill.y, leftX: leftPill.x, leftW: leftPill.width, rightX: rightPill.x, rightY: rightPill.y,
				beadL: leftPill.inside?.blob.left ?? 0, beadR: leftPill.inside?.blob.right ?? 0,
				dot: leftPill.inside?.places.values[2] ?? 0,
				time: resting.opacity === 1 ? (root.rail ? island.y + resting.y : island.x + resting.x) + resting.middle : null,
				oneNear: one.near, oneFar: one.far, twoNear: two.near, twoFar: two.far,
				flow: island.kind === "stream" && island.content ? island.content.place * 700 : null, blank: island.content?.blank ?? 0,
				flowPlateL: island.kind === "stream" && island.content ? island.content.plate.from * 36 : null,
				flowPlateR: island.kind === "stream" && island.content ? island.content.plate.till * 36 : null,
				row: island.kind === "stream" && island.content ? island.content.row.starts[island.content.row.starts.length - 1] : null,
				seenOne: slotOne.opacity, seenTwo: slotTwo.opacity,
				seenPick: Math.max(picker.visible ? picker.opacity : 0, river.shows ? river.opacity : 0), veil: dark.value
			})
		}
	}

	// What is behind it steps back, darker in the dark theme and paler in the
	// light one, and a click there closes it.
	// On another screen it cannot be seen, and closes it there as well.
	readonly property bool beyond: !here && Desk.panel !== "" && Desk.on(screen) !== null
	readonly property var under: veil
	PanelWindow {
		id: veil
		screen: root.screen
		// The bubbles with the wallpapers, while they are out: they hang in here (Shabon.qml).
		property Item guest: null
		// For a moment after the start, while what they are made of is drawn ahead (shabon/Ready.qml).
		property bool warms: false
		// On xmonad it stays, clear and with nothing drawn, and is only gone while a
		// window has the whole screen: the compositor before Minato held everything for
		// four frames when a window like this one came, just as a panel set out. Whether
		// Minato can do without has not been measured. niri and Hyprland can.
		// Where memory is short it goes as well: that gives back some 100 MB.
		visible: root.open || root.beyond || dark.value > 0 || guest !== null || warms
			|| Desk.kind === "xmonad" && root.landed && !root.covered && !Yutori.scarce
		anchors { top: true; bottom: true; left: true; right: true }
		exclusionMode: ExclusionMode.Ignore
		// Below the bar, so that the bubbles come out from under its pill. Over a window that has the
		// whole screen there is only the uppermost layer.
		WlrLayershell.layer: (guest !== null || root.beyond) && root.covered ? WlrLayer.Overlay : WlrLayer.Top
		WlrLayershell.namespace: "island-veil"
		color: "transparent"
		mask: Region { item: root.open || root.beyond ? shade : veil.guest?.open ? veil.guest : null }
		Spring { id: dark; to: root.open && veil.backingWindowVisible ? 0.28 : 0; feel: Water.still; epsilon: 0.002 }
		Behind {
			id: shade; anchors.fill: parent; visible: part > 0 && Yutori.level < 2
			color: Theme.lightTheme ? "#ffffff" : "#000000"
			part: dark.value / 0.28 * (Theme.lightTheme ? 1.2 : 1)
			middle: Qt.point(island.panelX + island.panelWidth / 2, island.panelY + island.panelHeight / 2)
		}
		Rectangle { anchors.fill: parent; visible: shade.part > 0 && !shade.visible; color: shade.color; opacity: 0.32 * shade.part }
		MouseArea { anchors.fill: parent; onPressed: Desk.look(root.screen); onClicked: Desk.close() }
		Ahead { name: "shade"; Behind { width: 8; height: 8; part: 1 } }
	}

	// The volume or brightness was changed: show it for a moment.
	Timer {
		id: osd
		property string of: "volume"
		interval: 1300
		function tell(what: string) { of = what; if (root.landed) { root.levels = true; restart(); } }
		onTriggered: if (!root.holds) root.levels = false
	}
	Connections {
		target: Audio
		function onPressed() { osd.tell("volume"); }
		function onVolumeChanged() { osd.tell("volume"); }
		function onMutedChanged() { osd.tell("volume"); }
	}
	Connections { target: Light; function onLevelChanged() { osd.tell("light"); } }

	component Made: Loader {
		property bool upright: false
		readonly property bool on: root.rail === upright
		visible: on; asynchronous: root.parts; active: on || root.turns
	}
	component Pill: Rectangle {
		id: side
		property real late: 0
		property bool end: false
		property Component holds
		// There is no room for it beside the open panel.
		readonly property bool folds: (inside?.goal ?? 34) > root.aside
		// Made anew for the other edge, in the shape it has there.
		readonly property Item inside: root.rail ? standing.item : lying.item
		// That for the other edge is there.
		readonly property bool made: (root.rail ? lying : standing).status === Loader.Ready
		onMadeChanged: if (made) Qt.callLater(root.turned)
		readonly property real length: Math.max(34, inside?.length ?? 34)
		x: root.rail ? fall.value + dock.value : end ? root.width - width - 14 : 14
		y: root.rail ? (end ? root.tallness - height - 14 : 14) : fall.value + dock.value
		width: root.rail ? 34 : length
		height: root.rail ? length : 34
		visible: fall.value > -48
		// The island's own shape and edge. Qt draws nothing under a border, so the ground is mixed
		// into it here: else the wallpaper would shine through as a ring.
		radius: 16
		color: Theme.alpha(Theme.base, 0.92)
		readonly property real firm: pool.edge.a + color.a * (1 - pool.edge.a)
		border { width: 2; color: Theme.alpha(Theme.mix(Theme.base, Theme.text, pool.edge.a / firm), firm) }
		Spring { id: fall; to: root.away || side.folds ? -50 : 8; feel: side.folds ? Water.snap : [0.56 + side.late * 1.1, 0.025] }
		Made { id: lying; sourceComponent: side.holds }
		Made { id: standing; upright: true; sourceComponent: side.holds }
	}

	// How much there is between the island and what stands at the ends of the bar.
	// The ends reckon with the time and the date alone, so that nothing at them moves as a layout's name comes and goes.
	function ends(clock: real): real { return rail ? (tallness - clock - 18) / 2 - 14 : (width - clock - 28) / 2 - 14; }
	readonly property real half: ends(resting.whole)
	// The name of the desktop has been told, in the accent. That is once, and not each time a panel gave it its room back.
	property bool named: false
	// An open panel never lies on what stands at the ends of the bar. They draw together to the room there is beside
	// it, and one that still does not fit slides away; when the panel closes they are back. What counts is the longest
	// the panel has been while it was open, so that nothing comes and goes on the way from one widget to the next.
	readonly property bool parted: open || shown.value > 0.5
	readonly property real reaches: parted ? (rail ? island.ownHeight : island.ownWidth) * size : 0
	property real longest: 0
	onReachesChanged: longest = parted ? Math.max(longest, reaches) : 0
	// By a key it goes to the other screen with what is in it: `reaches` is none then before this one has closed.
	onPartedChanged: if (!parted) longest = 0
	readonly property real aside: longest > 0 ? ((rail ? tallness : width) - longest) / 2 - 24 : 9999
	readonly property real beside: ends(rail ? resting.height : resting.width)
	readonly property real before: beside - (leftPill.inside?.goal ?? 34)
	readonly property real behind: beside - (rightPill.inside?.length ?? 34)

	// The workspaces, which desktop this is where there is more than one, and what the window in use is called.
	Pill {
		id: leftPill
		holds: Item {
			id: ends
			readonly property bool upright: parent?.upright ?? root.rail
			readonly property alias starts: spaces.starts
			readonly property alias lengths: spaces.lengths
			readonly property alias list: spaces.list
			readonly property alias places: spaces.places
			readonly property alias blob: spaces.blob
			readonly property alias name: spot
			readonly property real goal: spaces.goal + tag
			function said(): var { return spaces.said(); }
			// The workspaces go first: with very many full ones, on the side, there is no room for a name.
			readonly property real spares: upright ? (Activities.second ? 90 : 16) : Math.max(64, two.keeps)
			readonly property real whole: Math.min(root.half - spares, root.aside)
			readonly property real tag: Desk.installed.length > 1 && Signs.seen("desk", root.unfolds)
				&& spaces.least + spot.wants + 21 <= whole
				? spot.wants + (upright ? 13 : 21)
				: 0
			readonly property real begins: spaces.length + tagged.value
			readonly property real length: begins + named.value
			Spring { id: tagged; to: ends.tag; feel: Water.flow }
			Spaces {
				id: spaces
				upright: ends.upright; mine: root.mine
				room: ends.whole - ends.tag
				onLooked: (which, middle) => {
					peek.aim = which;
					if (which >= 0) peek.over = (root.rail ? leftPill.y : leftPill.x) + middle;
					intent.restart();
				}
			}
			Rectangle {
				x: ends.upright ? 11 : spaces.length + 1; y: ends.upright ? spaces.length + 1 : 11
				width: ends.upright ? 12 : 1; height: ends.upright ? 1 : 12
				color: Theme.line
				opacity: spot.opacity
			}
			Here {
				id: spot
				upright: ends.upright; fresh: settled.running
				x: ends.upright ? 0 : spaces.length + 11; y: ends.upright ? spaces.length + 6 : 0
				opacity: Math.max(0, Math.min(1, tagged.value / Math.max(1, ends.tag) * 1.5 - 0.5))
				visible: opacity > 0.01
				Timer {
					id: settled
					interval: 2600
					running: ends.tag > 0 && !root.named
					onRunningChanged: if (!running) root.named = true
				}
			}
			readonly property real free: Math.min(root.before - two.takes - 34, root.aside - goal - 21)
			readonly property bool says: !upright && root.here && Signs.seen("title", root.unfolds) && title.text !== "" && free > 60
			Spring { id: named; to: ends.says ? title.width + 21 : 0; feel: Water.flow }
			// The name of the desktop stands in the middle between the two lines.
			Rectangle {
				id: second; x: ends.begins + (ends.tag > 0 ? -1 : 1); y: 11; width: 1; height: 12
				color: Theme.line
				opacity: title.opacity
			}
			Label {
				id: title
				x: second.x + 10; height: 34
				width: Math.min(Math.ceil(implicitWidth), 360, Math.max(0, ends.free))
				// Until its program gives it a name, Ghostty calls a new window by the path of our keep.sh.
				text: /\/keep\.sh$/.test(Desk.active?.title ?? "") ? "" : Desk.active?.title || Desk.active?.app || ""
				color: Theme.soft; font.pixelSize: Theme.type.small
				opacity: Math.max(0, Math.min(1, named.value / Math.max(1, width) * 1.5 - 0.5))
				visible: opacity > 0.01
			}
		}
	}

	// The state of things.
	Pill {
		id: rightPill
		end: true; late: 0.12
		holds: Status {
			id: state
			upright: parent?.upright ?? root.rail; layout: root.layout; windows: root.windows; here: root.here; window: root
			room: Math.min(root.half - (state.upright && Activities.first ? 90 : Math.max(16, one.keeps)), root.aside)
			// Opened it goes as far as the clock, or the smallest that stands beside that: the clock itself does not give way.
			long: state.upright || !Activities.first ? room : Math.min(root.half - 52, root.aside)
			beyond: Signs.place("desk") === "tucked" && Desk.installed.length > 1
				|| !state.upright && root.here && Signs.place("title") === "tucked" && !!Desk.active
			face: rightPill
		}
	}

	// A workspace, seen before going there: after a moment of hovering, and gone as
	// soon as the pointer leaves.
	Timer { id: intent; interval: peek.which < 0 ? 260 : 60; onTriggered: peek.which = root.open ? -1 : peek.aim }
	Peek {
		id: peek
		upright: root.rail
		shape: root.mine ?? ({ x: 0, y: 0, w: 1920, h: 1080 })
		on: !root.open && !root.away
		wide: root.width
		high: root.tallness
	}

	// The island and its drops are one liquid: a drop is let out of the pill, hangs
	// on to it for a moment, and is taken back in.
	// What the panel floats on. Its shadow follows how far it is out, and how fast.
	readonly property point rush: Qt.point(
		rail ? shown.velocity * (island.panelWidth + 44) : 0, rail ? 0 : shown.velocity * (island.panelHeight + 44)
	)
	Item { id: slab; x: island.panelX; y: island.panelY; width: island.panelWidth; height: island.panelHeight }
	Depth {
		of: slab
		visible: opacity > 0 && Yutori.level < 2; radius: 16
		lift: Math.min(1, shown.value)
		velocity: root.rush
		opacity: Math.min(1, shown.value * 3)
		strength: Theme.lightTheme ? 0.5 : 1
		color: Theme.lightTheme ? Theme.mix(Theme.text, "#000000", 0.3) : "#000000"
	}
	Pool {
		id: pool
		// As far as the farther of the two drops at its ends goes.
		readonly property real farthest: Math.max(0, one.visible ? one.far : 0, two.visible ? two.far : 0)
		readonly property real half: Math.min(
			root.width / 2, Math.max(wide.value + 2 * farthest, spread.value, island.panelWidth) / 2 + 60 + Math.abs(throwing.value)
		)
		x: root.rail ? 0 : root.width / 2 - half
		width: root.rail
			? Math.min(
				root.width,
				Math.max(island.x + island.width, island.panelX + island.panelWidth, drop.visible ? drop.x + drop.width : 0) + 60
			)
			: half * 2
		y: root.rail ? Math.max(0, (root.tallness - Math.max(island.height + 2 * farthest, island.panelHeight, drop.height)) / 2 - 60) : 0
		height: root.rail ? root.tallness - 2*y
			: Math.min(root.height, Math.max(island.y + island.height, drop.y + drop.height, island.panelY + island.panelHeight) + 60)
		// The liquid gives under its own speed: growing fast downwards it draws in
		// at the sides, and the other way round, as much as stays true to the eye.
		readonly property real squish: Math.max(-0.05, Math.min(0.05, tall.velocity / 12000 - wide.velocity / 24000))
		readonly property real wideA: wide.value * (1 - squish)
		readonly property real tallA: tall.value * (1 + squish * 0.6)
		// A panel that swings a little past its place takes the pill it covers along: left behind,
		// that would stand out over the panel's edge.
		readonly property real rides: Math.max(0, shown.value - 1) * ((root.rail ? island.panelWidth : island.panelHeight) + 44)
		a: Qt.rect(island.x - x + (island.width-wideA)/2 + (root.rail ? rides : 0), island.y - y + (root.rail ? 0 : rides), wideA, tallA)
		radiusA: island.radius
		b: hang.value > 0.002 ? Qt.rect(drop.x - x, drop.y - y, spread.value, long.value) : Qt.rect(0, 0, 0, 0); radiusB: drop.radius
		c: Qt.rect(island.panelX - x, island.panelY - y, island.panelWidth, island.panelHeight)
		radiusC: 16
		d: one.visible ? Qt.rect(one.x - x, one.y - y, one.width, one.height) : Qt.rect(0, 0, 0, 0)
		radiusD: Math.min(one.width, one.height) / 2
		reachD: one.reach
		toneD: Theme.alpha(one.tone, color.a)
		e: two.visible ? Qt.rect(two.x - x, two.y - y, two.width, two.height) : Qt.rect(0, 0, 0, 0)
		radiusE: Math.min(two.width, two.height) / 2
		reachE: two.reach
		toneE: Theme.alpha(two.tone, color.a)
		reach: 26
		// Under the pointer its ground changes as much as that of the drops beside it.
		color: Theme.alpha(Theme.mix(Theme.base, Theme.hover, 0.8 * lit.value + 0.2 * push.value), 0.92 + 0.05 * lift.value)
		edge: Theme.alpha(Theme.text, Theme.lightTheme ? 0.19 : 0.16)
		shade: Qt.rgba(0, 0, 0, (Theme.lightTheme ? 0.22 : 0.55) * below.value)
		shadeSize: 34; shadeDrop: 10
	}
	// The Pool's own shadow is for what hangs from the pill; a panel has Depth.
	Spring { id: below; to: root.hangs ? 1 : 0; feel: Water.still; epsilon: 0.01 }
	// The wallpaper, small and soft, for the edge of the glass.
	Image {
		id: vista
		width: 240; height: 240 * root.screen.height / Math.max(1, root.screen.width); visible: false; layer.enabled: true
		source: root.landed ? Living.small(Wallpaper.current) : ""
		sourceSize: Qt.size(240, 0); fillMode: Image.PreserveAspectCrop; asynchronous: true; retainWhileLoading: true
	}
	Blur { id: haze; sourceImage: vista; radiusPixels: 7 }
	Glass {
		anchors.fill: pool
		visible: shown.value > 0 && Yutori.level < 1
		box: pool.c; radius: pool.radiusC; other: pool.a; otherRadius: pool.radiusA; reach: pool.reach
		picture: vista.status === Image.Ready ? haze : null
		seen: Qt.rect(-pool.x, -pool.y, root.screen.width, root.screen.height)
		// It comes with the panel's edge, and is gone before that is: the pill alone has none.
		opacity: Math.max(0, Math.min(1, island.front / 70))
		clarity: 0.85 * Math.min(1, shown.value); velocity: root.rush
		night: !Theme.lightTheme; body: pool.color; rim: Theme.lightTheme ? "#f0ffffff" : "#70ffffff"
	}
	// The light on the upper edge, of the panel and of the pill.
	Catch { x: island.x + island.radius; y: island.y; width: island.width - 2 * island.radius; strength: 0.6; opacity: resting.opacity }
	Catch {
		x: island.panelX + 16; y: island.panelY; width: island.panelWidth - 32
		opacity: Math.max(0, Math.min(1, shown.value * 3 - 2)); visible: opacity > 0
	}
	// A notification or the volume goes back into the pill it hung from.
	Arrival {
		id: taken
		// It lies over the pill's own edge, or that would be a line across it. In
		// the left bar the drop goes in sideways, and slower: nothing heaps up there.
		x: island.x + 12; y: island.y + island.height - 1.5; width: island.width - 24
		color: pool.color; edge: pool.edge
		// The next one comes out while the water still swings from the last: that goes, or its
		// edge would be a line across the new drop.
		opacity: calm.value
		Spring { id: calm; to: root.hangs ? 0 : 1; feel: [0.1, 0]; epsilon: 0.01 }
		Connections {
			target: hang
			property real had: 0
			function onValueChanged() {
				if (had >= 0.14 && hang.value < 0.14 && !root.hangs && !root.open && !root.rail) taken.land(taken.width / 2, 420, 0.18);
				had = hang.value;
			}
		}
	}
	// What is going on, at either end of it: Activities says which.
	component End: Side {
		upright: root.rail; joined: root.open; away: root.away
		across: high.value + dock.value
		edge: root.rail ? island.y + (after ? island.height : 0) : island.x + (after ? island.width : 0)
		clear: resting.opacity
	}
	End { id: one; want: !root.stands ? "" : Activities.first; room: root.behind }
	End { id: two; after: false; want: !root.stands ? "" : Activities.second; room: root.before }
	Spring { id: lit; to: over.containsMouse && !root.open ? 1 : 0; feel: Water.still; epsilon: 0.01 }
	Spring { id: push; to: over.pressed && over.containsMouse && !root.open ? 1 : 0; feel: Water.snap; epsilon: 0.01 }
	// What hangs lies over any window, also a light one with large dark letters: its ground lets less through.
	Spring { id: lift; to: root.hangs ? 1.4 : root.open ? 1 : 0; feel: Water.still; epsilon: 0.01 }

	// One panel, and whether it is the one asked for.
	component Slot: Loader {
		id: slot
		property string kind: ""
		// The one panel it is for, if it is kept.
		property string keeps: ""
		readonly property bool on: island.holder === slot && !island.fixed
		readonly property Spring seen: Spring {
			to: slot.on ? 1 : 0
			feel: to ? [0.3, 0] : [0.15, 0]
			epsilon: 0.002
			onSettled: if (!slot.on && !slot.keeps) slot.kind = ""
		}
		onKindChanged: {
			if (Panels.has(kind)) setSource(Panels.url(kind), Panels.given(kind, root.width));
			else sourceComponent = null;
		}
		onStatusChanged: Own.look(kind, slot)
		Binding {
			target: slot.item
			property: "room"
			value: root.width
			when: slot.status === Loader.Ready && (Panels.about(slot.kind)?.wide ?? false)
		}
		x: (parent.width - width * root.size) / 2
		transformOrigin: Item.TopLeft
		scale: root.size
		readonly property real drawnAt: root.size
		opacity: island.seenAt(seen.value)
		enabled: root.open && on
	}
	// Open windows and files are typed into at once, as the launcher is: made while nothing moves, and kept.
	component Kept: Slot {
		id: lasts
		visible: island.kind !== "" && (on || seen.value > 0.002)
		Component.onCompleted: Yutori.later(() => { if (lasts && root.here) lasts.kind = lasts.keeps; }, keeps)
	}

	Item {
		id: island
		// The panel and its surface share the very same translation. Only the
		// screen edge hides them, even when a tall panel changes its mind.
		readonly property real panelWidth: Math.max(1, sideways.value) * root.size
		readonly property real panelHeight: Math.max(1, downward.value) * root.size
		readonly property real ownWidth: content?.implicitWidth ?? 0
		readonly property real ownHeight: content?.implicitHeight ?? 0
		// One panel gives way to another, or a list has fewer rows: its surface
		// flows from the old size to the new. What a panel moves itself, step by
		// step, is followed as it is.
		Extent { id: sideways; to: island.ownWidth; enabled: shown.value > 0.01; feel: [0.34, 0.004] }
		Extent { id: downward; to: island.ownHeight; enabled: shown.value > 0.01; feel: [0.34, 0.004] }
		readonly property real lean: (content?.lean ?? 0) * root.size
		// Drawn smaller it would come to lie between two dots, and all that is written on it with it.
		readonly property real dots: root.devicePixelRatio || 1
		function nudge(room: real, own: real): real {
			const at = (room - own * root.size) / 2;
			return content?.flowing ? 0 : Math.round(at * dots) / dots - at;
		}
		readonly property real panelX: (
			root.rail ? x - (1 - shown.value) * (panelWidth + 44) : (root.width - panelWidth)/2 + nudge(root.width, ownWidth)
		)
			+ lean
		readonly property real panelY: root.rail ? (root.tallness - panelHeight)/2 + nudge(root.tallness, ownHeight)
			: y - (1 - shown.value) * (panelHeight + 44)

		// The launcher and its like are always there, to open at once; the
		// rest is made when it is needed.
		readonly property var picks: Panels.picks
		property string kind: ""
		readonly property bool picking: picks.includes(kind)
		readonly property bool streaming: kind === "stream"
		readonly property bool fixed: picking || streaming
		readonly property Item content: picking ? picker : streaming ? river.item : holder.item
		// Two places for a panel: while one gives way to another, both are there.
		property Slot holder: slotOne
		readonly property Slot other: holder === slotOne ? slotTwo : slotOne
		// The widgets are one panel: the stream, which goes to the one asked for. It is always
		// there as the launcher is, with all of them made (StreamView.qml).
		function show(name: string) {
			const next = Stream.has(name) ? "stream" : name;
			if (next === "stream") { Stream.home = root; river.item.show(name, !river.shows); }
			if (next === kind) return;
			// By what is there and not by how far it is out: that has taken its first step by now, and every panel would
			// grow from nothing on its way.
			const fresh = kind === "";
			if (!fresh) sprout.out(Panels.from);
			if (next !== "stream" && !picks.includes(next)) {
				// Back to one that is still going: it turns round. Else it is made
				// first, out of sight, and then takes over.
				const own = [windows_, files_].find(x => x.keeps === next), back = own ?? [slotOne, slotTwo].find(x => x.kind === next);
				if (own && own.kind !== next) own.kind = next;
				const free = back ?? (fixed || kind === "" ? (slotOne.seen.value > slotTwo.seen.value ? slotTwo : slotOne) : other);
				if (!back) { free.seen.from(0); free.kind = next; }
				holder = free;
			}
			kind = next;
			// Nothing was there before: then it is simply there, and slides in.
			if (fresh) { sideways.jump(); downward.jump(); (picking ? picker : streaming ? river : holder).seen.from(1); }
			listen();
		}
		function clear() {
			kind = ""; slotOne.kind = ""; slotTwo.kind = "";
			if (holder.keeps) { const was = holder; holder = slotOne; was.seen.from(0); }
		}
		// The old one is gone before the new one is read.
		function seenAt(part: real): real { return after * Math.max(0, Math.min(1, (part - 0.25) / 0.75)); }
		// Pressed it draws in again, as the drops beside it do.
		readonly property bool hover: over.containsMouse && !over.pressed && !root.open
		readonly property real radius: Math.min(height / 2, 16)

		// The middle stands still, whatever the sides do.
		// In the left bar it is a little wider than what stands above and below it.
		// Open, it is in line with them, and the panel with it.
		x: root.rail ? high.value + dock.value - 2 * Math.max(0, 1 - shown.value) : root.width / 2 - width / 2
		y: root.rail ? (root.tallness-height)/2 : high.value + dock.value
		width: Math.max(30, wide.value)
		height: Math.max(20, tall.value)
		focus: true

		Spring {
			id: wide
			to: root.rail ? 38 + pull.by : resting.width + (island.hover ? 32 : 28)
			feel: root.open ? Water.flow : Water.calm
			follow: pull.active
		}
		// It can be pulled open.
		Spring {
			id: tall
			to: root.rail ? resting.height + (island.hover ? 22 : 18) : 34 + pull.by
			feel: pull.active ? Water.snap : root.open ? [0.43, 0.065] : Water.calm
			follow: pull.active
		}
		Spring { id: high; to: root.away && !root.open ? -50 : 8; feel: [0.59, 0.04] }

		// Who gets the keys: what is shown, if it wants them.
		function listen() {
			if (root.open) (island.content?.wants ?? island).forceActiveFocus();
			else if (root.wants) onward.forceActiveFocus();
		}
		Keys.onEscapePressed: Desk.close()
		// For a panel in a layer of its own.
		Item { id: onward; Keys.onPressed: e => { if (Desk.over?.open) Desk.over.hear(e); } }
		// Clicks on it are not clicks beside it.
		MouseArea {
			id: over
			anchors { fill: parent; topMargin: root.open || root.rail ? 0 : -8; leftMargin: root.open || !root.rail ? 0 : -8 }
			hoverEnabled: true
			cursorShape: root.open ? Qt.ArrowCursor : Qt.PointingHandCursor
			acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
			// The middle one is the way to every program and panel without a key.
			onClicked: e => {
				if (!root.open) Desk.open(e.button === Qt.RightButton ? "power" : e.button === Qt.MiddleButton ? "launcher" : "stream");
			}
			onWheel: e => { const by = root.open ? 0 : louder.up(e); if (by) Audio.change(by * 0.02); }
			Notches { id: louder; every: 10 }
		}
		// Files carried onto it: the shelf comes out to meet them, once they stay a moment.
		DropArea {
			id: brings
			anchors.fill: parent
			enabled: !root.open
			Timer { running: brings.containsDrag; interval: 160; onTriggered: Desk.open("shelf") }
		}
		DragHandler {
			id: pull
			readonly property real by: active ? Math.max(0, Motion.rubber(root.rail ? activeTranslation.x : activeTranslation.y, 170)) : 0
			enabled: !root.open
			target: null
			xAxis.enabled: root.rail
			yAxis.enabled: !root.rail
			onActiveChanged: {
				if (active || root.open) return;
				const speed = root.rail ? centroid.velocity.x : centroid.velocity.y;
				const edge = root.rail ? wide : tall;
				const on = Motion.glide(speed) + edge.value > 110;
				edge.push(Math.min(4000, speed));
				if (on) Desk.open("stream");
			}
		}

		Item {
			anchors.fill: parent
			clip: false

			Rest {
				id: resting
				upright: root.rail; here: root.here; layout: root.layout; windows: root.windows; screenWidth: root.mine?.w ?? 1920
				// On whole pixels of the screen, not of the island: its sides may move,
				// and what is written on it stands still and stays sharp.
				x: root.rail ? (parent.width - 34) / 2 : Math.round(root.width / 2 - width / 2) - island.x
				y: root.rail ? Math.round(root.tallness / 2 - height / 2) - island.y : (Math.min(tall.value, 60) - height) / 2
				// What the pill says leaves first, and what it opens into comes after,
				// so that the two never stand on top of each other.
				// It is covered by the panel as that comes down over it, and seen again behind it.
				opacity: Math.max(0, Math.min(1, (54 - island.front) / 46))
				visible: opacity > 0
			}

			// Keep clicks in panel margins from reaching the outside dismiss area.
			MouseArea {
				x: island.panelX - island.x; y: island.panelY - island.y
				width: island.panelWidth; height: island.panelHeight
				enabled: root.open
			}
			// Nothing of it is seen beyond its surface, also while that grows.
			Item {
				x: island.panelX - island.x; y: island.panelY - island.y
				width: island.panelWidth; height: island.panelHeight
				clip: sideways.moving || downward.moving || (island.content?.flowing ?? false)
				Sheen { z: 1; anchors.fill: parent; radius: 16; on: root.open && Yutori.level < 1; strength: Theme.lightTheme ? 0.4 : 0.07 }
				// What was chosen grows into the panel it opens: its light spreads from the row to
				// the edges, and is gone as what is written there is read.
				Rectangle {
					id: sprout
					property rect at
					readonly property real way: Math.max(0, 1 - grown.value)
					// Told by how far it is from each edge, for those flow as well.
					function out(item: Item) {
						if (!item?.visible || item.Window.window !== island.Window.window) { if (item) grown.from(1); return; }
						const p = item.mapToItem(parent, 0, 0), q = item.mapToItem(parent, item.width, item.height);
						at = Qt.rect(p.x, p.y, parent.width - q.x, parent.height - q.y);
						grown.from(0);
					}
					Spring { id: grown; to: 1; feel: Water.flow; epsilon: 0.003 }
					Component.onCompleted: grown.from(1)
					visible: grown.moving && root.open
					x: at.x * way; y: at.y * way
					width: Math.max(0, parent.width - x - at.width * way); height: Math.max(0, parent.height - y - at.height * way)
					radius: Theme.round.card + (16 - Theme.round.card) * Math.min(1, grown.value)
					color: Theme.picked; opacity: Math.max(0, Math.min(1, 1.25 * way))
				}
				Slot { id: slotOne }
				Slot { id: slotTwo }
				Kept { id: windows_; keeps: "windows" }
				Kept { id: files_; keeps: "files" }
				Loader {
					id: river
					readonly property bool on: island.streaming
					readonly property Spring seen: Spring { to: river.on ? 1 : 0; feel: to ? [0.3, 0] : [0.15, 0]; epsilon: 0.002 }
					// To be seen, or on its way out; elsewhere it is only made.
					readonly property bool shows: island.kind !== "" && (on || seen.value > 0.002)
					active: Stream.home === root || shows
					sourceComponent: StreamView {
						open: root.open && island.streaming
						shows: river.shows
						ahead: Stream.home === root
						berth: haven
						room: root.width / root.size
					}
					// The surface may be carried along with what flows in it; what stands still
					// in there stays in the middle of the screen.
					x: (parent.width - width * root.size) / 2 - (on ? island.lean : 0)
					transformOrigin: Item.TopLeft
					scale: root.size
					readonly property real drawnAt: root.size
					opacity: island.seenAt(seen.value)
					enabled: root.open && on
					visible: shows
				}
				Picker {
					id: picker
					property string last: "launcher"
					kind: island.picking ? island.kind : visible ? last : "launcher"
					onKindChanged: if (island.picking) last = kind
					shown: island.picking
					readonly property Spring seen: Spring { to: island.picking ? 1 : 0; feel: to ? [0.3, 0] : [0.15, 0]; epsilon: 0.002 }
					x: (parent.width - width * root.size) / 2
					transformOrigin: Item.TopLeft
					scale: root.size
					readonly property real drawnAt: root.size
					opacity: island.seenAt(picker.seen.value)
					enabled: root.open && island.picking
					visible: island.kind !== "" && (island.picking || picker.seen.value > 0.002)
				}
			}
		}
		// Not before it has passed the pill: what is written there and here would lie on one another.
		readonly property real after: Math.max(0, Math.min(1, (shown.value - 0.1) * 3.4))
		// How far down, or in, its edge has come.
		readonly property real front: root.rail ? panelX + panelWidth : panelY + panelHeight
		Spring {
			id: shown
			to: root.open ? 1 : 0
			feel: root.open ? [0.32, 0.004] : [0.23, 0]
			epsilon: 0.0005
			onSettled: { Yutori.judge(); if (!root.open) island.clear(); }
		}
		Connections { target: root; function onOpenChanged() { if (root.open) island.show(Desk.panel); } }
		// Under a picture of it, nobody sees it go: it has to be away before that opens.
		Connections { target: Desk; function onAway() { if (!root.open) { shown.from(0); dark.from(0); island.clear(); } } }
		Connections { target: Desk; function onPanelChanged() { if (root.open) island.show(Desk.panel); } }

	}

	// The drop. It can be thrown to either side, or pushed back up.
	Item {
		id: drop
		readonly property real radius: Math.min(height / 2, 14)
		// Something is to hang from the pill, and what it is has its words and its size already.
		property bool out: false
		readonly property real rest: root.away ? 8 : 52
		x: (root.rail ? rest - (1 - hang.value) * width : root.width / 2 - width / 2) + throwing.value
		y: (root.rail ? (root.tallness-height)/2 : 12 + (rest - 12) * hang.value) + Math.min(0, carry.up)
		width: Math.max(1, spread.value)
		height: Math.max(1, long.value)
		visible: hanger.kind !== ""
		clip: true
		// Below the bar it falls forty pixels, beside it it goes its whole width: there a share of
		// the way would be a lurch.
		Spring {
			id: hang
			to: drop.out ? 1 : 0
			feel: drop.out ? Water.drop : [0.36, 0]
			most: root.rail ? 5 / Math.max(120, hanger.item?.implicitWidth ?? 120) : 0
			epsilon: root.rail ? 0.0005 : 0.002
			onSettled: if (!drop.out) {
				if (hanger.kind === "notice") { noticed.ready = false; noticed.ahead(); }
				hanger.kind = ""; throwing.jump(0);
			}
		}
		Spring { id: spread; to: drop.out ? hanger.item?.implicitWidth ?? 120 : 60; feel: drop.out ? Water.flow : [0.3, 0]; most: 6 }
		Spring { id: long; to: drop.out ? hanger.item?.implicitHeight ?? 44 : 24; feel: drop.out ? [0.32, 0.02] : [0.3, 0] }
		Spring {
			id: throwing
			property bool gone: false
			to: 0; feel: gone ? [0.4, 0] : Water.flow
			onSettled: if (gone) {
				gone = false;
				Notices.dismiss();
				if (Notices.current) { jump(0); hang.jump(0); hang.to = Qt.binding(() => drop.out ? 1 : 0); }
			}
		}
		Item {
			id: hanger
			property string kind: ""
			readonly property Item item: kind === "notice" ? noticed.item : hung.item
			implicitWidth: breadth; implicitHeight: item?.implicitHeight ?? 0
			width: implicitWidth; height: implicitHeight
			// A notice's card is made ahead, while nothing moves: making it takes longer than a picture lasts. One that has
			// been out has the last one's words, so a new one takes its place.
			Loader {
				id: noticed
				property bool ready: false
				function ahead() { Yutori.later(() => { if (noticed) noticed.ready = true; }); }
				Component.onCompleted: ahead()
				active: ready || hanger.kind === "notice"
				visible: hanger.kind === "notice"
				sourceComponent: notice
			}
			Loader { id: hung; sourceComponent: hanger.kind === "level" ? level : hanger.kind === "desk" ? desk : hanger.kind === "leaves" ? leaves : null }
			// The width of what is in it, not its own: that one follows only while x is being set, and x would run in a ring.
			readonly property real breadth: item?.implicitWidth ?? 0
			x: root.rail ? (parent.width - breadth) / 2 : Math.round(root.width / 2 - breadth / 2) - (root.width - parent.width) / 2
			// A notice grows with its drop, whole at every size, so that its words are there as soon as the drop is past the
			// pill: a drop that waited for its full width stood empty for a fifth of a second.
			readonly property bool grows: kind === "notice"
			scale: grows ? Math.max(0.05, Math.min(1, spread.value / Math.max(1, breadth))) : 1
			transformOrigin: Item.Top
			// The drop as it is seen from in there.
			readonly property rect ground: Qt.rect(
				breadth / 2 - (x + breadth / 2) / scale, -y / scale, spread.value / scale, long.value / scale
			)
			// Anything else is read only where there is room for it: never with its sides cut off by a drop that is
			// still growing, or already going.
			readonly property real fits: (grows ? 1 : Math.max(
				0, Math.min(1, (spread.value / Math.max(1, item?.implicitWidth ?? 1) - 0.93) / 0.06)
			)) * beside
			// In the left bar it comes out from under the clock, and is read when it is past that.
			readonly property real beside: root.rail ? Math.max(0, Math.min(1, (drop.x - 30) / 16)) : 1
			opacity: Math.max(0, Math.min(1, grows ? (hang.value - 0.25) * 5 : hang.value * 1.6 - 0.6)) * arrive.value * fits
			// Another kind of thing comes in where the one before was cut off. From one notice to the
			// next the card goes over by itself.
			readonly property Spring arrive: Spring { to: 1; feel: Water.still; epsilon: 0.002 }
			readonly property string says: root.hangs
			onSaysChanged: if (root.hangs && kind && kind !== root.hangs && hang.value > 0.3) arrive.from(0)
		}
		DragHandler {
			id: carry
			readonly property real up: active ? activeTranslation.y : 0
			enabled: root.hangs === "notice"
			target: null
			onActiveTranslationChanged: if (active) toss.moveTo(activeTranslation.x)
			onActiveChanged: {
				if (active) { Notices.held = true; toss.take(activeTranslation.x); return; }
				// Pushed up, the next one comes under the same pointer: that waits too.
				Notices.held = hanger.item?.held ?? false;
				toss.letGo(end => {
					if (activeTranslation.y < -24 && Math.abs(end) < 160) { throwing.to = 0; Notices.next(); }
					else if (Math.abs(end) > 160) { throwing.gone = true; throwing.to = Math.sign(end) * (root.width / 2 + 300); }
					else throwing.to = 0;
				});
			}
		}
		Hand { id: toss; spring: throwing }
		Connections {
			target: root
			function onHangsChanged() {
				if (root.hangs) hanger.kind = root.hangs;
				drop.out = root.hangs !== "";
			}
		}
		Component { id: notice; Notice { drop: hanger.ground } }
		Component { id: desk; Reached { } }
		Component { id: leaves; Reached { to: Desk.leaves || to } }
		Component { id: level; Level { of: osd.of; upright: root.rail } }
	}

	// The widgets lie ready on the screen one works on: once that has been another for a while,
	// they are made there and not here.
	Timer {
		running: root.here && root.landed && Stream.home !== root && (Stream.home === null || !Stream.home.open)
		interval: Stream.home ? 3000 : 1000
		onTriggered: Stream.home = root
	}
	Component.onDestruction: if (Stream.home === root) Stream.home = null

	// Enter when the wallpaper has begun to open.
	Timer { running: true; interval: 260; onTriggered: root.landed = true }
}
