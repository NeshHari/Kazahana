import QtQuick
import qs
import qs.parts
import qs.seseragi
import "kinds.mjs" as Kinds

// Every emoji on one sheet, under the names of their groups, with the chosen one large
// beside it. Only the rows in sight exist and are reused as the sheet scrolls, so a long
// sheet costs no more than a short one.
Item {
	id: root
	// [{ name, list: [{ glyph, name, about }] }]
	property var groups: []
	property bool live: false
	property int at: 0
	// What was typed, for the message when nothing matches.
	property string words: ""
	property real came: 1
	signal chosen()

	readonly property int wide: 10
	readonly property int cell: 44
	readonly property var sheet: Kinds.sheet(groups, wide, cell)
	readonly property var row: sheet.flat[at] ?? null
	// The last one chosen: the card still shows it while it fades out because nothing matches.
	property var last: null
	onRowChanged: if (row || !visible) last = row
	readonly property int line: Kinds.rowOf(sheet.rows, at)
	// The chosen cell, once it is in sight.
	readonly property alias stands: light.under
	height: 392

	function step(by: int) { const n = sheet.flat.length; if (n) at = (at + by + n) % n; }
	function down(by: int) { at = Kinds.across(sheet.rows, at, by); }
	// Scrolls the next group to the top, its name included.
	function group(by: int) {
		at = Kinds.group(sheet.rows, at, by);
		const r = sheet.rows[Kinds.rowOf(sheet.rows, at)];
		if (r) glide(r.y - Kinds.HEAD);
	}
	onSheetChanged: { at = 0; scroll.jump(0); sheetView.contentY = 0; }
	// What the pointer chooses is in sight already: do not scroll.
	property bool pointed: false
	onAtChanged: if (!pointed) see()
	Resting { id: pointer }
	// The first time, the glyphs are drawn row by row in the first pictures: all at once they hold back the first of them.
	Turns { id: turns; of: root }
	property bool begun: false
	// In a launcher that has come in already the sheet is seen at once, and so is all of it.
	onLiveChanged: if (live && !begun) Qt.callLater(() => { if (came === 1) turns.now(); begun = true; })
	function see() {
		const i = Kinds.rowOf(sheet.rows, at), r = sheet.rows[i];
		if (!r) return;
		const over = sheet.rows[i - 1]?.head !== undefined ? Kinds.HEAD : 0, now = scroll.moving ? scroll.to : sheetView.contentY;
		if (r.y - over < now) glide(r.y - over);
		else if (r.y + cell > now + sheetView.height) glide(r.y + cell - sheetView.height);
	}
	function glide(y: real) {
		const to = Math.max(0, Math.min(sheet.height - sheetView.height, y));
		if (!scroll.moving) scroll.jump(sheetView.contentY);
		scroll.to = to;
	}

	Flickable {
		id: sheetView
		width: root.wide * root.cell; height: root.height
		contentHeight: root.sheet.height; clip: true
		boundsBehavior: Flickable.StopAtBounds; flickableDirection: Flickable.VerticalFlick
		onMovementStarted: scroll.jump(contentY)
		Spring { id: scroll; feel: Water.flow; enabled: root.live; onValueChanged: if (moving) sheetView.contentY = value }
		// The highlight behind the chosen cell. While its row is still scrolling into sight there is
		// no cell to lie under yet.
		Honey {
			id: light
			under: {
				const n = lines.count, here = n && visible ? lines.itemAt(root.line % n) : null;
				return here?.i === root.line && here.here?.cells && here.cells.count ? here.cells.itemAt(root.at - here.here.first) : null;
			}
			colour: Theme.picked
		}
		Repeater {
			id: lines
			// As many as are seen, and two above, so that a step up finds its row.
			model: 16
			Item {
				id: place
				required property int index
				readonly property alias cells: cells
				readonly property int i: first + ((index - first) % 16 + 16) % 16
				readonly property int first: Math.max(0, Kinds.rowAt(root.sheet.rows, sheetView.contentY) - 2)
				readonly property var here: root.sheet.rows[i] ?? null
				property bool drawn: false
				readonly property bool begun: root.begun
				onBegunChanged: turns.wait(() => place.drawn = true, 1, index < 11 ? index : -index)
				visible: here !== null
				y: here?.y ?? 0; width: sheetView.width; height: root.cell
				opacity: root.came
				Row {
					visible: place.here?.head !== undefined
					x: 8; spacing: 8
					Title { height: Kinds.HEAD; text: place.here?.head ?? "" }
					Label { height: Kinds.HEAD + 1; text: place.here?.count ?? ""; color: Theme.faint; font.pixelSize: Theme.type.small }
				}
				Repeater {
					id: cells
					model: root.wide
					Text {
						required property int index
						readonly property var one: place.here?.cells?.[index] ?? null
						x: index * root.cell; width: root.cell; height: root.cell
						visible: one !== null
						text: place.drawn ? one?.glyph ?? "" : ""
						font { family: Theme.font; pixelSize: Theme.type.title }
						textFormat: Text.PlainText
						horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
					}
				}
			}
		}
		MouseArea {
			id: cells_
			anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
			function under(e): int {
				const r = root.sheet.rows[Kinds.rowAt(root.sheet.rows, e.y)], x = Math.floor(e.x / root.cell);
				return r?.cells && e.y < r.y + root.cell && x < r.cells.length ? r.first + x : -1;
			}
			onPositionChanged: e => {
				const i = under(e);
				if (pointer.moved(cells_, e) && i >= 0) { root.pointed = true; root.at = i; root.pointed = false; }
			}
			onClicked: e => { const i = under(e); if (i >= 0) { root.at = i; root.chosen(); } }
		}
	}
	Nothing {
		there: !root.sheet.flat.length && root.words !== ""
		visible: there
		x: (sheetView.width - width) / 2; y: 90; room: 360
		symbol: "mood_bad"; title: "No emoji is called “" + root.words + "”"
		text: "A plain English word finds most of them: cat, heart, rain, train."
	}

	Card {
		x: sheetView.width + Theme.room.edge - 4; width: root.width - x; height: root.height; pad: 16
		visible: has.value > 0.01
		opacity: root.came * has.value
		Spring { id: has; to: root.row ? 1 : 0; feel: to ? Water.still : [0.12, 0]; epsilon: 0.004; enabled: root.live }
		// Always in the same place: a longer name only grows downwards.
		Item {
			id: sight
			y: 50; width: parent.width; height: 150
			Text {
				anchors.centerIn: parent
				text: root.last?.glyph ?? ""
				// Drawn at the size it is shown: enlarging a smaller one would show its pixels.
				font { family: Theme.font; pixelSize: Math.round(Theme.type.hero * 1.5) }
				scale: pop.value
				Spring { id: pop; to: 1; feel: Water.drop; epsilon: 0.004 }
				onTextChanged: if (root.live) pop.from(0.82)
			}
		}
		Title {
			id: called
			y: sight.y + sight.height + 12; width: parent.width; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignTop
			text: (root.last?.name ?? "").replace(/^./, c => c.toUpperCase()); size: Theme.type.title
			wrapMode: Text.Wrap; maximumLineCount: 4
		}
		Label {
			y: called.y + called.implicitHeight + 6; height: 20; width: parent.width
			horizontalAlignment: Text.AlignHCenter
			text: root.last?.about ?? ""
			color: Theme.soft
			font.pixelSize: Theme.type.small
		}
	}
}
