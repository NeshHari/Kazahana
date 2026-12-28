import QtQuick
import qs
import qs.parts
import qs.seseragi

// Deep focus: how large the window in the middle is, and how blurred and grainy the wallpaper
// behind it. The desktop follows at once. Each can be reset, and the reset undone.
Item {
	id: root
	readonly property real wide: 368
	implicitWidth: wide + 2 * side
	readonly property real side: Theme.room.edge + 14
	implicitHeight: 296 + hints.height
	readonly property Item wants: root
	// The selected row.
	readonly property Item chosen: rows.count > selected ? rows.itemAt(selected).seat : null
	property int selected: 0
	readonly property var options: [
		// The lowest value and the default (Focus.qml).
		["size", "Window size", "aspect_ratio", 40, 80],
		["blur", "Blur", "blur_on", 0, 60],
		["grain", "Grain", "grain", 0, 30]
	]
	// The values before a reset, until the slider moves again.
	property var was: ({})
	readonly property bool moved: options.some(o => Math.round(Focus[o[0]] * 100) !== o[4])
	readonly property bool all: !moved && Object.keys(was).length > 0
	// Whether Backspace would undo the reset of the selected row.
	readonly property bool one: Math.round(Focus[options[selected][0]] * 100) === options[selected][4]
		&& was[options[selected][0]] !== undefined
	function resetAll() {
		const back = all;
		for (let i = 0; i < rows.count; i++) {
			const r = rows.itemAt(i);
			if (back ? was[r.setting] !== undefined : r.percent !== r.usual) r.reset();
		}
	}

	Keys.onPressed: e => {
		const row = rows.itemAt(selected);
		const step = e.modifiers & Qt.ShiftModifier ? 1 : 5;
		switch (e.key) {
		case Qt.Key_Escape: Desk.close(); break;
		case Qt.Key_Up: case Qt.Key_K: selected = (selected + 2) % 3; break;
		case Qt.Key_Down: case Qt.Key_J: selected = (selected + 1) % 3; break;
		case Qt.Key_Left: case Qt.Key_H: row.set(row.percent - step); break;
		case Qt.Key_Right: case Qt.Key_L: row.set(row.percent + step); break;
		case Qt.Key_Home: row.set(row.low); break;
		case Qt.Key_End: row.set(100); break;
		case Qt.Key_Backspace: if (e.modifiers & Qt.ControlModifier) resetAll(); else row.reset(); break;
		default: return;
		}
		e.accepted = true;
	}

	Title { x: root.side; y: 14; height: 28; size: Theme.type.title; text: "Deep focus" }
	Honey { under: rows.count > root.selected ? rows.itemAt(root.selected).seat : null; colour: Theme.picked; radius: Theme.round.card }
	Repeater {
		id: rows
		model: root.options
		Item {
			id: row
			required property int index
			required property var modelData
			readonly property string setting: modelData[0]
			readonly property int low: modelData[3]
			readonly property int percent: Math.round(Focus[setting] * 100)
			readonly property bool chosen: root.selected === index
			readonly property int usual: modelData[4]
			function keep(n) {
				const all = Object.assign({}, root.was);
				if (n === undefined) delete all[setting];
				else all[setting] = n;
				root.was = all;
			}
			function set(n) { keep(undefined); Focus.adjust(setting, Math.max(low, Math.min(100, Math.round(n)))); }
			function reset() {
				const back = root.was[setting];
				if (percent !== usual) { keep(percent); Focus.adjust(setting, usual); }
				else if (back !== undefined) { keep(undefined); Focus.adjust(setting, back); }
			}
			x: root.side; y: 54 + 72 * index; width: root.wide; height: 64
			MouseArea { anchors.fill: parent; onClicked: root.selected = row.index }
			Label { height: 20; text: row.modelData[1]; font.weight: Font.Medium; color: Theme.text }
			Press {
				readonly property bool back: row.percent === row.usual
				id: button
				aloud: last
				enabled: !back || root.was[row.setting] !== undefined
				// Keeps its text while it fades out.
				readonly property string now: !enabled ? "" : back ? "Back to " + root.was[row.setting] + "%"
					: "Reset to " + row.usual + "%"
				property string last: ""
				onNowChanged: if (now) last = now
				Component.onCompleted: last = now
				Spring { id: comes; to: button.enabled ? 1 : 0; epsilon: 0.004 }
				visible: comes.value > 0; opacity: Math.max(0, Math.min(1, comes.value))
				transform: Scale { origin { x: button.width; y: button.height / 2 } xScale: 0.7 + 0.3 * comes.value; yScale: xScale }
				anchors.right: parent.right
				width: undo.implicitWidth + 16; height: 22; radius: Theme.round.inner
				onPressed: e => { if (e.button === Qt.LeftButton) { root.selected = row.index; row.reset(); } }
				Label { id: undo; anchors.centerIn: parent; text: button.last; color: Theme.soft; font.pixelSize: Theme.type.small }
			}
			// What the highlight covers: the whole row, with some room round it.
			readonly property Item seat: Item { parent: row; x: -10; y: -5; width: row.width + 20; height: row.height + 9 }
			Slide {
				y: 24; width: parent.width; height: 38
				aloud: row.modelData[1]; symbol: row.modelData[2]; said: row.low && row.percent <= row.low ? "Smallest" : row.percent + "%"
				value: (row.percent - row.low) / (100 - row.low)
				onMoved: v => { root.selected = row.index; row.set(row.low + (100 - row.low) * v); }
				onTapped: root.selected = row.index
			}
		}
	}
	Hints {
		id: hints
		visible: !Focus.error; anchors.horizontalCenter: parent.horizontalCenter; y: root.height - height - Theme.room.edge; room: root.wide
		keys: [
			["↑ ↓", "Choose"], ["← →", "Adjust"], ["Shift", "Fine"], ["Backspace", root.one ? "Undo" : "Reset"],
			["Ctrl Backspace", root.all ? "Undo all" : "Reset all", root.resetAll], ["Esc", "Close", () => Desk.close()]
		]
	}
	Label {
		visible: !!Focus.error; anchors.horizontalCenter: parent.horizontalCenter
		y: root.height - 20 - Theme.room.edge; height: 20
		text: Focus.error
		color: Theme.red
	}
}
