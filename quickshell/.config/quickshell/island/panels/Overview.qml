import Quickshell
import Quickshell.Io
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "../shelf.mjs" as Said

// Every workspace in small, with its windows as they look. Click one to go there;
// drag a window to another to move it; its cross or a middle click closes it.
Item {
	id: root
	property real room: 1920
	readonly property Item wants: keys
	// The selected workspace, without its name.
	readonly property Item chosen: each.count > at ? each.itemAt(at)?.rim ?? null : null
	readonly property int n: Desk.ws.length
	property int at: Desk.here?.ws ?? 0
	readonly property var shape: Desk.here ?? ({ x: 0, y: 0, w: 1920, h: 1080 })

	// As large as the screen allows. On a small screen the island scales its panels down, so there is
	// more room than the screen's size suggests.
	readonly property real drawn: parent?.scale ?? 1
	readonly property real dots: Dots.of(root)
	readonly property int across: n <= 3 ? Math.max(1, n) : n === 4 ? 2 : n <= 6 ? 3 : n <= 8 ? 4 : 5
	readonly property int rows: Math.max(1, Math.ceil(n / across))
	readonly property real gap: Theme.room.card
	readonly property real aside: 24
	readonly property real named: 38
	readonly property real cell: Math.floor(Math.min(460, (room / drawn - 120 - aside * (across - 1)) / across,
		((Math.min(shape.h - 40, 940) - 60) / drawn - 2 * Theme.room.edge - 32 - rows * named - (rows - 1) * gap) / rows * shape.w / shape.h))
	readonly property real tall: Math.round(cell * shape.h / shape.w)
	readonly property real part: cell / shape.w
	function left_(i: int): real {
		const row = Math.floor(i / across), there = Math.min(across, n - row * across);
		return Theme.room.edge + (i % across + (across - there) / 2) * (cell + aside);
	}
	function top_(i: int): real { return Theme.room.edge + Math.floor(i / across) * (tall + named + gap); }
	implicitWidth: across * (cell + aside) - aside + 2 * Theme.room.edge
	implicitHeight: rows * (tall + named + gap) - gap + 12 + 20 + 2 * Theme.room.edge

	function go(i: int) { Desk.close(); Desk.view(i); }
	function step(by: int) { at = (at + by + n) % n; }
	// Super+O again, while it is open.
	Connections { target: Desk; function onAgain() { root.step(1); } }

	Item {
		id: keys
		focus: true
		Keys.onPressed: e => {
			e.accepted = true;
			if (e.key === Qt.Key_Left || e.key === Qt.Key_Backtab || e.key === Qt.Key_H) root.step(-1);
			else if (e.key === Qt.Key_Right || e.key === Qt.Key_Tab || e.key === Qt.Key_L) root.step(1);
			else if (e.key === Qt.Key_Down || e.key === Qt.Key_J) {
				if (Math.floor(root.at / root.across) < root.rows - 1) root.at = Math.min(root.n - 1, root.at + root.across);
			}
			else if (e.key === Qt.Key_Up || e.key === Qt.Key_K) { if (root.at >= root.across) root.at -= root.across; }
			else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) root.go(root.at);
			else if (e.key >= Qt.Key_1 && e.key < Qt.Key_1 + Math.min(9, root.n)) root.go(e.key - Qt.Key_1);
			else if (e.key === Qt.Key_Home) root.at = 0;
		else if (e.key === Qt.Key_End) root.at = root.n - 1;
		else if (e.key === Qt.Key_Escape) { if (mover.held) mover.held.leave(); else Desk.close(); }
			else e.accepted = false;
		}
	}

	// Pictures of the windows, taken one after another once the panel is open, those of the selected
	// workspace first. A window whose `shot` or size has changed is taken again, and keeps its old
	// picture until then. Each comes with its scale: so many dots of it are one of the window's.
	property var pictures: ({})
	property var taken: ({})
	function look(w: var): string { return [w.shot, w.w, w.h].join(" "); }
	readonly property string shots: Desk.windows.map(look).join(" ")
	onShotsChanged: if (!begin.running) next()
	Timer { id: begin; interval: 240; running: true; onTriggered: root.next() }
	function next() {
		if (camera.running) return;
		const due = Desk.windows.filter(w => w.shot && (w.w || w.tile) && taken[w.id] !== look(w));
		const w = due.find(w => w.ws === at) ?? due[0];
		if (!w) return;
		taken[w.id] = look(w);
		camera.of = w.id;
		camera.fine = Math.min(dots, dots * part);
		// As fine as it is drawn here, and no finer.
		camera.command = [
			"bash", "-o", "pipefail", "-c", 'grim -T "$1" -s "$2" -l 1 - | base64 -w0', "overview", w.shot,
			camera.fine.toFixed(3)
		];
		camera.running = true;
	}
	Process {
		id: camera
		property var of: 0
		property real fine: 1
		stdout: StdioCollector { id: pixels; waitForEnd: true }
		onExited: code => {
			if (code === 0 && pixels.text)
				root.pictures = Object.assign({}, root.pictures, { [of]: { source: "data:image/png;base64," + pixels.text, fine: fine } });
			root.next();
		}
	}

	// `held`: the window the pointer has. Escape puts that back first.
	QtObject { id: mover; property int from: -1; property Item held: null }
	Resting { id: pointer }
	// Behind them all, and a little larger than the selected one: it shows as a frame round it, and
	// between two as it runs from one to the next.
	Honey { under: each.count > root.at ? each.itemAt(root.at).rim : null; colour: Theme.accent; hero: true; radius: Theme.round.card + 3 }
	// The same, a little wider, round the one a window is dragged over.
	Honey { id: aim; colour: Theme.accent; hero: true; radius: Theme.round.card + 5 }
	// All positions are measured from the panel's middle, which stays put when the panel widens.
	readonly property real middle: implicitWidth / 2
	Stays { id: spaces; items: Desk.ws.map((ws, i) => ({ id: i, ws: ws })) }
	Repeater {
		id: each
		model: ScriptModel { values: spaces.all }
		Item {
			id: one
			required property var modelData
			required property int index
			readonly property var ws: modelData?.item.ws ?? null
			readonly property bool on: root.at === index
			readonly property int many: ws?.wins.length ?? 0
			// A workspace that goes has no place any more, and fades where it is.
			readonly property var place: index < root.n ? [root.left_(index) - root.middle, root.top_(index), root.cell, root.tall] : null
			property var had: [0, 0, root.cell, root.tall]
			onPlaceChanged: if (place) had = place
			Body { id: lies; link: 0; to: one.place ?? one.had }
			readonly property real high: lies.values[3] ?? 0
			x: root.middle + (lies.values[0] ?? 0); y: lies.values[1] ?? 0; width: lies.values[2] ?? 0; height: high + root.named
			// Each covers what sticks out of the one before it. Its windows lie half a step above it.
			z: index
			opacity: modelData?.seen ?? 0; scale: 0.86 + 0.14 * (modelData?.part ?? 0)
			enabled: modelData?.there ?? false
			readonly property Item rim: Item { parent: one; x: -3; y: -3; width: one.width + 6; height: one.high + 6 }
			readonly property Item wider: Item { parent: one; x: -5; y: -5; width: one.width + 10; height: one.high + 10 }
			readonly property bool aimed: area.containsDrag && mover.from !== index
			onAimedChanged: if (aimed) aim.over(wider, Theme.accent); else aim.off(wider)
			Component.onDestruction: aim.off(wider)
			Spring { id: lit; to: one.on || area.containsDrag ? 1 : 0; feel: Water.still; epsilon: 0.004 }
			DropArea {
				id: area
				// Takes a drop on its name as well.
				anchors.fill: parent
				onDropped: drop => { if (mover.from !== one.index) { drop.source.wait(); Desk.moveWindow(drop.source.win.id, one.index); } }
				Cover {
					// Loaded once at its final size, and scaled to the current one.
					width: root.cell; height: root.tall
					transform: Scale { xScale: one.width / root.cell; yScale: one.high / root.tall }
					radius: Theme.round.card; symbol: ""
					source: Wallpaper.current ? Said.uri(Wallpaper.current) : ""
					Rectangle { anchors.fill: parent; color: Theme.base; opacity: 0.46 - 0.36 * lit.value }
					Rectangle {
						anchors.fill: parent; radius: Theme.round.card
						color: "transparent"
						border { width: 1; color: Theme.alpha(Theme.text, 0.12) }
					}
				}
				MouseArea {
					id: ground; anchors.fill: parent
					hoverEnabled: true
					cursorShape: Qt.PointingHandCursor
					onPositionChanged: e => { if (pointer.moved(ground, e)) root.at = one.index; }
					onClicked: root.go(one.index)
				}
			}
			Title {
				x: 4; y: one.high + 8; height: 28; width: Math.min(implicitWidth, parent.width - count.width - 20)
				size: Theme.type.title; text: Desk.titled(one.ws?.name ?? ""); color: Theme.text
			}
			Label {
				id: count
				anchors { right: parent.right; rightMargin: 4 }
				y: one.high + 10; height: 26
				text: (one.index === Desk.here?.ws && one.width > 240 ? "You are here   ·   " : "")
					+ (one.many ? one.many + (one.many === 1 ? " window" : " windows") : "Empty")
				color: one.many ? Theme.soft : Theme.faint
			}
		}
	}
	// The windows of all workspaces in one list, so that one sent to another workspace keeps its item
	// and its picture, and moves there.
	Stays { id: panes; items: [].concat(...Desk.ws.map((ws, i) => ws.wins.map((w, nth) => Object.assign({}, w, { ws: i, nth: nth })))) }
	Repeater {
		model: ScriptModel { values: panes.all }
		Rectangle {
			id: win_
			required property var modelData
			readonly property var win: modelData?.item ?? ({ ws: 0 })
			// Where it is on its screen. One that was never shown lies in a cascade, and so does one that
			// niri has scrolled out of view: it says how large that one is, but not where. The cascade
			// stays inside the picture of its workspace.
			readonly property var screen: Desk.screens.find(s => win.x >= s.x && win.x < s.x + s.w) ?? root.shape
			readonly property real px: root.left_(win.ws) - root.middle + (win.w ? (win.x - screen.x) * root.part : aside(26, screen.w, wide.to))
			readonly property real py: root.top_(win.ws) + (win.w ? (win.y - screen.y) * root.part : aside(20, screen.h, high.to))
			function aside(step: real, room: real, own: real): real {
				return Math.max(4, Math.min(10 + win.nth * step, room * root.part - own - 4));
			}
			readonly property bool seen: face.there
			// Dropped on another workspace, it stays there until the desktop says where it is now.
			property bool waits: false
			property point laid: Qt.point(0, 0)
			function wait() { laid = Qt.point(x - root.middle, y); waits = true; given.restart(); }
			Timer { id: given; interval: 500; onTriggered: win_.waits = false }
			// While it moves to another workspace it is above them all.
			readonly property int home: win.ws
			property bool flies: false
			onHomeChanged: { flies = true; waits = false; }
			Component.onCompleted: flies = false
			Spring { id: across; to: win_.waits ? win_.laid.x : win_.px; onMovingChanged: if (!moving) win_.flies = false }
			Spring { id: down; to: win_.waits ? win_.laid.y : win_.py }
			Spring { id: wide; to: Math.max(18, (win_.win.w ?? win_.win.tile?.[2] ?? 900) * root.part - 1) }
			Spring { id: high; to: Math.max(16, (win_.win.h ?? win_.win.tile?.[3] ?? 620) * root.part - 1) }
			x: root.middle + across.value; y: down.value; width: wide.value; height: high.value
			z: drag.drag.active ? root.n + 2 : flies && across.moving || waits ? root.n + 1 : win.ws + (win.front ? 0.7 : 0.5)
			// Goes on from where it was let go, above the others.
			function settle() {
				flies = true;
				across.from(x - root.middle); down.from(y);
				x = Qt.binding(() => root.middle + across.value); y = Qt.binding(() => down.value);
				mover.from = -1;
			}
			radius: 7
			color: Theme.alpha(Theme.raised, 0.94)
			// Fades in early, so that no hole shows: the others are moving already.
			opacity: Math.max(0, Math.min(1, 2.5 * (modelData?.part ?? 0)))
			// Disabled for a moment, the pointer loses it, and it goes back.
			property bool lost: false
			function leave() { lost = true; Qt.callLater(() => { win_.lost = false; }); }
			enabled: (modelData?.there ?? false) && !lost
			Drag.active: drag.drag.active
			Drag.source: win_
			// Dropped where the pointer is, not where the window's middle is.
			Drag.hotSpot: Qt.point(width / 2 + (held.x - width / 2) / lift.value, height / 2 + (held.y - height / 2) / lift.value)
			property point held: Qt.point(0, 0)
			scale: lift.value * (0.8 + 0.2 * (modelData?.part ?? 0))
			Spring {
				id: lift
				to: drag.drag.active ? 1.06 : drag.containsMouse || cross.containsMouse ? 1.012 : 1
				epsilon: 0.001
				feel: Water.drop
			}
			Spring { id: shown; to: win_.seen ? 1 : 0; feel: Water.still; epsilon: 0.004 }
			Clip {
				anchors.fill: parent; radius: parent.radius; color: "transparent"
				opacity: shown.value; visible: opacity > 0
				Likeness {
					id: face
					readonly property var its: root.pictures[win_.win.id] ?? null
					anchors.fill: parent
					source: its?.source ?? ""; fine: its?.fine ?? 1; part: root.part
				}
			}
			Rectangle {
				anchors.fill: parent; radius: parent.radius
				color: "transparent"
				border { width: win_.win.focus ? 1.5 : 1; color: Theme.alpha(Theme.text, win_.win.focus ? 0.5 : 0.2) }
			}
			// Its icon: in the middle until there is a picture, then in the corner.
			Rectangle {
				readonly property real most: Math.min(44, win_.height * 0.5, win_.width * 0.5)
				readonly property real small: Math.min(26, win_.height * 0.34, win_.width * 0.34)
				readonly property real inset: Math.min(8, small * 0.3)
				width: most + (small - most) * shown.value; height: width; radius: width * 0.28
				x: (win_.width - width) / 2 + (inset - (win_.width - width) / 2) * shown.value
				y: (win_.height - height) / 2 + (win_.height - height - inset - (win_.height - height) / 2) * shown.value
				color: Theme.alpha(Theme.base, 0.86 * shown.value)
				AppIcon { anchors { fill: parent; margins: 3 * shown.value } most: 44; app: win_.win.app }
			}
			MouseArea {
				id: drag
				anchors.fill: parent
				hoverEnabled: true
				drag.target: win_; drag.smoothed: false
				// Breaks the bindings, so that only the pointer moves it.
				drag.onActiveChanged: {
					if (drag.drag.active) { win_.x = win_.x; win_.y = win_.y; mover.held = win_; }
					else if (mover.held === win_) mover.held = null;
				}
				acceptedButtons: Qt.LeftButton | Qt.MiddleButton
				cursorShape: drag.drag.active ? Qt.ClosedHandCursor : Qt.PointingHandCursor
				onPositionChanged: e => { if (pointer.moved(drag, e) && !pressed) root.at = win_.win.ws; }
				onPressed: e => { win_.held = Qt.point(e.x, e.y); mover.from = win_.win.ws; }
				onClicked: e => {
					if (e.button === Qt.MiddleButton) { Desk.closeWindow(win_.win.id); return; }
					Desk.close(); Desk.focusWindow(win_.win.id);
				}
				onReleased: { win_.Drag.drop(); win_.settle(); }
				onCanceled: win_.settle()
			}
			MouseArea {
				id: cross
				readonly property real side: Math.min(30, win_.width * 0.5, win_.height * 0.7)
				anchors { right: parent.right; top: parent.top }
				width: side; height: side
				visible: side >= 14 && !drag.drag.active && (drag.containsMouse || containsMouse)
				hoverEnabled: true; cursorShape: Qt.PointingHandCursor
				onClicked: Desk.closeWindow(win_.win.id)
				Rectangle {
					anchors { fill: parent; margins: parent.side * 0.13 }
					radius: width / 2; color: cross.containsMouse ? Theme.red : Theme.alpha(Theme.base, 0.86)
					Symbol {
						anchors.centerIn: parent
						text: "close"
						size: parent.width * 0.68
						color: cross.containsMouse ? Theme.base : Theme.text
					}
				}
			}
		}
	}
	Hints {
		anchors.horizontalCenter: parent.horizontalCenter
		y: root.height - height - Theme.room.edge; room: root.width - 2 * Theme.room.edge
		// With a single workspace there is nothing to choose and nowhere to drag to.
		keys: [...(root.n > 1 ? [[root.rows > 1 ? "← ↑ ↓ →" : "← →", "Choose"]] : []), ["Enter", "Go there"],
			...(root.n > 1 ? [["1 – " + Math.min(9, root.n), "Go to workspace"], ...(Desk.windows.length ? [["Drag", "Move a window"]] : [])] : []),
			["Esc", "Close", () => Desk.close()]]
	}
}
