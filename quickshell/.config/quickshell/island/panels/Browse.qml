import QtQuick
import Quickshell
import qs
import qs.parts
import qs.picker
import qs.seseragi
import "../picker/kinds.mjs" as Kinds
import "../shelf.mjs" as Said

// Finds files by a few letters of their names, or open windows by title and workspace. A file can
// be previewed beside the list, collected with others, copied and made smaller; the row under the
// pointer has buttons for it. A window can be dragged onto a workspace, or closed.
Item {
	id: root
	required property bool windows
	// It is made at rest and kept (Bar.qml). Out of sight it looks once more for everything, so that its rows are there
	// at the next opening, and then sleeps.
	property bool looks: true
	// What it knows of the desktop: out of sight, only when nothing moves.
	property var ws: Desk.ws
	property var screens: Desk.screens
	property string ids: ""
	function know() {
		if (screens !== Desk.screens) screens = Desk.screens;
		if (ws === Desk.ws) return;
		ws = Desk.ws;
		// A window has come or gone: its row as well.
		const now = [].concat(...ws.map(w => w.wins.map(x => x.id))).sort().join(" ");
		if (now !== ids && !visible) { looks = true; session.schedule(); }
		ids = now;
	}
	property bool asked: false
	function later() {
		if (visible) know();
		else if (!asked) { asked = true; Yutori.later(() => { if (root) { root.asked = false; root.know(); } }, "", true); }
	}
	Component.onCompleted: { ws = Desk.ws; screens = Desk.screens; }
	onVisibleChanged: {
		if (visible) { know(); sure = false; session.schedule(); return; }
		looks = true;
		Yutori.later(() => { if (root && !root.visible) { root.clean(); session.schedule(); } }, "", true);
	}
	// All windows again, or all files, and nothing chosen or collected.
	function clean() {
		wish = null;
		held = null;
		field.clear();
		previewing = false;
		shelf = [];
		session.space = -1;
		steps = 0;
	}
	readonly property Item wants: field
	// The selected row.
	readonly property Item chosen: list.currentItem
	// The index of the selected result. The list itself may still hold a window that is closing.
	property int row: -1
	readonly property var selected: session.results[row] ?? null
	readonly property int tall: 56
	readonly property int rows: Math.min(6, session.results.length)
	readonly property bool none: !session.results.length
	readonly property var nothing: ({ path: "", name: "", folder: "", ext: "", bytes: 0 })
	property bool previewing: false
	property var shelf: []
	readonly property var targets: shelf.length ? shelf : selected ? [selected.path] : []
	readonly property bool videoOnly: targets.length && targets.every(p => Smaller.video(p))
	readonly property int edge: Theme.room.edge
	// Where there is no room for the preview beside it, the list draws in.
	readonly property real wide: 720 - Math.max(0, 720 + 330 - Dots.broadest(root)) * unfold.value
	readonly property int listTop: windows ? 166 : 100
	Spring { id: unfold; to: root.previewing ? 1 : 0; feel: [0.29, 0.009]; epsilon: 0.001 }
	// While a window's row closes, at the pace of that.
	Spring { id: lines; to: root.none ? 176 : root.rows * root.tall; feel: come.moving ? Water.calm : [0.235, 0.001] }
	Spring { id: tray; to: root.tools ? 1 : 0; feel: Water.snap; epsilon: 0.001 }
	implicitWidth: wide + 330 * unfold.value
	readonly property bool canShrink: !windows && targets.length > 0 && targets.every(p => Smaller.accepts(p))
	readonly property bool tools: !windows && (canShrink || Smaller.message !== "" || drop.containsDrag)
	readonly property int foot: 56 + edge
	implicitHeight: Math.max(420 * unfold.value, listTop + lines.value + 112 * tray.value + foot)

	// A key pressed during a search acts on what it finds. Typing on cancels that.
	property var wish: null
	function once(act) { if (session.pending) wish = act; else act(); }
	function grant() { if (!wish || session.pending) return; const act = wish; wish = null; act(); }
	function mark() { if (!session.pending && selected) keep(selected.path); }
	function keep(path) {
		if (shelf.includes(path)) shelf = shelf.filter(p => p !== path);
		else if (shelf.length < 32) shelf = [...shelf, path];
	}
	function copyPath(path) { Copies.give(["--", path], path); Desk.close(); }
	function lookInto(i) { const same = row === i; row = i; previewing = !(same && previewing); }
	function back() { if (ghost.held) ghost.leave(); else if (previewing) previewing = false; else Desk.close(); }
	function again() { session.refresh = true; session.schedule(); }
	// Puts a filter into the search, or takes it out again.
	function narrow(word) {
		const of = word.includes(":") ? word.split(":")[0] + ":" : word[0], start = word === "kind:image" ? word : of,
			words = field.text.split(" ").filter(w => w);
		field.text = words.some(w => w.startsWith(of)) ? words.filter(w => !w.startsWith(of)).join(" ")
			: [...words, start].join(" ") + (start === word ? " " : "");
		field.forceActiveFocus(); field.cursorPosition = field.text.length;
	}
	function copy(files) {
		if (!targets.length || (!shelf.length && session.pending)) return;
		const many = targets.length > 1 ? targets.length + (files ? " files" : " paths") : "";
		if (files) Copies.give(["--type", "text/uri-list", "--", targets.map(Said.uri).join("\r\n") + "\r\n"], many || targets[0].split("/").pop());
		else Copies.give(["--", targets.join("\n")], many || targets[0]);
		Desk.close();
	}
	function shrink() {
		if ((shelf.length || !session.pending) && canShrink) Smaller.make(targets);
	}
	function openCopy() { if (Smaller.output) Desk.start(["xdg-open", Smaller.output]); }
	property int steps: 0
	// Whether what is in the list was found since it was opened, and not the time before.
	property bool sure: false
	// A program's name, from the id its window gives.
	function called(app) { return Programs.of(app)?.name || (app ?? "").split(".").pop(); }
	function step(n) {
		const count = session.results.length;
		if (count && sure) row = (row + n + count) % count;
		else steps += n;
	}
	function leap(n) {
		const count = session.results.length;
		if (count && sure) row = Math.max(0, Math.min(count - 1, row + n));
	}
	// A click counts even while something else is being searched for.
	function choose(row, folder, clicked) {
		if (!row || session.pending && !clicked) return;
		if (windows) Desk.focusWindow(row.id);
		else Desk.start(["xdg-open", folder ? row.path.slice(0, row.path.lastIndexOf("/")) : row.path]);
		Desk.close();
	}
	function byLetter(letter) {
		if (session.pending) return;
		const rows = session.results;
		for (let n = 1; n <= rows.length; n++) {
			const i = (row + n) % rows.length;
			if (rows[i].letter === letter) { row = i; return; }
		}
	}
	function jump(i) { Desk.close(); Desk.view(i); }
	function scope(ws) {
		session.space = ws;
		field.forceActiveFocus();
	}
	SearchSession {
		id: session
		awake: root.visible || root.looks
		retainRows: true
		windows: root.windows
		query: field.text
		onQueryChanged: root.wish = null
		onSpaceChanged: root.wish = null
		onAnswered: {
			root.foundBy = space + " " + query;
			if (root.found !== results) root.found = results;
			root.sure = true;
			// At once, so that the next key still acts on the window that was selected.
			if (root.windows) pick();
			Qt.callLater(resetSelection);
			if (!root.visible && query === "" && space < 0) root.looks = false;
		}
		function pick() {
			const first = root.windows && !query && space < 0 && results.length > 1 && results[0].focus ? 1 : 0,
				still = root.windows ? root.stands() : -1;
			root.row = still >= 0 ? still : results.length ? (first + root.steps + results.length) % results.length : -1;
			root.steps = 0;
			root.hold();
		}
		function resetSelection() {
			if (!root.windows) pick();
			list.see();
			root.grant();
		}
	}
	// When a window opens or closes, so does its row. The results of another search, or of
	// another workspace, are there at once.
	property var found: []
	property string foundBy: ""
	// The selected window by its id, and the order the list had then: windows that open, close or
	// change their titles do not move the selection, and a closed one leaves it to its neighbour.
	property var held: null
	onRowChanged: hold()
	function hold() {
		if (windows) held = session.results[row] ? { by: foundBy, id: session.results[row].id, all: session.results.map(w => w.id) } : null;
	}
	function stands(): int {
		if (held?.by !== foundBy) return -1;
		const was = held.all.indexOf(held.id),
			next = [
				held.id, ...held.all.slice(was + 1), ...held.all.slice(0, was).reverse()
			].find(id => session.results.some(w => w.id === id));
		return next === undefined ? -1 : session.results.findIndex(w => w.id === next);
	}
	Stays { id: come; items: root.windows ? root.found : []; of: root.foundBy; live: root.visible && root.sure }
	Connections {
		target: Desk
		function onAgain() { if (root.windows && root.visible) root.step(1); }
		function onWsChanged() { if (root.windows) root.later(); }
		function onScreensChanged() { if (root.windows) root.later(); }
		// Opened again while still closing: a fresh start, as in the launcher.
		function onPanelChanged() {
			root.wish = null;
			root.held = null;
			if (Desk.panel !== (root.windows ? "windows" : "files")) return;
			root.clean();
			// The last one is chosen first, also where neither the words nor the workspace change.
			session.pick();
			root.held = null;
		}
	}

	// --- The search field.
	Symbol { x: root.edge + 6; height: 58; size: 22; color: Theme.soft; text: root.windows ? "select_window" : "folder_open" }
	TextInput {
		id: field
		maximumLength: 256
		x: root.edge + 42; width: root.wide - x - root.edge - count.width - 12; height: 58
		verticalAlignment: TextInput.AlignVCenter; clip: true
		color: Theme.text; selectionColor: Theme.accent; selectedTextColor: Theme.overAccent
		font {
			family: Theme.font
			pixelSize: Theme.type.title
			weight: Theme.fontWeight
			variableAxes: Theme.fontAxes
			letterSpacing: Theme.fontSpacing
		}
		cursorDelegate: Rectangle { width: 2; radius: 1; color: Theme.accent; visible: field.activeFocus }
		Label {
			anchors { fill: parent; leftMargin: 4 }
			visible: !field.text && !field.preeditText
			color: Theme.faint
			font.pixelSize: Theme.type.title
			text: root.windows ? "Find a window, :program or @workspace" : "Find a file by name or initials"
		}
		Keys.onPressed: e => {
			const ctrl = e.modifiers & Qt.ControlModifier;
			const alt = e.modifiers & Qt.AltModifier;
			const digit = e.key - Qt.Key_1;
			e.accepted = true;
			if (e.key === Qt.Key_Escape) root.back();
			else if (ctrl && !root.windows && e.key === Qt.Key_Space) root.previewing = !root.previewing;
			else if (ctrl && !root.windows && e.key === Qt.Key_S) {
				if (e.modifiers & Qt.ShiftModifier) root.shelf = [];
				else root.once(root.mark);
			}
			else if (ctrl && !root.windows && e.key === Qt.Key_F) Smaller.rotateFormat();
			else if (ctrl && !root.windows && e.key === Qt.Key_L) Smaller.rotateSize();
			else if (root.windows && alt && e.key >= Qt.Key_A && e.key <= Qt.Key_Z) root.byLetter(String.fromCharCode(e.key).toLowerCase());
			else if (root.windows && alt && digit >= 0 && digit < Math.min(9, Desk.ws.length)) {
				if (root.selected && !session.pending && root.selected.ws !== digit) Desk.moveWindow(root.selected.id, digit);
			}
			else if (root.windows && !ctrl && !alt && !text && digit >= 0 && digit < Math.min(9, Desk.ws.length)) root.jump(digit);
			else if (root.windows && !text && (e.key === Qt.Key_Left || e.key === Qt.Key_Right)) {
				const count = Math.min(9, Desk.ws.length) + 1;
				root.scope((session.space + 1 + count + (e.key === Qt.Key_Left ? -1 : 1)) % count - 1);
			}
			else if (e.key === Qt.Key_Down || e.key === Qt.Key_Tab) root.step(1);
			else if (e.key === Qt.Key_Up || e.key === Qt.Key_Backtab) root.step(-1);
			else if (e.key === Qt.Key_PageDown) root.leap(7);
		else if (e.key === Qt.Key_PageUp) root.leap(-7);
		else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) root.once(() => root.choose(root.selected, ctrl));
			else if (ctrl && e.key === Qt.Key_O && !root.windows) { if (root.shelf.length) root.shrink(); else root.once(root.shrink); }
			else if (ctrl && e.key === Qt.Key_P && !root.windows) root.openCopy();
			else if (ctrl && e.key === Qt.Key_R && !root.windows) root.again();
			else if (ctrl && e.key === Qt.Key_W && root.windows) {
				if (root.selected && !session.pending && !e.isAutoRepeat) Desk.closeWindow(root.selected.id);
			}
			else if (ctrl && e.key === Qt.Key_C && !root.windows && (!selectedText || (e.modifiers & Qt.ShiftModifier))) {
				const files = !!(e.modifiers & Qt.ShiftModifier);
				if (root.shelf.length) root.copy(files); else root.once(() => root.copy(files));
			}
			else if (ctrl && root.windows && e.key >= Qt.Key_0 && e.key <= Qt.Key_0 + Math.min(9, Desk.ws.length))
				root.scope(e.key - Qt.Key_0 - 1);
			else e.accepted = false;
		}
	}
	Label {
		id: count
		x: root.wide - root.edge - 10 - width; height: 58
		text: session.busy && root.none ? "…" : root.none ? ""
			: session.results.length + (session.results.length === 60 ? " best" : " found")
		visible: !root.windows || field.text !== ""
		color: Theme.soft; font { pixelSize: Theme.type.small; features: ({ tnum: 1 }) }
	}

	// --- The workspaces, for the windows.
	Item {
		id: spaces
		readonly property real pitch: Math.floor((root.wide - 2 * root.edge + 6) / (1 + Math.min(9, root.ws.length)))
		x: root.edge; y: 62; visible: root.windows
		Honey { id: near }
		Honey { under: cards.count > session.space + 1 ? cards.itemAt(session.space + 1) : null; colour: Theme.picked }
		Repeater {
			id: cards
			model: root.windows ? 1 + Math.min(9, root.ws.length) : 0
			Press {
				id: card
				aloud: Desk.titled(called) + ", " + (wins.length === 1 ? "1 window" : wins.length + " windows")
				required property int index
				readonly property string called: index ? root.ws[index - 1]?.name ?? "" : "All"
				readonly property bool current: session.space === index - 1
				readonly property bool seen: index > 0 && root.screens.some(s => s.ws === index - 1)
				readonly property var wins: index ? root.ws[index - 1]?.wins ?? [] : [].concat(...root.ws.map(w => w.wins))
				readonly property int most: Math.max(1, Math.floor((width - 16) / 23))
				x: index * spaces.pitch; width: spaces.pitch - 6; height: 92; radius: Theme.round.card
				rest: Theme.raised; honey: near
				onPressed: e => { if (e.button === Qt.LeftButton) root.scope(index - 1); }
				MouseArea { anchors.fill: parent; acceptedButtons: Qt.RightButton; onClicked: if (card.index) root.jump(card.index - 1) }
				DropArea {
					id: here
					anchors.fill: parent; enabled: card.index > 0
					onDropped: if (ghost.held && ghost.win.ws !== card.index - 1) Desk.moveWindow(ghost.win.id, card.index - 1)
				}
				Rectangle {
					anchors.fill: parent; radius: parent.radius
					color: "transparent"
					visible: here.containsDrag && ghost.held
					border { width: 2; color: Theme.accent }
				}
				Title {
					x: 11; y: 9; height: 22; width: parent.width - 20 - (card.seen ? 22 : 0)
					text: Desk.titled(card.called)
					color: Theme.text
				}
				Symbol {
					visible: card.seen
					anchors { right: parent.right; rightMargin: 10 }
					y: 9; height: 22
					text: "visibility"
					size: Theme.type.lead
					color: Theme.mark
				}
				Row {
					x: 10; y: 37
					Stays { id: here_; items: card.wins.slice(0, card.most); live: root.visible && root.sure }
					Repeater {
						model: ScriptModel { values: here_.all }
						Item {
							id: sign
							required property var modelData
							width: 23 * modelData.part; height: 20; opacity: modelData.seen
							AppIcon {
								app: sign.modelData.item?.app || ""
								width: 20; height: 20
								scale: Math.min(1, sign.modelData.part)
								transformOrigin: Item.Left
							}
						}
					}
				}
				Label {
					x: 11; y: 66; height: 16; width: parent.width - 20
					text: card.index ? "Key " + card.index + (card.wins.length > card.most ? "   ·   " + card.wins.length : "")
						: card.wins.length + (card.wins.length === 1 ? " window" : " windows")
					color: Theme.soft; font.pixelSize: Theme.type.note
				}
			}
		}
	}

	// --- What narrows the search, for the files.
	Row {
		x: root.edge + 4; y: 62; height: 28; spacing: 7; visible: !root.windows && root.wide > 560
		Repeater {
			model: session.limited ? [] : ["in:folder", "ext:pdf,jpg", "kind:image", "=exactly", "-without"]
			Press {
				required property string modelData
				aloud: modelData
				onPressed: e => { if (e.button === Qt.LeftButton) root.narrow(modelData); }
				// Lit while it is in the search.
				readonly property bool used: field.text.split(" ").some(
					w => modelData.length > 5 && modelData.includes(":") ? w.startsWith(modelData.split(":")[0] + ":")
					: w.length > 1 && w[0] === modelData[0]
				)
				anchors.verticalCenter: parent.verticalCenter
				width: word.implicitWidth + 18; height: 28; radius: Theme.round.inner
				rest: used ? Theme.picked : Theme.raised
				Label {
					id: word; anchors.centerIn: parent
					text: parent.modelData
					color: parent.used ? Theme.mark : Theme.soft
					font.pixelSize: Theme.type.small
				}
			}
		}
		Label {
			visible: session.limited; height: 28
			text: "There are too many files: some are missing here."
			color: again.containsMouse ? Theme.text : Theme.soft
			font.pixelSize: Theme.type.small
			MouseArea { id: again; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.again() }
		}
	}
	Button {
		visible: !root.windows && !root.none
		x: root.wide - root.edge - 4 - width; y: 62; height: 28
		text: (root.shelf.length ? root.shelf.length + " collected   ·   " : "")
			+ (root.shelf.includes(root.selected?.path) ? "Take it out" : "Collect it")
		key: "Ctrl S"
		onPressed: root.mark()
	}

	// --- What was found.
	Nothing {
		id: blank
		// Fades in, stays during the next search, and goes at once when something is found.
		property bool sure: false
		there: root.none && (session.error !== "" || sure); visible: there
		Binding { target: blank; property: "sure"; value: root.none; when: !session.pending; restoreMode: Binding.RestoreNone }
		x: (root.wide - width) / 2; y: root.listTop + 6; room: 480
		symbol: session.error ? "error" : root.windows ? "select_window" : field.text ? "search_off" : "folder_open"
		title: session.error
			|| (
				root.windows ? (field.text ? "No window like that" : session.space >= 0 ? "This workspace is empty" : "No window is open")
				: field.text ? "No file like that" : "No files yet"
			)
		text: session.error ? "Close this and open it again."
			: root.windows
				? (
					session.space >= 0 ? "Ctrl 0 looks on every workspace."
					: field.text ? "Try a letter or two of its title or its program." : ""
				)
			: field.text ? "Fewer letters find more. Hidden files are left out,\nand Ctrl R looks for files that are new."
				: "What is in your home folder is found here."
	}
	Label {
		visible: root.none && !blank.there && session.pending && session.busy
		x: root.edge; width: root.wide - 2 * root.edge; y: root.listTop + 70
		horizontalAlignment: Text.AlignHCenter
		text: "Looking…"
		color: Theme.soft
	}
	component Does: Press {
		id: does
		aloud: name
		property string symbol: ""
		property string name: ""
		signal done()
		width: 34; height: 30; radius: Theme.round.inner
		onPressed: e => { if (e.button === Qt.LeftButton) done(); }
		Symbol { anchors.centerIn: parent; size: 19; text: does.symbol; color: does.area.containsMouse ? Theme.text : Theme.soft }
	}
	Resting { id: pointer }
	ListView {
		id: list
		x: root.edge - 6; y: root.listTop; width: root.wide - 2 * x; height: lines.value
		clip: true; reuseItems: !root.windows; enabled: !ghost.lost
		// Files are only counted here: the rows are written over by the next ones found, and not made anew at each letter.
		model: root.windows ? staying : session.results.length
		ScriptModel { id: staying; values: come.all }
		Honey { z: -1; under: list.currentItem; colour: Theme.picked; radius: Theme.round.card }
		// What the pointer selects is in view already, so the list does not scroll.
		property bool pointed: false
		function see() {
			currentIndex = root.windows ? come.place(root.row) : root.row;
			if (currentIndex >= 0 && !pointed) positionViewAtIndex(currentIndex, ListView.Contain);
		}
		Connections { target: root; function onRowChanged() { list.see(); } }
		// A row that has gone changes the others' indexes.
		Connections { target: come; function onAllChanged() { Qt.callLater(list.see); } }
		delegate: root.windows ? closing : plain
		Component {
			id: plain
			Item {
				id: seat
				required property int index
				width: list.width; height: root.tall
				Line { index: seat.index; modelData: session.results[seat.index] ?? root.nothing; onModelDataChanged: Qt.callLater(anew) }
			}
		}
		Component {
			id: closing
			Stay { id: slot; tall: root.tall; Line { index: slot.at; modelData: slot.item ?? ({}); height: slot.room } }
		}
		component Line: MouseArea {
			id: row
			// The row is reused for another file: the badge must not animate from the last one.
			function anew() { badge.from(badge.to); }
			required property int index
			required property var modelData
			readonly property bool on: root.row === index
			// As in the launcher, the second line of the chosen row is a step stronger.
			readonly property color quiet: on ? Theme.soft : Theme.faint
			readonly property bool kept: !root.windows && root.shelf.includes(modelData.path)
			readonly property var type: root.windows ? null : Kinds.file(modelData.ext)
			readonly property var way: root.windows ? [] : ("~/" + modelData.folder).replace(/\/$/, "").split("/")
			width: list.width; height: root.tall; hoverEnabled: true
			acceptedButtons: root.windows ? Qt.LeftButton | Qt.MiddleButton : Qt.LeftButton
			// A window can be dragged onto one of the workspaces above.
			drag.target: root.windows ? ghost : null; drag.smoothed: false
			preventStealing: root.windows
			cursorShape: drag.active ? Qt.ClosedHandCursor : Qt.PointingHandCursor
			onPositionChanged: e => {
				if (pointer.moved(row, e) && !pressed) { list.pointed = true; root.row = index; list.pointed = false; }
			}
			onPressed: e => { if (root.windows) ghost.take(row, e); }
			onReleased: if (drag.active) ghost.Drag.drop()
			onClicked: e => { if (e.button === Qt.MiddleButton) Desk.closeWindow(modelData.id); else root.choose(modelData, false, true); }
			Binding { ghost.held: true; when: row.drag.active }
			Token {
				// Centred in the full height, so that nothing slides while the row closes.
				x: 12; y: (root.tall - height) / 2; width: 36; height: 36
				row: root.windows ? row.modelData : row.type
				scale: lift.value
				readonly property real drawnAt: lift.to
				Spring { id: lift; to: row.on ? 1 : 0.92; feel: Water.drop; epsilon: 0.004 }
			}
			Rectangle {
				visible: scale > 0
				scale: Math.max(0, badge.value)
				Spring { id: badge; to: row.kept ? 1 : 0; feel: Water.drop; epsilon: 0.004 }
				x: 36; y: 32; width: 18; height: 18; radius: 9; color: Theme.accent
				Symbol { anchors.centerIn: parent; text: "check"; size: 13; color: Theme.overAccent }
			}
			// Only on the chosen row: the pointer chooses it as it moves, and one that only rests there while the
			// keys go on, or while a list comes under it, does not count.
			readonly property bool over: containsMouse && on && !drag.active
			readonly property real room: width - 62 - 44 - (over ? Math.max(tools.width, where.width) : where.width)
			Label {
				x: 62; y: 8; height: 21; width: parent.room
				font { pixelSize: Theme.type.lead; weight: Font.Medium }
				elide: root.windows ? Text.ElideRight : Text.ElideMiddle
				text: root.windows ? (row.modelData.title || row.modelData.app) : row.modelData.name
			}
			// Its folder. The last part is what people go by, so it stands out.
			Row {
				visible: !root.windows
				x: 62; y: 30; height: 18; spacing: 4
				Symbol { height: 18; text: "folder"; size: 14; color: row.quiet }
				Label {
					id: before; visible: text !== ""; height: 18
					width: Math.min(implicitWidth, Math.max(0, row.room - 26 - Math.min(inner.implicitWidth, 200)))
					elide: Text.ElideMiddle
					text: row.way.slice(0, -1).join(" / ")
					color: row.quiet
					font.pixelSize: Theme.type.small
				}
				Label { visible: before.visible; height: 18; text: "/"; color: row.quiet; font.pixelSize: Theme.type.small }
				Label {
					id: inner; height: 18; width: Math.min(implicitWidth, 200)
					text: row.way.length > 1 ? row.way[row.way.length - 1] : "Home"
					color: row.on ? Theme.text : Theme.soft
					font { pixelSize: Theme.type.small; weight: Font.Medium }
				}
			}
			Label {
				visible: root.windows; x: 62; y: 30; height: 18; width: parent.room
				color: Theme.soft
				font.pixelSize: Theme.type.small
				text: root.called(row.modelData.app) + (row.modelData.letter ? "   ·   Alt " + row.modelData.letter.toUpperCase() : "")
			}
			Column {
				id: where
				anchors { right: parent.right; rightMargin: 16 }
				y: (root.tall - height) / 2
				width: Math.min(160, Math.max(kindWord.implicitWidth, size.implicitWidth))
				visible: !row.over
				Label {
					id: kindWord; anchors.right: parent.right; width: Math.min(implicitWidth, 160)
					height: 19
					text: root.windows ? Desk.titled(row.modelData.wsName) : row.type.word
					color: Theme.soft
					font.pixelSize: Theme.type.small
				}
				Label {
					id: size; anchors.right: parent.right; visible: !root.windows; height: 18
					text: root.windows ? "" : Said.size(row.modelData.bytes)
					color: row.quiet
					font { pixelSize: Theme.type.small; features: ({ tnum: 1 }) }
				}
			}
			// Under the pointer: its buttons, and the name of the one pointed at.
			Column {
				id: tools
				visible: row.over
				anchors { right: parent.right; rightMargin: 10 }
				y: (root.tall - height) / 2
				readonly property string says: { for (const b of buttons.children) if (b.area?.containsMouse) return b.name; return ""; }
				Row {
					id: buttons
					anchors.right: parent.right
					Does {
						visible: !root.windows
						symbol: row.kept ? "check_circle" : "add_circle"
						name: row.kept ? "Take it out" : "Collect it"
						onDone: root.keep(row.modelData.path)
					}
					Does { visible: !root.windows; symbol: "visibility"; name: "Look inside"; onDone: root.lookInto(row.index) }
					Does {
						visible: !root.windows
						symbol: "folder_open"
						name: "Its folder"
						onDone: root.choose(row.modelData, true, true)
					}
					Does {
						visible: !root.windows
						symbol: "content_copy"
						name: "Copy the path"
						onDone: root.copyPath(row.modelData.path)
					}
					Does { visible: root.windows; symbol: "close"; name: "Close it"; onDone: Desk.closeWindow(row.modelData.id) }
				}
				Label {
					anchors { right: parent.right; rightMargin: 8 }
					height: 16; font.pixelSize: Theme.type.small; color: tools.says ? Theme.text : Theme.soft
					text: tools.says
						|| (root.windows ? Desk.titled(row.modelData.wsName) : row.type.word + "   ·   " + Said.size(row.modelData.bytes))
				}
			}
		}
	}
	// The window being dragged to a workspace.
	Rectangle {
		id: ghost
		property var win: null
		property bool held: false
		// Escape: the pointer loses it, and it stays where it was.
		property bool lost: false
		function leave() { lost = true; Qt.callLater(() => { ghost.lost = false; }); }
		function take(row: Item, e: var) { win = row.modelData; const p = row.mapToItem(root, e.x, e.y); x = p.x - 24; y = p.y - 20; }
		z: 10; visible: held
		width: Math.min(260, words.implicitWidth + 58); height: 40; radius: Theme.round.card; color: Theme.raised
		border { width: 1; color: Theme.accent }
		Drag.active: held
		Drag.hotSpot: Qt.point(24, 20)
		AppIcon { x: 10; y: 8; width: 24; height: 24; app: ghost.win?.app ?? "" }
		Label { id: words; x: 44; height: parent.height; width: parent.width - 54; text: ghost.win?.title || ghost.win?.app || "" }
	}

	// --- Smaller copies of the selected or collected files.
	Card {
		x: root.edge; y: list.y + list.height + 8; width: root.wide - 2 * root.edge; height: 98; pad: 0
		visible: tray.value > 0.01
		enabled: root.tools
		opacity: Math.max(0, (tray.value - 0.65) / 0.35)
		Symbol { x: 16; height: 54; size: 20; text: Smaller.output ? "check_circle" : "compress"; color: Theme.soft }
		Title {
			x: 46; height: 54; width: actions.x - x - 12
			text: drop.containsDrag ? "Drop pictures or videos"
				: Smaller.message || (root.targets.length > 1 ? root.targets.length + " smaller copies" : "A smaller copy")
		}
		Honey { id: doing; anchors.fill: actions }
		Row {
			id: actions
			anchors { right: parent.right; rightMargin: 10 }
			y: 10; spacing: 8
			Button {
				visible: !!Smaller.output
				honey: doing
				text: "Open"
				symbol: "open_in_new"
				key: "Ctrl P"
				onPressed: root.openCopy()
			}
			Button {
				visible: root.canShrink && !Smaller.busy
				honey: doing
				primary: true
				text: root.shelf.length > 1 ? "Make " + root.shelf.length : "Make it"
				key: "Ctrl O"
				onPressed: root.shrink()
			}
		}
		Honey { id: wanted; anchors.fill: wishes }
		Row {
			id: wishes
			x: 10; y: 54; spacing: 8
			Button {
				enabled: !root.videoOnly
				honey: wanted
				text: root.videoOnly ? "Video as MP4" : "Picture as " + Smaller.format.toUpperCase()
				key: root.videoOnly ? "" : "Ctrl F"
				onPressed: Smaller.rotateFormat()
			}
			Button {
				honey: wanted
				text: Smaller.fit ? "At most " + Smaller.fit + " wide" : "Original size"
				key: "Ctrl L"
				onPressed: Smaller.rotateSize()
			}
			Label { visible: root.wide > 560; height: 34; color: Theme.soft; text: "The original stays."; font.pixelSize: Theme.type.small }
		}
	}
	DropArea {
		id: drop
		enabled: !root.windows && !Smaller.busy
		anchors.fill: parent
		onDropped: e => {
			const urls = Array.from(e.urls, u => u.toString());
			if (!urls.length || urls.some(u => !u.startsWith("file:///"))) return;
			Smaller.make(urls.map(u => Said.path(u)));
			e.accept(Qt.CopyAction);
		}
	}

	// --- The preview, unfolded to the right.
	Loader {
		active: root.previewing || unfold.value > 0.001
		x: root.wide - 6; y: root.edge; width: 330 - root.edge + 6; height: root.height - 2 * root.edge
		opacity: Math.min(1, Math.max(0, (unfold.value - 0.42) * 1.78))
		transform: Rotation {
			origin { x: 0; y: root.height / 2 }
			axis { x: 0; y: 1; z: 0 }
			angle: (1 - unfold.value) * 82
		}
		sourceComponent: FilePreview { file: root.selected }
	}

	Column {
		width: root.wide; spacing: 6
		// From below: with nothing found there is one line only.
		anchors { bottom: parent.bottom; bottomMargin: root.edge }
		Repeater {
			model: root.windows && root.none
				? [[["1 – 9", "Go to workspace"], ["Ctrl 0 – 9", "Look on one workspace"]], [["Esc", "Close", root.back]]]
				: root.windows ? [[["1 – 9", "Go to workspace"], ["Alt 1 – 9", "Send window"], ["Ctrl 0 – 9", "Look on one workspace"]],
					[["↑ ↓", "Choose"], ["Alt letter", "By program"], ["Enter", "Go there"], ["Ctrl W", "Close it"], ["Esc", "Close", root.back]]]
				: root.none ? [[], [["Ctrl R", "Look again", root.again], ["Esc", "Close", root.back]]]
				: [
					[
						["↑ ↓", "Choose"], ["Enter", "Open"], ["Ctrl Enter", "Folder"],
						["Ctrl Space", root.previewing ? "Fold away" : "Look inside", ...(root.previewing ? [root.back] : [])]
					],
					// Clickable only for collected files: on its way here the pointer selects other rows.
					[
						[
							"Ctrl C", root.shelf.length > 1 ? "Copy the paths" : "Copy the path",
							...(root.shelf.length ? [() => root.copy(false)] : [])
						],
						[
							"Ctrl Shift C", root.shelf.length > 1 ? "Copy the files" : "Copy the file",
							...(root.shelf.length ? [() => root.copy(true)] : [])
						],
						...(root.shelf.length ? [["Ctrl Shift S", "Take all out", () => root.shelf = []]] : []),
						["Esc", root.previewing ? "Back" : "Close", root.back]]]
			Hints {
				required property var modelData
				anchors.horizontalCenter: parent.horizontalCenter
				room: root.wide - 2 * root.edge
				keys: modelData
			}
		}
	}
}
