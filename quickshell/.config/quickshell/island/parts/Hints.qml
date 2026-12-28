import QtQuick
import qs

// What the keys do here, along the bottom of a panel: each key as a small cap, and a word or two.
// A hint that has a function can be clicked as well, cap and words together. What does not fit
// goes on the next line, and each line is centred. The lines are about as long as each other,
// so that no hint stands alone below the rest.
// A fourth value, true, says that every click counts, also the second of a double click.
//   Hints { keys: [["↑ ↓", "Choose"], ["Enter", "Open"], ["Esc", "Close", () => Desk.close()]] }
Item {
	id: root
	property var keys: []
	// Written with the next picture, once: what they go by often changes several times in a step, and that step has more
	// to do than any other.
	property var told: []
	property bool due: false
	function tell() { due = false; told = keys; }
	onKeysChanged: if (made) due = true
	FrameAnimation { running: root.due; onTriggered: root.tell() }
	// The widest it may be.
	property real room: 600
	// As wide as its longest line, so that it can be centred.
	readonly property real whole: { let w = -16; for (const c of children) if (c.cap !== undefined) w += c.width + 16; return w; }
	width: Math.min(room, Math.max(1, whole))
	implicitHeight: Math.max(0, high * 26 - 6)
	// How many lines there are, counted once all the hints have their new words: in the middle of a change some still
	// have the old ones, and a line more for that moment would set the whole panel swinging.
	property int high: 0
	property bool made: false
	function count() { high = lines.length; }
	readonly property int counted: lines.length
	onCountedChanged: if (made) Qt.callLater(count); else count()
	Component.onCompleted: { tell(); count(); made = true; }
	height: implicitHeight
	// For each line: its first hint, where each hint begins, and how wide the line is.
	readonly property var lines: {
		const all = laid(width);
		if (all.length < 2) return all;
		let low = 0, high = width;
		while (high - low > 4) {
			const mid = (low + high) / 2;
			if (laid(mid).length > all.length) low = mid; else high = mid;
		}
		return laid(high);
	}
	function laid(most: real): var {
		const all = [];
		let i = -1;
		for (const c of children) {
			if (c.cap === undefined) continue;
			i++;
			const w = c.width, last = all[all.length - 1];
			if (last && last.wide + 16 + w <= most + 0.5) { last.wide += 16 + w; last.at.push(last.wide - w); }
			else all.push({ first: i, at: [0], wide: w });
		}
		return all;
	}
	Repeater {
		// Only the count, so that a hint being pressed stays while its words change.
		model: root.told.length
		Item {
			id: hint
			required property int index
			readonly property bool cap: true
			readonly property var said: root.told[index] ?? ["", ""]
			readonly property bool does: typeof said[2] === "function"
			readonly property int nth: root.lines.filter(l => l.first <= index).length - 1
			readonly property var among: root.lines[nth] ?? null
			x: among ? Math.round((root.width - among.wide) / 2) + (among.at[index - among.first] ?? 0) : 0; y: Math.max(0, nth) * 26
			width: line.width; height: 20
			Loader {
				id: way
				active: hint.does
				// Reaches half way to its neighbours.
				anchors { fill: parent; leftMargin: -8; rightMargin: -8; topMargin: -4; bottomMargin: -4 }
				sourceComponent: Press {
					aloud: hint.said[1]
					radius: Theme.round.inner
					onPressed: e => { if (e.button === Qt.LeftButton) hint.said[2](); }
					// Half a double click never counts as the second press that ends something. What may follow quickly says so.
					area.onDoubleClicked: if (hint.said[3]) hint.said[2]()
				}
			}
			Row {
				id: line
				spacing: 7
				Rectangle {
					anchors.verticalCenter: parent.verticalCenter
					width: Math.max(20, key.implicitWidth + 12); height: 20; radius: 6
					color: Theme.raised
					border { width: 1; color: Theme.alpha(Theme.text, 0.2) }
					Label { id: key; anchors.centerIn: parent; text: hint.said[0]; font.pixelSize: Theme.type.note; color: Theme.soft }
				}
				Label {
					height: 20
					text: hint.said[1]
					font.pixelSize: Theme.type.small
					color: way.item?.answers ? Theme.text : Theme.soft
				}
			}
		}
	}
}
