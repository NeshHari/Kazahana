import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi

// The desktops, each with its face (DesktopFace.qml). Enter moves there, with
// the windows; on the one that is here it says so, and stays. Space shows one live over
// this one, with everything on it still running. Where there is only one, it says how to add another.
Item {
	id: root
	readonly property Item wants: keys
	// The card the keys stand on.
	readonly property Item chosen: each.count > at ? each.itemAt(at) : null
	property int at: Math.max(0, all.findIndex(d => d.name === Desk.kind))
	readonly property var there: Desk.installed
	readonly property bool hosts: !Desk.live
	readonly property var all: Desk.shown
	readonly property real cardWidth: 226
	readonly property real cardHeight: 208
	readonly property real cardTop: Theme.room.edge + 34
	function start(i: int): real { return Theme.room.edge + i * (cardWidth + Theme.room.gap); }
	readonly property bool alone: all.length < 2
	// "./setup.sh with niri" puts it on the list first and installs it then.
	Component.onCompleted: Desk.count()
	implicitWidth: start(all.length) - Theme.room.gap + Theme.room.edge + (alone ? adds.width + Theme.room.edge : 0)
	implicitHeight: cardTop + cardHeight + 12 + Math.max(20, hints.implicitHeight) + Theme.room.edge

	// It is starting: the card stands like this in the picture that lies over everything until it is there.
	readonly property bool leaves: Desk.leaves !== ""
	onLeavesChanged: if (leaves) at = Math.max(0, all.findIndex(d => d.name === Desk.leaves))
	Timer { running: root.leaves; interval: Water.reduced ? 60 : 180 / Math.max(0.05, Water.speed); onTriggered: Desk.signed = true }

	function can(i: int): bool { return there.includes(all[i].name) && all[i].name !== Desk.kind; }
	function shows(i: int): bool { return can(i) && hosts && (all[i].name !== "xmonad" || Desk.kind === "niri"); }
	function here(i: int): bool { return all[i].name === Desk.kind; }
	// Until watari has said what there is, all of them may be.
	function lacks(i: int): bool { return !here(i) && there.length > 0 && !there.includes(all[i].name); }
	function move(i: int) {
		if (leaves) return;
		at = i;
		if (can(i)) { Desk.leaves = all[i].name; Desk.change(["watari", "to", all[i].name]); }
		else if (here(i)) Desk.close();
		else if (lacks(i)) Sounds.play("no");
	}
	function live(i: int) {
		if (leaves) return;
		at = i;
		if (Desk.live) Desk.run(["watari", "show", "back"]);
		else if (shows(i)) Desk.run(["watari", "show", all[i].name]);
	}

	Item {
		id: keys
		focus: true
		Keys.onPressed: e => {
			e.accepted = true;
			if (root.leaves) return;
			if (e.key === Qt.Key_Left || e.key === Qt.Key_Backtab || e.key === Qt.Key_H)
				root.at = (root.at + root.all.length - 1) % root.all.length;
			else if (e.key === Qt.Key_Right || e.key === Qt.Key_Tab || e.key === Qt.Key_L) root.at = (root.at + 1) % root.all.length;
			else if (e.key >= Qt.Key_1 && e.key < Qt.Key_1 + Math.min(9, root.all.length)) root.at = e.key - Qt.Key_1;
			else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) root.move(root.at);
			else if (e.key === Qt.Key_Space) root.live(root.at);
			else if (e.key === Qt.Key_Escape) Desk.close();
			else e.accepted = false;
		}
	}

	Title { x: Theme.room.edge + 14; y: Theme.room.edge - 4; height: 28; size: Theme.type.title; text: root.alone ? "The only desktop here" : "Choose a desktop" }
	Label {
		id: adds
		visible: root.alone
		x: root.start(1); y: root.cardTop + 14; width: 290
		wrapMode: Text.WordWrap; elide: Text.ElideNone
		text: "niri and Hyprland can join it, and your windows then move from one to the other. In the folder you installed from:\n\n./setup.sh with niri\n./setup.sh with hyprland"
		color: Theme.soft
	}
	Resting { id: pointer }
	Honey { under: each.count > root.at ? each.itemAt(root.at) : null; colour: Theme.picked; radius: Theme.round.card }
	Repeater {
		id: each
		model: root.all
		MouseArea {
			id: card
			required property var modelData
			required property int index
			readonly property bool on: root.at === index
			readonly property bool here: modelData.name === Desk.kind
			readonly property bool missing: root.lacks(index)
			readonly property bool starts: Desk.leaves === modelData.name
			x: root.start(index); y: root.cardTop; width: root.cardWidth; height: root.cardHeight
			opacity: shown.value
			Spring { id: shown; to: root.leaves && !card.starts ? 0.32 : card.missing ? 0.5 : 1; feel: root.leaves ? Water.snap : Water.still; epsilon: 0.004 }
			hoverEnabled: true
			acceptedButtons: Qt.LeftButton | Qt.RightButton
			cursorShape: root.can(index) || here ? Qt.PointingHandCursor : Qt.ArrowCursor
			onPositionChanged: e => { if (pointer.moved(card, e) && !root.leaves) root.at = index; }
			onClicked: e => e.button === Qt.RightButton ? root.live(index) : root.move(index)
			DesktopFace {
				x: 10; y: 10; width: parent.width - 20; height: 122
				name: card.modelData.name
				tone: Theme.hue(card.modelData.hue)
				on: card.on
			}
			Title {
				x: 14; y: 142; height: 28
				width: parent.width - 28 - (where.visible ? where.width + 8 : 0)
				size: Theme.type.title
				text: card.starts ? "Starting " + card.modelData.title + "…" : card.modelData.title
				color: Theme.text
				// The longest of them, "Starting Hyprland…", is a little wider than the card.
				fontSizeMode: Text.HorizontalFit; minimumPixelSize: Theme.type.head
			}
			Rectangle {
				id: where
				visible: card.here
				anchors { right: parent.right; rightMargin: 12 }
				y: 146; width: said.implicitWidth + 16; height: 22; radius: 11; color: ground.value
				// On the chosen card, tint on tint would leave the word too weak.
				Tint { id: ground; to: card.on ? Theme.surface : Theme.quiet }
				Label {
					id: said; anchors.centerIn: parent
					text: "Here"
					font { pixelSize: Theme.type.small; weight: Font.Medium }
					color: Theme.mark
				}
			}
			// What Space does, for the pointer: on the picture, where the name leaves no room.
			Press {
				id: button
				aloud: "Show it live"
				// It wells up once watari has said that there is something to show.
				enabled: root.shows(card.index) && !card.missing && !root.leaves
				Spring { id: comes; to: button.enabled ? 1 : 0; epsilon: 0.004 }
				visible: comes.value > 0; opacity: Math.max(0, Math.min(1, comes.value))
				transform: Scale { origin { x: button.width / 2; y: button.height / 2 } xScale: 0.7 + 0.3 * comes.value; yScale: xScale }
				anchors { right: parent.right; rightMargin: 16 }
				y: 98; width: glance.implicitWidth + 20; height: 28; rest: Theme.surface
				border { width: 1; color: Theme.alpha(Theme.text, Theme.lightTheme ? 0.14 : 0.12) }
				onPressed: e => { if (e.button === Qt.LeftButton) root.live(card.index); }
				Label {
					id: glance; anchors.centerIn: parent
					text: "Show it live"
					font { pixelSize: Theme.type.small; weight: Font.Medium }
					color: Theme.soft
				}
			}
			Label {
				x: 14; y: 172; height: 20; width: parent.width - 28
				visible: !card.starts
				text: card.missing ? "Not installed" : card.modelData.about
				color: Theme.soft
			}
			Loader {
				active: card.starts
				x: 14; y: 180; width: parent.width - 28; height: 6
				sourceComponent: Meter {
					id: way
					stuff: "stream"; colour: Theme.accent
					Component.onCompleted: Qt.callLater(() => way.value = 0.4)
				}
			}
		}
	}
	Label {
		visible: root.leaves
		anchors.horizontalCenter: parent.horizontalCenter
		y: hints.y; height: 20
		text: "Your windows come along"
		color: Theme.soft
	}
	Hints {
		id: hints
		opacity: root.leaves ? 0 : 1
		anchors.horizontalCenter: parent.horizontalCenter
		y: root.cardTop + root.cardHeight + 12
		room: root.width - 2 * Theme.room.edge
		keys: [
			...(root.all.length > 1 ? [["← →", "Choose"]] : []),
			...(
				root.can(root.at) ? [["Enter", "Move there with the windows", () => root.move(root.at)]]
				: root.here(root.at) ? [["Enter", "Stay here", () => root.move(root.at)]] : []
			),
			...(
				Desk.live ? [["Space", "Back to the desktop around this one", () => root.live(root.at)]]
				: root.shows(root.at) ? [["Space", "Show it live", () => root.live(root.at)]] : []
			),
			["Esc", "Close", () => Desk.close()]]
	}
}
