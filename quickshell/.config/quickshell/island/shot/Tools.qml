import QtQuick
import qs
import qs.parts

// The tools of the screenshot editor, each with its key, on the plate of ShotEditor. The first
// row has the tools, undo, copy and save; the second the colours, the thickness and the styles of
// the tool or mark; the last line says in words what is pointed at or chosen.
Item {
	id: root
	required property Draw draw
	width: top.width; height: 132
	// The tool under the pointer.
	property var pointed: null
	readonly property var about: draw.about

	// A row of buttons that share two highlights: one for the pointer, one for the chosen button.
	component Group: Item {
		default property alias inside: row.data
		readonly property alias near: near
		readonly property alias choice: choice
		property alias spacing: row.spacing
		width: row.width; height: row.height
		Honey { id: near; anchors.fill: row }
		Honey { id: choice; anchors.fill: row }
		Row { id: row; spacing: 2 }
	}
	// A symbol button with its key under it.
	component Does: Item {
		id: does
		property alias symbol: button.symbol
		property alias honey: button.honey
		property alias choice: button.choice
		property alias chosen: button.chosen
		property alias enabled: button.enabled
		property string key: ""
		property var tool: null
		signal pressed()
		width: 38; height: 48
		Button {
			id: button
			x: 1; width: 36; height: 32; rest: "transparent"
			onPressed: does.pressed()
			aloud: does.tool?.name ?? ""
			readonly property bool here: area.containsMouse
			onHereChanged: if (here) root.pointed = does.tool; else if (root.pointed === does.tool) root.pointed = null
		}
		Label {
			anchors.horizontalCenter: parent.horizontalCenter; y: 33
			text: does.key
			font.pixelSize: Theme.type.note
			color: button.chosen ? Theme.text : Theme.soft
		}
	}

	Row {
		id: top
		y: 8; spacing: 12
		Group {
			id: means
			Repeater {
				model: Kit.tools.length
				Does {
					required property int index
					tool: Kit.tools[index]
					honey: means.near; choice: means.choice; chosen: root.about.kind === tool.kind
					symbol: tool.symbol; key: tool.key
					onPressed: root.draw.take(tool.kind)
				}
			}
			Does {
				honey: means.near
				symbol: "crop"
				key: "C"
				tool: ({ name: "Crop", says: "Choose another part. The marks stay." })
				onPressed: root.draw.recrop()
			}
		}
		Group {
			id: ends
			Does {
				honey: ends.near
				symbol: "undo"
				key: "Ctrl Z"
				enabled: root.draw.past.length > 0
				tool: ({ name: "Undo", says: "Takes back the last step." })
				onPressed: root.draw.undo()
			}
			Does {
				honey: ends.near
				symbol: "redo"
				enabled: root.draw.undone.length > 0
				tool: ({ name: "Redo", says: "Ctrl Shift Z does the step again." })
				onPressed: root.draw.redo()
			}
			Button {
				honey: ends.near
				height: 32
				rest: "transparent"
				symbol: "content_copy"
				text: "Copy"
				key: "Enter"
				onPressed: root.draw.finish("copy")
			}
			Button {
				honey: ends.near
				height: 32
				rest: "transparent"
				symbol: "download"
				text: "Save"
				key: "Ctrl S"
				onPressed: root.draw.finish("save")
			}
		}
	}

	// --- The colours: a ring round the one in use.
	Group {
		id: pots
		// Under the tools: the first colour below the first of them.
		x: 5; y: 62; spacing: 0
		readonly property bool of: !["ground", "words", "ink", "light"].includes(root.about.kind)
		opacity: of ? 1 : 0.35
		choice {
			under: wells.made > root.draw.inked && root.draw.inked >= 0 ? wells.itemAt(root.draw.inked)?.rim ?? null : null
			colour: Theme.text
			radius: 11
		}
		near.radius: 11
		Repeater {
			id: wells
			model: root.draw.pots.length
			// How many exist so far; `count` already has the full number before they are made.
			property int made: 0
			onItemAdded: made++
			onItemRemoved: made--
			MouseArea {
				id: well
				required property int index
				readonly property Item rim: Item { parent: well; x: 3; y: 0; width: 22; height: 22 }
				width: 28; height: 36
				cursorShape: Qt.PointingHandCursor; hoverEnabled: true
				onContainsMouseChanged: if (containsMouse) pots.near.over(rim, Theme.alpha(Theme.text, 0.3)); else pots.near.off(rim)
				onClicked: { Sounds.play("press"); root.draw.pick(index); }
				// A thin border in the ground colour, so that the highlight behind it looks like a ring.
				Rectangle {
					x: 5; y: 2; width: 18; height: 18; radius: 9
					color: root.draw.pots[well.index] ?? "transparent"
					border { width: 2; color: Theme.base }
				}
				Label {
					anchors.horizontalCenter: parent.horizontalCenter; y: 22
					text: well.index + 1
					font.pixelSize: Theme.type.note
					color: root.draw.inked === well.index ? Theme.text : Theme.soft
				}
			}
		}
	}
	// --- The thickness, or the room round the picture.
	Group {
		id: sizes
		x: 224; y: 58
		readonly property bool ground: root.about.kind === "ground"
		opacity: ["hide", "light", "ink", "words"].includes(root.about.kind) ? 0.35 : 1
		Does {
			honey: sizes.near
			width: 30
			symbol: "remove"
			tool: sizes.ground ? { name: "Less room", says: "Round the picture. Also −." }
				: { name: "Smaller", says: "Also − or the wheel." }
			onPressed: root.draw.grow(-1)
		}
		Item {
			width: 40; height: 32
			readonly property real thick: root.draw.current?.size ?? root.draw.size
			Rectangle {
				visible: !sizes.ground
				anchors.centerIn: parent; width: 30; height: parent.thick; radius: height / 2
				color: root.draw.inked >= 0 ? root.draw.pots[root.draw.inked] : root.draw.current?.ink ?? "transparent"
			}
			Label { visible: sizes.ground; anchors.centerIn: parent; text: root.draw.ground.room; font.features: ({ tnum: 1 }) }
		}
		Does {
			honey: sizes.near
			width: 30
			symbol: "add"
			tool: sizes.ground ? { name: "More room", says: "Round the picture. Also +." }
				: { name: "Larger", says: "Also + or the wheel." }
			onPressed: root.draw.grow(1)
		}
	}
	// --- The styles, and what can be done with the chosen mark.
	Row {
		anchors.right: parent.right
		y: 58; spacing: 12
		Group {
			id: kinds
			visible: root.about.styles !== undefined
			Repeater {
				model: root.about.styles?.length ?? 0
				Button {
					required property int index
					readonly property var one: root.about.styles?.[index] ?? ["", ""]
					honey: kinds.near; choice: kinds.choice; chosen: root.draw.style === one[0]
					height: 32; rest: "transparent"; text: one[1]
					onPressed: root.draw.restyle(one[0])
				}
			}
		}
		Group {
			id: does
			visible: root.draw.current !== null
			Does {
				honey: does.near
				symbol: "content_copy"
				key: root.draw.writing ? "Ctrl D" : "D"
				tool: ({ name: "Duplicate", says: "Adds a copy of it." })
				onPressed: root.draw.another()
			}
			Does {
				honey: does.near
				symbol: "delete"
				key: "Del"
				tool: ({ name: "Delete", says: "Takes it off the picture. Ctrl Z brings it back." })
				onPressed: root.draw.drop()
			}
		}
	}
	// --- In words.
	Label {
		id: words
		y: 106; width: parent.width; height: 20
		horizontalAlignment: Text.AlignHCenter
		font.pixelSize: Theme.type.small
		readonly property var of: root.pointed ?? root.about
		color: root.draw.asking || root.draw.said && root.draw.wrong ? Theme.red : root.draw.said ? Theme.text : Theme.soft
		text: root.draw.asking
			? "Esc again to throw away " + (root.draw.marks.length === 1 ? "the mark" : "all " + root.draw.marks.length + " marks") + "."
			: root.draw.said ? root.draw.said
			: root.pointed === null && root.draw.writing
				? "Write. Shift Enter starts a new line. The arrows move the text, with Shift they resize it. Enter when done."
			: root.pointed === null && root.draw.current
				? "The arrows move it, with Shift they resize it, with Alt they turn or lift it. Space picks a handle. Enter when done."
			: of.name + ". " + of.says + (of.styles ? " " + of.key + " again for the next kind." : "")
	}
}
