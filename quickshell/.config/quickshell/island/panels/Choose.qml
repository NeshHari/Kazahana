import Quickshell.Io
import QtQuick
import qs
import qs.parts
import qs.seseragi
import qs.seseragi.effects
import "../find.mjs" as Find

// A question xmonad asks (Custom/MyAsk.hs): a name to type, something to choose, or both. The
// answer goes back as "_ASKED 3 row 0 2" or "_ASKED 3 words 0 some words", with 1 instead of 0
// when Shift was held.
Item {
	id: root
	readonly property Item wants: field
	// The selected row.
	readonly property Item chosen: lone ? null : list.currentItem
	property var asked: ({ id: 0, title: "", symbol: "", hint: "", free: false, fresh: "", rows: [], help: [] })
	readonly property string typed: field.text.trim()
	readonly property bool lone: !asked.rows.length
	// What fits, best first; with nothing typed, in the order xmonad sent them. Text that matches no
	// name is a separate row at the end.
	readonly property var rows: {
		const all = asked.rows.map((r, i) => ({ name: r.name, about: r.about, symbol: r.symbol, at: i, score: Find.fit(r.name, typed) }));
		const some = typed ? Find.best(all, 60) : all.slice(0, 300);
		if (typed && asked.free && !lone && !all.some(r => r.name.toLowerCase() === typed.toLowerCase()))
			some.push({ name: typed, about: asked.fresh, symbol: "add", at: -1 });
		return some;
	}
	readonly property int most: 7
	readonly property real listed: lone ? 0 : rows.length ? Math.min(rows.length, most) * 48 + 8 : 48
	implicitWidth: 560
	implicitHeight: 48 + 40 + 12 + listed + (lone ? 4 : 8) + hints.height + 16

	function answer(row, shifted: bool) {
		const on = shifted ? 1 : 0;
		if (lone && !typed) return;
		if (!lone && !row) return;
		const said = lone || row.at < 0 ? "words " + on + " " + typed : "row " + on + " " + row.at;
		Desk.close();
		Desk.send("_ASKED " + asked.id + " " + said);
	}

	Watched {
		path: Desk.runtime + "/xmonad/_ASK"
		onLoaded: {
			let next = null;
			try { next = JSON.parse(text()); } catch (e) { return; }
			root.asked = next;
			field.text = "";
			list.currentIndex = 0;
		}
	}

	Row {
		x: 18; y: 14; height: 24; spacing: 10
		Symbol { height: 24; size: 20; text: root.asked.symbol; color: Theme.soft }
		Title { height: 24; width: Math.min(implicitWidth, root.width - 66); text: root.asked.title }
	}
	// parts/Field would do, but it keeps Escape and Shift+Enter to itself.
	Rectangle {
		x: 18; y: 48; width: root.width - 36; height: 40
		radius: Theme.round.inner
		color: Theme.surface
		Rim { anchors.fill: parent; radius: parent.radius; color: Theme.accent; end: Theme.companion }
		Label {
			x: 14; width: parent.width - 28; height: parent.height
			visible: !field.text && !field.preeditText
			text: root.asked.hint
			color: Theme.faint
			font.pixelSize: Theme.type.lead
		}
		TextInput {
			id: field
			x: 14; width: parent.width - 28; height: parent.height
			verticalAlignment: TextInput.AlignVCenter; clip: true; maximumLength: 400
			color: Theme.text; selectionColor: Theme.accent; selectedTextColor: Theme.overAccent
			font {
				family: Theme.font
				pixelSize: Theme.type.lead
				weight: Theme.fontWeight
				variableAxes: Theme.fontAxes
				letterSpacing: Theme.fontSpacing
			}
			Keys.onPressed: e => {
				const ctrl = e.modifiers & Qt.ControlModifier;
				e.accepted = true;
				if (e.key === Qt.Key_Escape) Desk.close();
				else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) {
					if (!e.isAutoRepeat) root.answer(root.rows[list.currentIndex], !!(e.modifiers & Qt.ShiftModifier));
				}
				else if (e.key === Qt.Key_Down || e.key === Qt.Key_Tab || ctrl && (e.key === Qt.Key_N || e.key === Qt.Key_J)) list.move(1);
				else if (e.key === Qt.Key_Up || e.key === Qt.Key_Backtab || ctrl && (e.key === Qt.Key_P || e.key === Qt.Key_K))
					list.move(-1);
				else if (e.key === Qt.Key_PageDown) list.move(root.most);
				else if (e.key === Qt.Key_PageUp) list.move(-root.most);
				else e.accepted = false;
			}
		}
	}
	Label {
		id: nothing
		// Fades in, and goes at once when a row fits.
		visible: !root.lone && !root.rows.length
		opacity: dawn.value
		Spring { id: dawn; to: nothing.visible ? 1 : 0; feel: Water.still; epsilon: 0.004 }
		x: 18; y: 100; width: root.width - 36; height: 48
		horizontalAlignment: Text.AlignHCenter
		text: "Nothing found"; color: Theme.soft
	}
	Resting { id: pointer }
	ListView {
		id: list
		x: 10; y: 100; width: root.width - 20; height: root.lone ? 0 : root.listed
		visible: !root.lone && count > 0
		clip: true
		model: root.rows
		boundsBehavior: Flickable.DragAndOvershootBounds
		Honey { z: -1; under: list.currentItem; colour: Theme.picked; radius: Theme.round.card }
		onModelChanged: currentIndex = 0
		// What the pointer selects is in view already, so the list does not scroll.
		property bool pointed: false
		onCurrentIndexChanged: if (!pointed) positionViewAtIndex(currentIndex, ListView.Contain)
		function move(by: int) {
			if (count)
				currentIndex = Math.abs(by) === 1 ? (currentIndex + by + count) % count
					: Math.max(0, Math.min(count - 1, currentIndex + by));
		}
		delegate: MouseArea {
			id: row
			required property var modelData
			required property int index
			readonly property bool on: ListView.isCurrentItem
			width: ListView.view.width; height: 48
			hoverEnabled: true
			cursorShape: Qt.PointingHandCursor
			// A right click is the other answer, where there are two.
			acceptedButtons: root.asked.help.some(h => h[0].startsWith("Shift")) ? Qt.LeftButton | Qt.RightButton : Qt.LeftButton
			onPositionChanged: e => { if (pointer.moved(row, e)) { list.pointed = true; list.currentIndex = index; list.pointed = false; } }
			onClicked: e => root.answer(modelData, e.button === Qt.RightButton || !!(e.modifiers & Qt.ShiftModifier))
			Symbol {
				id: sign; x: 14; height: parent.height
				size: 20
				visible: text !== ""
				text: row.modelData.symbol
				color: row.on ? Theme.mark : Theme.soft
			}
			Label {
				x: sign.visible ? 48 : 16; height: parent.height
				width: parent.width - x - 16 - (about.text ? about.width + 14 : 0)
				text: row.modelData.name
				font { pixelSize: Theme.type.lead; weight: Font.Medium }
			}
			Label {
				id: about
				anchors { right: parent.right; rightMargin: 16 }
				height: parent.height; width: Math.min(implicitWidth, 230)
				text: row.modelData.about
				color: row.on ? Theme.soft : Theme.faint
			}
		}
	}
	Hints {
		id: hints
		anchors.horizontalCenter: parent.horizontalCenter
		y: root.implicitHeight - height - 14
		room: root.width - 36
		// With only a name to type there is no row to click, so the Enter hint can be clicked.
		keys: [
			...root.asked.help.map(
				h => h[0] === "Enter" && root.lone ? [h[0], h[1], () => root.answer(null, false)]
				: h[0].startsWith("Shift") && !root.lone ? [h[0] + ", right click", h[1]] : h
			),
			["Esc", "Close", () => Desk.close()]
		]
	}
}
