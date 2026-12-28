import Quickshell
import QtQuick
import qs
import qs.parts
import qs.picker
import qs.seseragi
import qs.seseragi.effects
import "../find.mjs" as Find

// The programs whose copies are never kept, chosen from those that are open or installed. Enter
// leaves one out or takes it back in; Ctrl D, pressed twice, forgets what was kept of it.
Item {
	id: root
	readonly property Item wants: field
	// The selected row.
	readonly property Item chosen: list.currentItem
	readonly property string typed: field.text.trim()
	property string back: ""
	property string wanted: ""

	// --- The programs. A window may give a name that its .desktop file does not, so a row has every
	// name it is known by, and all of them are left out.
	property var all: []
	property bool settled: false
	function has(r, app: string): bool { return r.names.some(n => n.toLowerCase() === app.toLowerCase()); }
	function put(rows, app: string, open: bool) {
		if (!app) return;
		const e = Programs.of(app), key = (e?.id ?? app).toLowerCase();
		let r = rows.find(r => r.key === key);
		if (!r) {
			r = { key: key, name: e?.name || app.split(".").pop(), icon: e?.icon || app.toLowerCase(), names: [], open: false };
			rows.push(r);
		}
		// The name of its .desktop file last: that is the one that stays in the settings file.
		if (e && !has(r, e.id)) r.names.push(e.id);
		if (!has(r, app)) r.names.unshift(app);
		r.open = r.open || open;
	}
	function gather() {
		const rows = [];
		put(rows, wanted, false);
		for (const w of Desk.windows) put(rows, w.app, true);
		for (const e of DesktopEntries.applications.values) put(rows, e.id, false);
		for (const app of Copies.said.own) put(rows, app, false);
		all = rows;
	}
	function look() { Copies.look([].concat(...all.map(r => r.names))); }
	// A program that opens only now comes at the end, and the selection stays.
	function join() {
		if (!settled) return;
		const late = Desk.windows.map(w => w.app).filter(a => a && !all.some(r => has(r, a)));
		if (!late.length) return;
		const rows = [...all];
		for (const app of late) put(rows, app, true);
		all = rows;
		look();
	}
	Connections { target: Desk; function onWindowsChanged() { root.join(); } }
	function of(row) {
		const each = row.names.map(n => Copies.said.apps[n]).filter(s => s);
		return {
			never: each.length > 0 && each.every(s => s.never),
			manager: each.some(s => s.manager),
			kept: [...new Set([].concat(...each.map(s => s.kept)))]
		};
	}
	// Those left out first, then those that are open. The order stays when a row is changed.
	function settle() {
		if (settled) return;
		const own = Copies.said.own.length;
		if (own && !all.some(r => r.asked)) { gather(); all.forEach(r => r.asked = true); look(); return; }
		const rank = r => r.names.includes(wanted) ? 0 : of(r).never ? 1 : r.open ? 2 : 3;
		all = all.map(r => ({ r: r, at: rank(r) })).sort((a, b) => a.at - b.at || a.r.name.localeCompare(b.r.name)).map(x => x.r);
		settled = true;
		join();
	}
	Component.onCompleted: {
		below = Click.panel; Click.panel = root;
		wanted = Copies.wanted; back = Copies.back;
		Copies.wanted = ""; Copies.back = "";
		gather();
		look();
	}
	// Over the settings, which stay as they are below: theirs again afterwards.
	property Item below: null
	Component.onDestruction: { if (Click.panel === root) Click.panel = below; Copies.leave(); }
	Connections { target: Copies; function onSaidChanged() { root.settle(); } }

	readonly property var rows: !settled ? []
		: typed ? Find.best(
			all.map(
				r => Object.assign(
					{ score: Math.max(Find.fit(r.name, typed), ...r.names.map(n => Find.fit(n.split(".").pop(), typed) * 0.8)) }, r
				)
			),
			60
		)
		: all
	readonly property var row: rows[list.currentIndex] ?? null
	readonly property var now: row ? of(row) : null

	// --- What the keys do. "armed" waits for the second press.
	property string armed: ""
	onArmedChanged: if (armed) disarm.restart(); else disarm.stop()
	Timer { id: disarm; interval: 3000; onTriggered: root.armed = "" }
	function turn(row) {
		if (!row) return;
		const it = of(row);
		if (it.never && it.manager && armed !== "in " + row.key) { armed = "in " + row.key; return; }
		armed = "";
		for (const n of row.names) Copies.run(it.never ? "keep" : "never", n);
	}
	function forget(row) {
		const ids = row ? of(row).kept : [];
		if (!ids.length) return;
		if (armed !== "of " + row.key) { armed = "of " + row.key; return; }
		armed = "";
		Copies.run("forget", ...ids.map(String));
	}
	function forgetAll() {
		if (!Copies.said.all) return;
		if (armed !== "all") { armed = "all"; return; }
		armed = "";
		Copies.run("forget", "everything");
	}
	function leave() {
		if (armed) armed = "";
		else if (field.text) field.text = "";
		else if (back) Desk.panel = back;
		else Desk.close();
	}
	function copies(n: int): string { return n === 1 ? "1 copy" : n + " copies"; }
	function them(n: int): string { return n === 1 ? "it" : "them"; }
	// The row that was selected by hand, and the search it was found with.
	property string held: ""
	property string heldBy: ""
	function hold(i: int) { list.currentIndex = i; held = rows[i]?.key ?? ""; heldBy = typed; }
	onRowsChanged: {
		const at = held && heldBy === typed ? rows.findIndex(r => r.key === held) : -1;
		armed = "";
		list.currentIndex = Math.max(0, at);
		if (at < 0) list.positionViewAtBeginning();
	}

	// --- How it looks.
	readonly property int edge: Theme.room.edge
	readonly property int each: 56
	implicitWidth: 680
	implicitHeight: 118 + 8 * each + 22 + hints.height + 16

	Row {
		x: root.edge + 6; y: 14; height: 26; spacing: 10
		Symbol { height: 26; size: 21; text: "content_paste_off"; color: Theme.soft }
		Title { height: 26; text: "What the clipboard never keeps"; size: Theme.type.title }
	}
	Label {
		x: root.edge + 6; y: 42; height: 20; width: root.implicitWidth - 2 * x
		text: Copies.wrong || "Choose the programs it leaves out. Copies marked as passwords are never kept."
		color: Copies.wrong ? Theme.red : Theme.soft
	}
	// parts/Field would do, but it keeps Ctrl D to itself.
	Rectangle {
		x: root.edge; y: 70; width: root.implicitWidth - 2 * root.edge; height: 40
		radius: Theme.round.inner
		color: Theme.surface
		Rim { anchors.fill: parent; radius: parent.radius; color: Theme.accent; end: Theme.companion }
		Symbol { x: 12; height: parent.height; text: "search"; color: Theme.soft }
		Label {
			x: 40; width: parent.width - 54; height: parent.height
			visible: !field.text && !field.preeditText
			text: "Find a program"
			color: Theme.faint
			font.pixelSize: Theme.type.lead
		}
		TextInput {
			id: field
			x: 40; width: parent.width - 54; height: parent.height
			verticalAlignment: TextInput.AlignVCenter; clip: true; maximumLength: 400
			color: Theme.text; selectionColor: Theme.accent; selectedTextColor: Theme.overAccent
			font {
				family: Theme.font
				pixelSize: Theme.type.lead
				weight: Theme.fontWeight
				variableAxes: Theme.fontAxes
				letterSpacing: Theme.fontSpacing
			}
			Keys.onPressed: e => root.press(e)
		}
	}
	function press(e) {
		const ctrl = e.modifiers & Qt.ControlModifier, shift = e.modifiers & Qt.ShiftModifier;
		e.accepted = true;
		if (e.key === Qt.Key_Escape) root.leave();
		else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { if (!e.isAutoRepeat) root.turn(root.row); }
		else if (e.key === Qt.Key_Down || e.key === Qt.Key_Tab || (ctrl && (e.key === Qt.Key_N || e.key === Qt.Key_J))) list.move(1);
		else if (e.key === Qt.Key_Up || e.key === Qt.Key_Backtab || (ctrl && (e.key === Qt.Key_P || e.key === Qt.Key_K))) list.move(-1);
		else if (e.key === Qt.Key_PageDown) list.move(7);
		else if (e.key === Qt.Key_PageUp) list.move(-7);
		else if (ctrl && e.key === Qt.Key_D) { if (!e.isAutoRepeat) { if (shift) root.forgetAll(); else root.forget(root.row); } }
		else e.accepted = false;
	}

	Resting { id: pointer }
	ListView {
		id: list
		x: root.edge - 8; y: 118; width: root.implicitWidth - 2 * x; height: 8 * root.each
		clip: true
		model: root.rows
		boundsBehavior: Flickable.DragAndOvershootBounds
		Honey { z: -1; under: list.currentItem; colour: Theme.picked; radius: Theme.round.card }
		onCurrentIndexChanged: { root.armed = ""; positionViewAtIndex(currentIndex, ListView.Contain); }
		function move(by: int) {
			if (count)
				root.hold(Math.abs(by) === 1 ? (currentIndex + by + count) % count : Math.max(0, Math.min(count - 1, currentIndex + by)));
		}
		delegate: MouseArea {
			id: line
			required property var modelData
			required property int index
			readonly property bool on: ListView.isCurrentItem
			readonly property var it: root.of(modelData)
			readonly property bool asks: root.armed === "in " + modelData.key || root.armed === "of " + modelData.key
			width: ListView.view.width; height: root.each
			hoverEnabled: true; cursorShape: Qt.PointingHandCursor
			onPositionChanged: e => { if (pointer.moved(line, e)) root.hold(index); }
			// The second half of a double click is not the second press that a password manager asks for.
			onClicked: if (!Click.again("never " + modelData.key, Click.sure)) root.turn(modelData)
			onDoubleClicked: { }
			Danger {
				anchors.fill: parent; radius: Theme.round.card; opacity: red.value
				visible: opacity > 0
				Spring { id: red; to: line.asks ? 1 : 0; feel: Water.snap; epsilon: 0.005 }
			}
			Token { x: 14; anchors.verticalCenter: parent.verticalCenter; width: 34; height: 34; row: line.modelData }
			Label {
				x: 62; y: 9; height: 20; width: disc.x - x - 14
				text: line.modelData.name
				color: line.asks ? Theme.base : Theme.text
				font { pixelSize: Theme.type.lead; weight: Font.Medium }
			}
			Label {
				x: 62; y: 30; height: 17; width: disc.x - x - 14
				readonly property int kept: line.it.kept.length
				text: root.armed === "in " + line.modelData.key ? "Enter again to keep what is copied in this password manager"
					: root.armed === "of " + line.modelData.key
						? "Ctrl D again to forget " + (kept === 1 ? "its copy" : "its " + root.copies(kept))
					: [
						line.it.never ? (line.it.manager ? "Password manager, never kept" : "Never kept")
							: line.modelData.open ? "Open now" : "",
						kept ? (line.it.never ? root.copies(kept) + " from before: Ctrl D forgets " + root.them(kept) : root.copies(kept) + " kept") : ""].filter(t => t).join("   ·   ") || "Kept"
				color: said.value
				Tint { id: said; to: line.asks ? Theme.base : line.on ? Theme.soft : Theme.faint }
				font { pixelSize: Theme.type.small; weight: line.asks ? Font.Medium : Font.Normal }
			}
			// In the accent while it is left out, like the switches of the control centre.
			Rectangle {
				id: disc
				anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
				width: 32; height: 32; radius: 16
				color: Theme.alpha(Theme.text, Theme.lightTheme ? 0.07 : 0.085)
				// The accent grows behind the symbol, which must be wholly on it or wholly off it in every frame.
				Spring { id: full; to: line.it.never ? 1 : 0; feel: Water.drop; epsilon: 0.004 }
				Rectangle {
					anchors.fill: parent; radius: 16
					color: Theme.quiet
					visible: opacity > 0; opacity: Math.max(0, Math.min(1, full.value * 6))
					scale: 0.6 + 0.4 * full.value
				}
				Symbol {
					anchors.centerIn: parent
					size: 18
					text: line.it.never ? "content_paste_off" : "content_paste"
					color: full.value > 0.08 ? Theme.mark : Theme.soft
				}
			}
		}
	}
	More { of: list }
	Nothing {
		// Fades in, and goes at once when a program fits.
		there: root.settled && !root.rows.length; visible: there
		anchors.horizontalCenter: parent.horizontalCenter; y: 190; room: 480
		symbol: "search_off"; title: "No program is called that"
		text: "Open it once, and it is in this list.\nOr run watari clipboard never NAME in a terminal."
	}
	Danger {
		visible: every.visible; opacity: every.opacity; anchors.centerIn: every
		width: Math.min(every.width, every.implicitWidth + 64); height: 22
	}
	Symbol {
		visible: every.visible; opacity: every.opacity
		x: every.x + (every.width - every.implicitWidth) / 2 - 24; y: every.y; height: 22
		size: 16
		text: "warning"
		color: Theme.base
	}
	Label {
		id: every
		visible: root.armed === "all"
		opacity: dawn.value
		Spring { id: dawn; to: every.visible ? 1 : 0; feel: Water.still; epsilon: 0.004 }
		x: root.edge; width: root.implicitWidth - 2 * x; y: 118 + 8 * root.each; height: 22
		horizontalAlignment: Text.AlignHCenter
		text: "Ctrl Shift D again to forget everything: " + root.copies(Copies.said.all)
		color: Theme.base; font { pixelSize: Theme.type.small; weight: Font.Medium }
	}
	Hints {
		id: hints
		anchors.horizontalCenter: parent.horizontalCenter
		y: root.implicitHeight - height - 16
		room: root.implicitWidth - 2 * root.edge
		keys: [...(root.row ? [["↑ ↓", "Choose"], ["Enter", root.now?.never ? "Keep again" : "Never keep", () => root.turn(root.row)]] : []),
			...(root.now?.kept.length ? [["Ctrl D", "Forget its copies", () => root.forget(root.row)]] : []),
			...(Copies.said.all ? [["Ctrl Shift D", "Forget all", root.forgetAll]] : []),
			["Esc", root.typed && !root.armed ? "All of them" : root.armed || root.back ? "Back" : "Close", root.leave]]
	}
}
