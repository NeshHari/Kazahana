import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "kinds.mjs" as Kinds

// The launcher before anything is typed: the programs used most, the open windows, the last
// copies, and the widgets. The arrows and the pointer reach all four. Each part has its own
// highlight: it slides between neighbours, and between parts it fades out and in.
Item {
	id: root
	// Rows as the launcher has them: { id, name, about, icon …, run or stay }. A program may
	// have `more`, rows for its other actions; right click, its dots or ask() show them in place
	// of the programs. A window has `close`.
	property var programs: []
	property var wins: []
	property var copies: []
	property var widgets: []
	// How each part comes in, 0 to 1.
	property var came: [1, 1, 1, 1]
	property int at: 0
	// What `at` stands on, to find it again when a closed window or late copies move the rows.
	property string held: ""
	onAtChanged: held = at > 0 ? Kinds.same(spots[at]?.row) : ""
	onSpotsChanged: { at = Kinds.kept(spots, at, held); held = at > 0 ? Kinds.same(spots[at]?.row) : ""; }
	signal chosen()
	signal every()
	// Shown now, so changes are animated.
	property bool live: false
	property var asked: null
	readonly property var tops: (asked?.more ?? programs).slice(0, 6)
	function ask(i: int): bool {
		if (asked || !programs[i]?.more?.length || i > 5) return false;
		asked = programs[i]; at = 0;
		part(i);
		return true;
	}
	function back() {
		const i = programs.findIndex(p => p.name === asked?.name), had = asked !== null;
		asked = null;
		at = Math.max(0, i);
		if (had) part(at);
	}
	// The tile the others spread out from, both ways.
	property int source: 0
	Spring { id: spread; to: 1; feel: Water.flow; epsilon: 0.002 }
	function part(i: int) { source = i; if (live) spread.from(0); }
	onVisibleChanged: if (!visible) asked = null
	Resting { id: pointer }

	readonly property int tileW: Math.floor(width / 6)
	readonly property int half: Math.floor((width - Theme.room.gap) / 2)
	readonly property int tilesY: 28
	readonly property int cardsY: 146
	readonly property int widgetsY: 314
	height: widgetsY + 76

	// Every place, in Tab order.
	readonly property var spots: [
		...tops.map((row, i) => ({ row, x: i * tileW, y: tilesY, w: tileW, h: 104 })),
		...wins.slice(0, 3).map((row, i) => ({ row, x: 6, y: cardsY + 38 + i * 38, w: half - 12, h: 38 })),
		...copies.slice(0, 3).map((row, i) => ({ row, x: half + Theme.room.gap + 6, y: cardsY + 38 + i * 38, w: half - 12, h: 38 })),
		...widgets.map((row, i) => ({ row, x: i * width / widgets.length + 2, y: widgetsY + 30, w: width / widgets.length - 4, h: 44 }))
	]
	readonly property var spot: spots[Math.min(at, spots.length - 1)] ?? null
	readonly property var row: spot?.row ?? null
	// The item of the chosen spot.
	readonly property Item stands: top.under ?? win.under ?? copy.under ?? tool.under
	readonly property int firstWidget: spots.length - widgets.length
	function step(by: int) { if (spots.length) at = (at + by + spots.length) % spots.length; }
	function go(dx: int, dy: int) { at = Kinds.toward(spots, at, dx, dy); }

	// Where each part begins among the spots.
	readonly property int firstWin: tops.length
	readonly property int firstCopy: firstWin + Math.min(3, wins.length)
	component Part: Item {
		property int part: 0
		readonly property real here: root.came[part] ?? 1
		width: root.width
		opacity: here
		transform: Translate { y: (1 - here) * 16 }
	}
	// The highlight of one part, there only while the chosen spot is in it.
	component Under: Honey {
		property Repeater of
		property int before: 0
		readonly property int nth: Math.min(root.at, root.spots.length - 1) - before
		// From a row's number to its delegate's, which differ while closed rows are on their way out.
		property var berth: n => n
		under: visible && nth >= 0 && nth < of.count ? of.itemAt(berth(nth)) : null
		colour: Theme.picked; hero: true; radius: Theme.round.inner
	}
	component Over: MouseArea {
		id: over
		property int place: 0
		anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
		onPositionChanged: e => { if (pointer.moved(over, e)) root.at = place; }
	}

	Part {
		part: 0
		Title { x: 6; height: 24; text: root.asked?.name ?? (root.programs.some(p => p.known) ? "Often used" : "Programs") }
		Press {
			anchors.right: parent.right
			aloud: root.asked ? "Back" : "All programs"
			width: all.implicitWidth + 18; height: 24; radius: Theme.round.inner
			area.anchors.topMargin: -3; area.anchors.bottomMargin: -3
			onPressed: e => { if (e.button === Qt.LeftButton) { if (root.asked) root.back(); else root.every(); } }
			Row {
				id: all
				anchors.centerIn: parent; spacing: 7
				Label { height: 24; text: root.asked ? "Back" : "All programs"; color: Theme.soft; font.pixelSize: Theme.type.small }
				KeyCap { anchors.verticalCenter: parent.verticalCenter; text: root.asked ? "Esc" : "PgDn"; ink: Theme.soft }
			}
		}
		Under { id: top; of: tiles }
		Repeater {
			id: tiles
			model: root.firstWin
			Item {
				id: tile
				required property int index
				readonly property var row: root.tops[index] ?? null
				readonly property bool on: root.at === index
				x: (root.source + (index - root.source) * spread.value) * root.tileW
				opacity: Math.min(1, 2 * spread.value); y: root.tilesY; width: root.tileW
				height: 104
				Token {
					anchors.horizontalCenter: parent.horizontalCenter; y: 14
					width: 48; height: 48; row: tile.row
					scale: lift.value
					readonly property real drawnAt: lift.to
					Spring { id: lift; to: tile.on ? 1.08 : 1; feel: Water.drop; epsilon: 0.003 }
				}
				// The names appear once the tiles are far enough apart. A long one gets two lines.
				TextMetrics { id: once; font: called.font; text: called.text }
				Label {
					opacity: Math.max(0, Math.min(1, spread.value * 5 - 4)); id: called
					readonly property bool longer: once.advanceWidth > width
					x: 6; y: longer ? 66 : 72; width: parent.width - 12; height: longer ? 37 : 20
					wrapMode: longer ? Text.Wrap : Text.NoWrap
					maximumLineCount: longer ? 2 : 1
					lineHeight: longer ? 0.86 : 1
					horizontalAlignment: Text.AlignHCenter
					text: tile.row?.name ?? ""
					font.weight: tile.on ? Font.Medium : Font.Normal
				}
				Over {
					id: whole
					place: tile.index
					acceptedButtons: tile.row?.more ? Qt.LeftButton | Qt.RightButton : Qt.LeftButton
					onClicked: e => { root.at = place; if (e.button === Qt.RightButton) root.ask(place); else root.chosen(); }
				}
				Press {
					x: parent.width - 32; y: 6; width: 26; height: 26; radius: Theme.round.inner
					area.anchors.margins: -2
					visible: !!tile.row?.more && (whole.containsMouse || area.containsMouse)
					aloud: "More"
					onPressed: e => { if (e.button === Qt.LeftButton) root.ask(tile.index); }
					Symbol { anchors.centerIn: parent; text: "more_horiz"; size: 18; color: Theme.soft }
				}
			}
		}
	}

	component Short: Item {
		id: short
		property int index: 0
		property var row: null
		property int before: 0
		readonly property bool on: root.at === before + index
		width: root.half - 12; height: 38
		Token { x: 8; anchors.verticalCenter: parent.verticalCenter; width: 24; height: 24; row: short.row }
		Label { x: 42; height: parent.height; width: parent.width - 52 - (end.text ? end.width + 10 : 0); text: short.row?.name ?? "" }
		Label {
			id: end
			anchors { right: parent.right; rightMargin: 10 }
			height: parent.height; width: Math.min(implicitWidth, 110)
			text: short.row?.end ?? ""
			visible: !shut.visible
			color: Theme.soft
			font.pixelSize: Theme.type.small
		}
		Over {
			id: all_
			place: short.before + short.index
			acceptedButtons: short.row?.close ? Qt.LeftButton | Qt.MiddleButton : Qt.LeftButton
			onClicked: e => { root.at = place; if (e.button === Qt.MiddleButton) short.row.close(); else root.chosen(); }
		}
		Press {
			id: shut
			anchors { right: parent.right; rightMargin: 5; verticalCenter: parent.verticalCenter }
			width: 28; height: 28; radius: Theme.round.inner
			visible: !!short.row?.close && (all_.containsMouse || area.containsMouse)
			aloud: "Close it"
			onPressed: e => { if (e.button === Qt.LeftButton) short.row.close(); }
			Symbol { anchors.centerIn: parent; text: "close"; size: 17; color: shut.area.containsMouse ? Theme.text : Theme.soft }
		}
	}
	component Missing: Label {
		id: missing
		property bool there: false
		visible: opacity > 0; opacity: Math.max(0, seen.value * 2 - 1)
		readonly property Spring seen: Spring { to: missing.there ? 1 : 0; feel: Water.calm; epsilon: 0.004 }
		x: 16; y: 38; width: root.half - 32; height: 104
		horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; color: Theme.soft
	}
	Part {
		part: 1; y: root.cardsY; width: root.half
		Card { width: parent.width; height: 158; title: "Windows"; symbol: "select_window" }
		Under { id: win; of: opened; before: root.firstWin; berth: n => opening.place(n) }
		// The gap of a closed window closes, and the next window comes in at the bottom.
		Stays { id: opening; items: root.wins.slice(0, 3); key: it => it.win ?? it.name; live: root.live }
		Item {
			x: 6; y: 38; width: root.half - 12; height: 3 * 38
			clip: opening.moving
			Column {
				Repeater {
					id: opened
					model: ScriptModel { values: opening.all }
					Stay {
						id: slot
						width: root.half - 12; tall: 38
						Short { y: slot.slip; before: root.firstWin; index: slot.at; row: slot.item }
					}
				}
			}
		}
		Missing { there: !root.wins.length; text: "No other window is open" }
	}
	Part {
		part: 2; x: root.half + Theme.room.gap; y: root.cardsY; width: root.half
		Card { width: parent.width; height: 158; title: "Copied last"; symbol: "content_paste" }
		Under { id: copy; of: copied; before: root.firstCopy }
		// Copies are read as the launcher opens, and fade in once they are there.
		Item {
			opacity: read.value
			Spring { id: read; to: root.copies.length ? 1 : 0; feel: Water.still; epsilon: 0.004 }
			Repeater {
				id: copied
				model: Math.min(3, root.copies.length)
				Short {
					required property int modelData
					x: 6; y: 38 + index * 38
					before: root.firstCopy
					index: modelData
					row: root.copies[index] ?? null
				}
			}
		}
		// Only once the clipboard has been read, which takes a moment.
		Missing { there: root.none; text: "Nothing copied yet" }
	}
	property bool none: false

	Part {
		part: 3; y: root.widgetsY
		Title { x: 6; height: 24; text: "Widgets" }
		// The name of the chosen widget.
		Label {
			readonly property var here: root.at >= root.firstWidget ? root.row : null
			x: 82; height: 25; width: parent.width - x - 6; color: Theme.soft
			text: here ? here.name + "   ·   " + here.about : ""
		}
		Under { id: tool; of: symbols; before: root.firstWidget }
		Repeater {
			id: symbols
			model: root.widgets.length
			Item {
				id: widget
				required property int index
				readonly property var row: root.widgets[index] ?? null
				readonly property int place: root.firstWidget + index
				readonly property bool on: root.at === place
				x: index * root.width / root.widgets.length + 2; y: 30; width: root.width / root.widgets.length - 4; height: 44
				Symbol {
					anchors.centerIn: parent; text: widget.row?.symbol ?? ""; size: 22
					color: widget.on ? Theme.mark : Theme.soft
					scale: rise.value
					readonly property real drawnAt: rise.to
					Spring { id: rise; to: widget.on ? 1.12 : 1; feel: Water.drop; epsilon: 0.003 }
				}
				Over { place: widget.place; onClicked: { root.at = place; root.chosen(); } }
			}
		}
	}
}
