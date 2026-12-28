import Quickshell
import Quickshell.Wayland
import QtQuick
import qs.parts
import qs.seseragi

// The sliders of deep focus, at the bottom of the screen: the size of the window, and
// the blur and grain of the wallpaper. They rise for a few seconds when deep focus
// begins, then shrink to a short line; the pointer at the bottom edge, or
// Super+Ctrl+Shift+F, brings them back. Super+Ctrl with + or - moves them too. Beside
// them are the buttons of the focus session (Session.qml). Both are drawn as one liquid
// (Pool): the session's part flows out of the dock and back into it.
PanelWindow {
	id: root

	// Not read from the window: its own `screen` changes as it is shown, and `visible` depends
	// on it here: that would be a binding loop when the island starts in deep focus.
	required property ShellScreen place
	screen: place
	readonly property var mine: Desk.on(place)
	readonly property string layout: Desk.ws[mine?.ws]?.layout ?? (Desk.isHere(place) ? Desk.layout : "")
	readonly property bool deep: Focus.on(layout)
	property bool fresh: false
	readonly property bool held: hover.hovered || sliders.some(s => s.pressed)
	readonly property bool shown: deep && (fresh || held || Desk.panel === "adjust" && Desk.isHere(place))
	property var sliders: []

	component Writing: Item {
		property string symbol
		property string name
		property int amount
		property int least: -1
		Symbol { x: 14; height: parent.height; size: 18; text: parent.symbol; color: Theme.text }
		Label { x: 40; width: Math.min(implicitWidth, says.x - x - 6); height: parent.height; text: parent.name; font.weight: Font.Medium }
		Label {
			id: says
			anchors { right: parent.right; rightMargin: 14 }
			height: parent.height
			// An empty bar does not mean a window of nothing.
			text: parent.amount <= parent.least ? "Smallest" : parent.amount + "%"
			font.features: ({ tnum: 1 })
			color: Theme.text
		}
	}

	anchors { bottom: true; left: true; right: true }
	implicitHeight: 140
	exclusionMode: ExclusionMode.Ignore
	WlrLayershell.layer: WlrLayer.Overlay
	WlrLayershell.namespace: "island-focus"
	WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
	color: "transparent"
	visible: deep || rise.value > 0.002
	// Only the dock and the screen edge below it take the pointer; while the dock is away,
	// only the edge.
	mask: Region { item: root.shown ? reach : edge }

	onDeepChanged: if (deep) { fresh = true; tuck.restart(); }
	Timer { id: tuck; interval: 3800; onTriggered: root.fresh = false }

	Spring { id: rise; to: root.shown ? 1 : 0; epsilon: 0.001; feel: root.shown ? Water.drop : Water.calm }

	Item { id: edge; anchors.bottom: parent.bottom; width: parent.width; height: 3 }
	Item { id: reach; x: dock.x; width: sitting.x + sitting.width - x; y: Math.min(dock.y, parent.height - 3); height: parent.height - y }
	Item { anchors.fill: parent; HoverHandler { id: hover } }
	// The slider under the pointer. The sliders have no hover areas themselves: they would take
	// the pointer from `hover` as the dock rises, and the dock would sink again.
	readonly property Item pointed: {
		if (!hover.hovered) return null;
		const x = hover.point.position.x - dock.x - row.x, y = hover.point.position.y - dock.y - row.y;
		return sliders.find(s => x >= s.x && x < s.x + s.width && y >= 0 && y < s.height) ?? null;
	}
	// The session button under the pointer.
	readonly property Item pressing: {
		if (!hover.hovered) return null;
		const x = hover.point.position.x - sitting.x - acts.x, y = hover.point.position.y - sitting.y - acts.y;
		return [hold, skip, end].find(b => b.on && x >= b.x && x < b.x + b.width && y >= -6 && y < b.height + 6) ?? null;
	}
	onPressingChanged: if (pressing) glow.over(pressing, Theme.hover); else glow.off(glow.under)
	// A session of 30 seconds or more needs a second press to stop.
	property bool sure: false
	Timer { id: unsure; interval: 3000; onTriggered: root.sure = false }
	function finish() {
		if (sure || Session.pause || Session.total - Session.left < 30) { sure = false; Session.stop(); }
		else { sure = true; unsure.restart(); }
	}
	onPointedChanged: if (pointed) light.over(pointed, Theme.hover); else light.off(light.under)

	// The short line that stays while the dock is away.
	Rectangle {
		anchors.horizontalCenter: parent.horizontalCenter
		y: parent.height - 9
		width: 54; height: 4; radius: 2
		color: Theme.alpha(Theme.text, 0.35 * Math.max(0, 1 - rise.value * 2))
		visible: root.deep
	}

	component Act: Item {
		id: act
		property string symbol: ""
		property string text: ""
		property bool full: false
		// Its place in the row, and whether it is there: its neighbours make room.
		property int seat: 0
		property bool on: true
		readonly property real wants: inner.implicitWidth + 24
		signal pressed()
		readonly property real radius: Theme.round.inner
		x: acts.start(seat); width: acts.size(seat); height: 34
		visible: there.value > 0.01 && width > 2
		opacity: there.value
		clip: acts.moving
		Spring { id: there; to: act.on ? 1 : 0; feel: act.on ? Water.flow : Water.snap; epsilon: 0.004 }
		Spring { id: filled; to: act.full ? 1 : 0; feel: Water.snap; epsilon: 0.004 }
		readonly property color ink: Theme.mix(Theme.text, Theme.base, filled.value)
		Rectangle {
			parent: glow.plates
			x: act.x; width: act.width; height: act.height; radius: act.radius; visible: act.visible
			opacity: act.opacity
			color: Theme.surface
		}
		Rectangle { visible: filled.value > 0.01; opacity: filled.value; anchors.fill: parent; radius: act.radius; color: Theme.red }
		Row {
			id: inner
			anchors.centerIn: parent; spacing: 7
			opacity: acts.read(act.width, act.wants)
			Symbol { height: 34; text: act.symbol; size: 17; color: act.ink }
			Label { height: 34; text: act.text; font.weight: Font.Medium; color: act.ink }
		}
		// The second click of a double click does nothing.
		MouseArea {
			enabled: act.on
			anchors { fill: parent; topMargin: -6; bottomMargin: -6 }
			cursorShape: Qt.PointingHandCursor
			onClicked: act.pressed()
			onDoubleClicked: { }
		}
	}
	Pool {
		x: Math.floor(dock.x) - 24; width: Math.ceil(sitting.x + sitting.width - dock.x) + 48
		y: Math.floor(Math.max(0, dock.y - 24)); height: Math.max(1, root.height - y)
		visible: rise.value > 0.002; opacity: dock.opacity
		a: Qt.rect(dock.x - x, dock.y - y, dock.width, dock.height); radiusA: Theme.round.panel
		b: Qt.rect(sitting.x - x, sitting.y - y, sitting.width, sitting.height); radiusB: Theme.round.panel
		reach: 24
		color: Theme.alpha(Theme.raised, 0.94); edge: Theme.alpha(Theme.line, 0.6)
	}
	Item {
		id: sitting
		// Beside the dock, not above it: the window is there.
		x: dock.x + dock.width - width + (width + 10) * rise.value
		width: acts.width + 20; height: 48
		y: dock.y + (dock.height - height) / 2
		// Fades in only once it is clear of the dock's text.
		opacity: Math.max(0, Math.min(1, (rise.value - 0.8) / 0.2)); visible: opacity > 0
		Honey { id: glow; anchors.fill: acts }
		Item {
			id: acts
			anchors.centerIn: parent; height: 34
			readonly property int gap: 8
			// Where each ends, including the gap after it. All are one body, so a button that comes
			// or goes moves the others, and the total width follows.
			readonly property var goals: { let sum = 0; return [says, hold, skip, end].map(b => sum += b.on ? b.wants + gap : 0); }
			Body { id: ends; to: acts.goals }
			readonly property bool moving: ends.moving
			function start(i: int): real { return i ? ends.values[i - 1] ?? 0 : 0; }
			function size(i: int): real { return Math.max(0, (ends.values[i] ?? 0) - start(i) - gap); }
			// The opacity of a text: it fades in as the button gets wide enough, from 85% on.
			function read(has: real, wants: real): real { return Math.max(0, Math.min(1, (has / Math.max(1, wants) - 0.85) / 0.1)); }
			width: Math.max(0, start(4) - gap)
			Label {
				id: says
				readonly property bool on: Session.on
				readonly property real wants: implicitWidth
				readonly property string now: (Session.held ? "Paused, " : Session.pause ? "Break, " : "Focus, ")
					+ Math.ceil(Session.left / 60) + " min"
				// Kept while it fades out.
				property string last: ""
				onNowChanged: if (on) last = now
				onOnChanged: if (on) last = now
				Component.onCompleted: last = now
				Spring { id: spoken; to: says.on ? 1 : 0; feel: says.on ? Water.flow : Water.snap; epsilon: 0.004 }
				opacity: spoken.value * acts.read(width, wants); visible: opacity > 0.01; elide: Text.ElideNone; clip: acts.moving
				width: acts.size(0); height: 34; leftPadding: 8; rightPadding: 6; font.features: ({ tnum: 1 })
				text: last
			}
			Act {
				id: hold
				seat: 1
				symbol: Session.on && !Session.held ? "pause" : "play_arrow"
				text: !Session.on ? "Focus for " + Session.work + " min" : Session.held ? "Go on" : "Pause"
				onPressed: Session.toggle()
			}
			Act {
				id: skip
				seat: 2
				on: Session.on
				symbol: Session.pause ? "self_improvement" : "coffee"
				text: Session.pause ? "Back to work" : "Break"
				onPressed: Session.skip()
			}
			Act {
				id: end
				seat: 3
				on: Session.on
				symbol: "stop"
				full: root.sure
				text: root.sure ? "Stop it?" : "Stop"
				onPressed: root.finish()
			}
		}
	}

	// Below a window of the default size, 80%, a tenth of the screen is free. The dock and the
	// gap under it take that tenth less 8 px, and at most 100 px, reached on a screen 1080 high.
	readonly property real below: Math.max(66, Math.min(100, (place ? place.height : 0) / 10 - 8))
	readonly property real rim: Math.round(6 + 8 * (below - 66) / 34)
	Item {
		id: dock
		// In the middle, unless the session needs the room.
		x: Math.max(24, Math.min((parent.width - width) / 2, parent.width - 34 - width - sitting.width))
		width: Math.min(720, parent.width - 58 - sitting.width)
		height: 48 + 2 * root.rim
		y: parent.height - Math.round(root.below) * rise.value
		opacity: Math.min(1, rise.value * 1.6)

		// The highlight of the pointer, above the background of the sliders and below their fill.
		Honey { id: light; anchors.fill: row }
		Row {
			id: row
			anchors.centerIn: parent
			spacing: 14
			Repeater {
				model: [
					["size", "Window size", "aspect_ratio", 0.4, "Size"],
					["blur", "Blur", "blur_on", 0, "Blur"],
					["grain", "Grain", "grain", 0, "Grain"]
				]
				Item {
					id: one
					required property var modelData
					required property int index
					readonly property string setting: modelData[0]
					readonly property real low: modelData[3]
					readonly property real share: (Focus[setting] - low) / (1 - low)
					readonly property bool pressed: area.pressed
					width: (dock.width - 48 - 28) / 3
					height: 48
					Component.onCompleted: root.sliders = root.sliders.concat([one])

					readonly property real radius: 11
					Rectangle {
						parent: light.plates
						x: one.x; width: one.width; height: one.height; radius: one.radius
						color: Theme.surface
					}
					Item {
						anchors.fill: parent
						// Pale enough that the text on it stays readable wherever the fill ends.
						Rectangle {
							height: parent.height; radius: one.radius
							width: Math.max(height, parent.width * Math.max(0, Math.min(1, level.value)))
							color: Theme.mix(Theme.surface, Theme.accent, area.pressed ? 0.46 : 0.36)
							Spring { id: level; enabled: !area.pressed; to: one.share; epsilon: 0.001; feel: Water.snap }
						}
						Writing {
							width: one.width; height: one.height
							symbol: one.modelData[2]
							// On a screen on its side there is only room for one word.
							name: one.modelData[one.width < 176 ? 4 : 1]
							amount: Math.round(Focus[one.setting] * 100)
							least: one.low ? Math.round(one.low * 100) : -1
						}
					}
					MouseArea {
						id: area
						anchors.fill: parent
						cursorShape: Qt.PointingHandCursor
						function slide(x) {
							const share = Math.max(0, Math.min(1, x / width));
							level.from(share);
							Focus.adjust(one.setting, Math.round((one.low + (1 - one.low) * share) * 100));
						}
						onPressed: e => slide(e.x)
						onPositionChanged: e => { if (pressed) slide(e.x); }
						onWheel: e => {
							if (e.angleDelta.y)
								Focus.adjust(
									one.setting,
									Math.max(
										one.low * 100, Math.min(100, Math.round(Focus[one.setting] * 100) + 5 * Math.sign(e.angleDelta.y))
									)
								);
						}
					}
				}
			}
		}
	}
}
