import Quickshell
import Quickshell.Services.Pipewire
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "../names.mjs" as Names

// The mixer: the speaker and the microphone in use, a slider for every program that
// plays, and the other devices.
//
// The keys go through one list of rows, down the left side and then the right.
// To move a program to another speaker, choose that in the list of speakers.
Widget {
	id: root
	insideWidth: 730; insideHeight: 426

	// The chosen row, by name, so that it stays chosen when others come and go.
	property string at: "main"
	property PwNode moving: null
	readonly property var rows: {
		const outs = Audio.outputs.map(n => ({ id: "out" + n.id, kind: "device", node: n }));
		if (moving) return outs;
		return [
			...(Audio.sink ? [{ id: "main", kind: "main", node: Audio.sink }] : []),
			...Audio.programs.map(n => ({ id: "play" + n.id, kind: "program", node: n })),
			...(Audio.source ? [{ id: "mic", kind: "mic", node: Audio.source }] : []), ...outs,
			...Audio.inputs.map(n => ({ id: "in" + n.id, kind: "device", node: n }))];
	}
	readonly property var row: rows.find(r => r.id === at) ?? rows[0] ?? null
	readonly property string chosen: row?.id ?? ""
	onMovingChanged: if (moving === null && !rows.some(r => r.id === at)) at = "main"

	says: ({
		chosen, heard: speaker.heard, kind: row?.kind ?? "",
		light: playLit.under?.name ?? placeLit.under?.name ?? "", still: !playLit.moving && !placeLit.moving
	})
	keys: !Audio.there ? [] : moving ? [["↑ ↓", "Choose"], ["Enter", "Play it there"], ["Esc", "Back"]]
		: [
			["↑ ↓", "Choose"],
			...(
				row && row.kind !== "device" && row.node?.audio ? [["← →", "Volume"], ["M", row.node.audio.muted ? "Unmute" : "Mute"]] : []
			),
			...(verb ? [["Enter", verb]] : [])
		]
	// What Enter does with the row. Empty where there is no other device, or this one is in use.
	readonly property string verb: {
		switch (row?.kind) {
		case "main": return Audio.outputs.length > 1 ? "Another speaker" : "";
		case "mic": return Audio.inputs.length > 1 ? "Another microphone" : "";
		case "program": return Audio.outputs.length > 1 ? "Play it elsewhere" : "";
		case "device": return row.node === Audio.sink || row.node === Audio.source ? "" : "Use this";
		}
		return "";
	}
	Keys.onPressed: e => {
		if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return;
		e.accepted = true;
		const fine = e.modifiers & Qt.ShiftModifier ? 0.01 : 0.05;
		if (!Audio.there) { if (e.key !== Qt.Key_C) e.accepted = false; else if (!e.isAutoRepeat) copyCure(); return; }
		if (along(e.key)) { go(along(e.key)); return; }
		switch (e.key) {
		case Qt.Key_Left: case Qt.Key_H: turn(-fine, e.isAutoRepeat); break;
		case Qt.Key_Right: case Qt.Key_L: turn(fine, e.isAutoRepeat); break;
		case Qt.Key_M: if (!e.isAutoRepeat && row && row.kind !== "device") Audio.flip(row.node); break;
		case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Space: if (!e.isAutoRepeat) enter(); break;
		default: e.accepted = false;
		}
	}
	Keys.onEscapePressed: e => { if (moving) stay(); else e.accepted = false; }
	function go(by: int) {
		const i = rows.findIndex(r => r.id === chosen);
		if (rows.length) at = rows[Math.max(0, Math.min(rows.length - 1, i + by))].id;
	}
	// Stops at 100; going past it takes another press.
	function turn(by: real, again: bool) {
		if (!row || row.kind === "device" || !row.node.audio) return;
		const v = row.node.audio.volume, to = Math.round((v + by) * 100) / 100;
		if (by > 0 && v < 0.995 && to > 1 || by > 0 && again && Math.abs(v - 1) < 0.005 || by < 0 && v > 1.005 && to < 1)
			Audio.put(row.node, 1, 1.5);
		else Audio.put(row.node, to, 1.5);
	}
	property string before: ""
	// By the pointer: choose a row, mute one. A click anywhere but on a speaker
	// cancels the moving of a program.
	function pick(id: string) { if (moving && !id.startsWith("out")) stay(); at = id; }
	function mute(id: string, node: PwNode) { pick(id); if (!Click.again("mute " + id)) Audio.flip(node); }
	function enter() {
		if (!row) return;
		if (moving) { place(row.node); return; }
		if (!verb) return;
		if (row.kind === "device") Audio.choose(row.node);
		else if (row.kind === "main") at = "out" + Audio.sink.id;
		else if (row.kind === "mic") at = "in" + Audio.source.id;
		else take(row.node);
	}
	function take(program: PwNode) {
		if (moving === program) { stay(); return; }
		if (moving) stay();
		before = "play" + program.id;
		const to = Audio.outputOf(program) ?? Audio.sink;
		moving = program;
		at = "out" + (to?.id ?? "");
	}
	function place(output: PwNode) { Audio.move(moving, output); stay(); }
	function stay() { moving = null; at = before; }
	onLiveChanged: { Audio.look(live); if (!live) { hears = false; if (moving) stay(); } }
	onFreshens: Audio.foresee()
	// Starting a peak monitor can stall drawing for a tenth of a second, so the microphone's level waits until the
	// widget has almost come to rest. What the speaker plays is heard by a process of its own (Hearing.qml), at once.
	property bool hears: false
	Timer { interval: 1200; running: root.live && !root.hears; onTriggered: root.hears = true }
	readonly property bool listens: live && Audio.sink !== null && !Idle.away && !Idle.dark
	property bool told: false
	function mind() { if (listens === told) return; told = listens; Hearing.listen(listens); }
	onListensChanged: mind()
	Component.onCompleted: mind()
	Component.onDestruction: if (told) Hearing.listen(false)

	readonly property real most: 1.5
	readonly property color loud: Theme.write("peach")

	// A level meter. It listens only while the widget is in sight.
	component Ear: Item {
		id: ear
		property PwNode node: null
		// It is the speaker's.
		property bool plays: false
		property color colour: Theme.accent
		property real shown: 0
		height: 4
		property real loud: 0
		function hear(much: real) { loud = Math.max(loud, much); if (loud > 0.0001) step.running = true; }
		PwNodePeakMonitor {
			node: ear.node
			enabled: root.hears && !ear.plays && ear.node !== null
			onPeakChanged: ear.hear(peak)
		}
		Connections {
			target: Hearing
			enabled: ear.plays && root.told
			// The first number of a line is how loud all of it is, up to 999.
			function onHeard(line: string) { ear.hear(parseInt(line.slice(1)) / 999); }
		}
		// Twenty steps a second, and none in silence.
		Timer {
			id: step
			interval: 50; repeat: true
			onTriggered: {
				const v = Math.min(1, Math.sqrt(ear.loud)), fell = ear.shown * 0.7;
				ear.shown = v > fell ? v : fell < 0.01 ? 0 : fell;
				ear.loud = 0;
				if (ear.shown === 0) running = false;
			}
		}
		Rectangle { anchors.fill: parent; radius: 2; color: Theme.alpha(Theme.text, 0.08) }
		Rectangle { width: parent.width * ear.shown; height: parent.height; radius: 2; color: ear.colour }
	}
	// The card of the speaker or microphone in use.
	component Main: Card {
		id: main
		property string row: ""
		property PwNode node: null
		property string sign: ""
		property string name: ""
		property string said: ""
		property bool grand: false
		// Only the speaker is the hero and has the accent.
		readonly property color shade: grand ? Theme.accent : Theme.text
		readonly property real loudness: node?.audio?.volume ?? 0
		readonly property bool still: node?.audio?.muted ?? false
		readonly property bool able: !!node?.audio
		readonly property bool on: root.chosen === row
		height: 148; pad: 16
		border { width: on ? 1.5 : 1; color: on ? Theme.alpha(Theme.accent, 0.55) : edge }
		readonly property string quiet: row === "mic" ? "mic_off" : "volume_off"
		Press {
			objectName: "sign " + main.row
			aloud: main.name + (main.still ? ", turn the sound on" : ", mute")
			width: 40; height: 40; radius: 20; enabled: main.able
			rest: Theme.alpha(main.still ? Theme.text : main.shade, main.still || !main.grand ? 0.08 : Theme.dim)
			lit: Theme.alpha(main.still ? Theme.text : main.shade, main.grand ? 0.28 : 0.14)
			onPressed: root.mute(main.row, main.node)
			area.onDoubleClicked: { }
			Symbol {
				anchors.centerIn: parent
				text: main.still ? main.quiet : main.sign
				size: 22
				color: main.still || !main.grand ? Theme.soft : Theme.mark
			}
		}
		Title { x: 52; y: -1; height: 23; width: parent.width - 52 - number.implicitWidth - 10; text: main.name }
		Label {
			x: 52; y: 22; height: 18; width: parent.width - 52 - number.implicitWidth - 10
			text: !main.able ? "Its program sets the volume" : main.still ? "Muted" : main.loudness > 1.005 ? "Boosted, may distort"
				: main.said
			color: main.loudness > 1.005 && !main.still ? root.loud : Theme.soft
			font.pixelSize: Theme.type.small
		}
		Figure {
			id: number; anchors.right: parent.right; y: -2; height: 44
			text: main.still || !main.able ? "–" : Math.round(main.loudness * 100)
			size: main.grand ? Theme.type.large : Theme.type.figure
			color: main.still ? Theme.faint : main.loudness > 1.005 ? root.loud : Theme.text
		}
		Slide {
			y: 56; width: parent.width; height: 40; most: root.most
			objectName: "level " + main.row
			aloud: main.name
			symbol: main.row === "mic" ? (main.still ? "mic_off" : "mic") : Audio.symbolFor(main.loudness, main.still)
			said: ""; value: main.loudness; dull: main.still; hero: main.grand; stuff: "water"; visible: main.able
			onMoved: v => { root.pick(main.row); Audio.put(main.node, v, root.most); }
			onTapped: root.mute(main.row, main.node)
		}
		readonly property alias heard: ear.shown
		Ear {
			id: ear
			y: main.able ? 108 : 74; width: parent.width
			node: main.node; plays: main.grand
			colour: main.still ? Theme.faint : main.grand ? Theme.companionMark : Theme.alpha(Theme.text, 0.45)
		}
	}

	readonly property real west: 408
	readonly property real east: insideWidth - west - Theme.room.gap
	Item {
		anchors.fill: parent
		visible: Audio.there

		Main {
			id: speaker
			visible: Audio.sink !== null
			width: root.west; row: "main"; node: Audio.sink; grand: true
			sign: Audio.outputSymbol; name: Audio.outputName; said: "Everything you hear"
		}
		Card {
			visible: Audio.sink === null
			width: root.west; height: 148
			Nothing {
				anchors.centerIn: parent
				absent: true
				symbol: "volume_off"
				title: Names.lacks("speaker")
				text: "Plug one in, or connect one under Connections."
			}
		}
		Card {
			y: 148 + Theme.room.gap; width: root.west; height: root.insideHeight - y; wave: 1
			title: "Programs"; symbol: "apps"; about: Audio.programs.length ? Audio.programs.length + " with sound" : ""
			ListView {
				id: list
				x: -6; width: parent.width + 12; height: parent.height + 6; clip: true; bottomMargin: -2
				// A program that ends loses its properties before it leaves the list. Its row keeps
				// the last ones while it closes.
				property var known: ({})
				function told(n: PwNode): var {
					if (known[n.id] && !told_(n)) return known[n.id];
					return known[n.id] = {
						id: n.id, node: n, app: Audio.programId(n), name: Audio.programName(n), about: Audio.programAbout(n)
					};
				}
				function told_(n: PwNode): bool { return Object.keys(n?.properties ?? {}).length > 0; }
				Stays { id: plays; live: root.live; items: Audio.programs.map(n => list.told(n)) }
				model: ScriptModel { values: plays.all }
				currentIndex: -1
				readonly property int now: Audio.programs.findIndex(n => "play" + n.id === root.chosen)
				highlightFollowsCurrentItem: false
				boundsBehavior: Flickable.StopAtBounds
				interactive: contentHeight > height
				onMovementEnded: roll.jump(contentY)
				// Scrolls to a row when it is chosen. After that you may scroll away from it.
				readonly property real end: Math.max(0, Audio.programs.length * 68 - 2 - height)
				function see() {
					const high = Math.max(0, now) * 68;
					roll.to = Math.min(end, Math.max(0, high + 68 - height, Math.min(high, roll.to)));
				}
				onNowChanged: see()
				onEndChanged: see()
				Spring { id: roll; to: 0; onValueChanged: list.contentY = value }
				// While scrolling, the sliders that pass under the pointer do not take the wheel.
				property bool passing: false
				onMovingChanged: if (moving) { passing = true; calm.stop(); } else calm.restart()
				Timer { id: calm; interval: 400; onTriggered: list.passing = false }
				Honey { id: playNear; z: -1; anchors.fill: parent }
				Honey { id: playLit; z: -1; anchors.fill: parent }
				delegate: Stay { id: slot; tall: 66; gap: 2; Item {
					id: program
					readonly property PwNode modelData: slot.at < 0 ? null : slot.item.node
					readonly property string name: "play" + slot.item.id
					readonly property string called: slot.item.name
					// The volume, or its last one once the program has ended.
					readonly property real said: list.told_(modelData) ? modelData.audio?.volume ?? -1 : -1
					property real loudness: 0
					onSaidChanged: if (said >= 0) loudness = said
					readonly property bool still: modelData?.audio?.muted ?? false
					readonly property var to: modelData ? Audio.outputOf(modelData) : null
					width: list.width; height: 66
					readonly property bool on: slot.at >= 0 && (root.chosen === name || root.moving !== null && root.moving === modelData)
					Lies { of: playNear; on: beside.hovered && !program.on; colour: Theme.hover }
					Lies { of: playLit; on: program.on; name: program.name }
					// The whole row, its slider and its buttons too.
					HoverHandler { id: beside }
					// A click chooses the row, the right button its speaker.
					MouseArea {
						anchors.fill: parent
						cursorShape: Qt.PointingHandCursor
						acceptedButtons: Qt.LeftButton | Qt.RightButton
						onClicked: e => {
							if (e.button === Qt.RightButton && Audio.outputs.length > 1) root.take(program.modelData);
							else root.pick(program.name);
						}
					}
					AppIcon {
						x: 10; y: 15; width: 36; height: 36
						app: slot.item.app
						name: program.called
						opacity: program.still ? 0.4 : 1
					}
					// A click on the icon mutes it.
					MouseArea {
						id: icon
						objectName: "sign " + program.called
						x: 4; y: 8; width: 50; height: 50
						hoverEnabled: true
						cursorShape: Qt.PointingHandCursor
						onClicked: root.mute(program.name, program.modelData)
						onDoubleClicked: { }
					}
					Rectangle {
						visible: program.still || icon.containsMouse
						x: 30; y: 35; width: 20; height: 20; radius: 10; color: Theme.raised
						Symbol {
							anchors.centerIn: parent
							text: program.still ? "volume_off" : "volume_up"
							size: 14
							color: program.still ? Theme.text : Theme.soft
						}
					}
					Row {
						x: 58; y: 7; height: 20; spacing: 8
						Label {
							id: called; height: parent.height; width: Math.min(implicitWidth, 150)
							text: program.called
							font.weight: Font.Medium
						}
						Label {
							height: parent.height
							width: Math.max(0, Math.min(implicitWidth, program.width - 58 - 44 - called.width - 8))
							text: program.still ? "Muted" : slot.item.about
							color: Theme.soft
							font.pixelSize: Theme.type.small
						}
					}
					// Where it plays. A press moves it.
					Press {
						x: parent.width - 38; y: 4; width: 28; height: 26; radius: Theme.round.inner; lit: Theme.alpha(Theme.text, 0.1)
						objectName: "where " + program.called
						aloud: "Where " + program.called + " plays"
						visible: Audio.outputs.length > 1
						onPressed: root.take(program.modelData)
						Symbol {
							anchors.centerIn: parent
							text: program.to ? Audio.deviceSymbol(program.to) : "speaker"
							size: 17
							color: program.to && program.to !== Audio.sink ? Theme.mark : Theme.soft
						}
					}
					Slide {
						objectName: "level " + program.called
						aloud: program.called
						enabled: !list.passing
						x: 58; y: 32; width: parent.width - 58 - 10; height: 24; most: root.most
						value: program.loudness; dull: program.still; stuff: "water"
						onMoved: v => { root.pick(program.name); Audio.put(program.modelData, v, root.most); }
					}
				} }
			}
			Nothing {
				anchors.centerIn: parent
				there: Audio.programs.length === 0
				symbol: "music_note"
				title: "Nothing is playing"
				text: "Each program that plays sound gets its own slider here."
			}
		}

		Main {
			visible: Audio.source !== null
			x: root.west + Theme.room.gap; width: root.east; wave: 1; row: "mic"; node: Audio.source
			sign: Audio.inputSymbol; name: Audio.inputName
			said: Audio.listeners.length
				? Audio.programName(Audio.listeners[0])
					+ (Audio.listeners.length > 1 ? " and " + (Audio.listeners.length - 1) + " more are listening" : " is listening")
				: "No program is listening"
		}
		Card {
			visible: Audio.source === null
			x: root.west + Theme.room.gap; width: root.east; height: 148; wave: 1
			Nothing {
				anchors.centerIn: parent
				room: root.east - 30
				absent: true
				symbol: "mic_off"
				title: Names.lacks("microphone")
				text: "Plug one in, or connect a headset."
			}
		}
		Card {
			x: root.west + Theme.room.gap; y: 148 + Theme.room.gap; width: root.east; height: root.insideHeight - y; wave: 2
			title: root.moving ? "Play " + Audio.programName(root.moving) + " on" : "Play everything on"
			symbol: root.moving ? "move_down" : "speaker"
			border { width: root.moving ? 1.5 : 1; color: root.moving ? Theme.alpha(Theme.accent, 0.55) : edge }
			Press {
				objectName: "leave it"
				aloud: "Leave it where it is"
				anchors { right: parent.right; rightMargin: -4 }
				y: -29; width: 26; height: 26; visible: root.moving !== null
				onPressed: root.stay()
				Symbol { anchors.centerIn: parent; text: "close"; size: 17; color: Theme.soft }
			}
			Flickable {
				id: places
				x: -6; width: parent.width + 12; height: parent.height + 6; clip: true
				contentHeight: both.height; boundsBehavior: Flickable.StopAtBounds; interactive: contentHeight > height
				onMovementEnded: slip.jump(contentY)
				function show(item: Item) {
					const y = item.mapToItem(both, 0, 0).y;
					slip.to = Math.max(
						0, Math.min(Math.max(0, both.height - height), Math.max(y + item.height + 4 - height, Math.min(y - 30, slip.to)))
					);
				}
				Spring { id: slip; to: 0; onValueChanged: places.contentY = value }
				Honey { id: placeNear; anchors.fill: parent }
				Honey { id: placeLit; anchors.fill: parent }
				// Speakers and microphones, with their names.
				function told(nodes: var): var {
					return nodes.map(
						n => ({
							id: n.id, node: n, sink: n.isSink, sign: Audio.deviceSymbol(n), name: Audio.deviceName(n),
							tells: Audio.deviceTells(n)
						})
					);
				}
				Stays { id: outs; live: root.live; items: places.told(Audio.outputs) }
				Stays { id: ins; live: root.live; items: root.moving ? [] : places.told(Audio.inputs) }
				component Place: Stay {
					id: slot
					tall: 36
				Item {
					id: place
					readonly property PwNode modelData: slot.at < 0 ? null : slot.item.node
					readonly property string name: (slot.item.sink ? "out" : "in") + slot.item.id
					readonly property bool used: modelData !== null
						&& (
							root.moving ? modelData === Audio.outputOf(root.moving)
							: modelData === (slot.item.sink ? Audio.sink : Audio.source)
						)
					readonly property bool on: slot.at >= 0 && root.chosen === name
					onOnChanged: if (on) places.show(slot)
					width: places.width; height: 36
					Lies { of: placeNear; on: over.containsMouse && !place.on; colour: Theme.hover }
					Lies { of: placeLit; on: place.on; name: place.name }
					Symbol { x: 10; height: parent.height; text: slot.item.sign; color: place.used ? Theme.mark : Theme.soft; size: 19 }
					Label {
						id: label; x: 40; width: Math.min(implicitWidth, parent.width - 76)
						height: parent.height
						text: slot.item.name
						font.weight: place.used ? Font.Medium : Font.Normal
						color: place.used ? Theme.text : Theme.soft
					}
					Label {
						x: label.x + label.width + 8; width: Math.max(0, parent.width - x - 36)
						height: parent.height
						text: slot.item.tells
						color: Theme.soft
						font.pixelSize: Theme.type.small
					}
					Symbol { x: parent.width - 30; height: parent.height; visible: place.used; text: "check"; size: 18; color: Theme.mark }
					MouseArea {
						id: over; anchors.fill: parent
						hoverEnabled: true
						cursorShape: Qt.PointingHandCursor
						onClicked: {
							if (root.moving) root.place(place.modelData);
							else { root.at = place.name; Audio.choose(place.modelData); }
						}
					}
				}
				}
				Column {
					id: both
					width: parent.width
					Repeater { model: ScriptModel { values: outs.all } Place { } }
					Label { visible: !Audio.outputs.length; x: 6; height: 34; text: Names.say.none; color: Theme.soft }
					// The microphones go while a program is moved.
					Item {
						Spring { id: heading; to: root.moving ? 0 : 1; feel: Water.calm; epsilon: 0.004 }
						width: parent.width; height: 38 * Math.max(0, heading.value)
						clip: height < 38
						visible: height > 0; opacity: Math.max(0, heading.value * 1.6 - 0.6)
						Symbol { x: 6; y: 8; height: 26; text: "mic"; size: 17; color: Theme.soft }
						Title { x: 30; y: 8; height: 26; text: "Microphones" }
					}
					Repeater { model: ScriptModel { values: ins.all } Place { } }
					Label { visible: !Audio.inputs.length && !root.moving; x: 6; height: 34; text: Names.say.none; color: Theme.soft }
				}
			}
		}
	}
	// Shown when PipeWire is gone.
	readonly property string cure: "systemctl --user restart pipewire wireplumber"
	property bool copied: false
	Timer { id: settle; interval: 1800; onTriggered: root.copied = false }
	function copyCure() { Quickshell.execDetached(["wl-copy", "--", cure]); copied = true; settle.restart(); }
	Nothing {
		id: mute_
		anchors { horizontalCenter: parent.horizontalCenter; verticalCenter: parent.verticalCenter; verticalCenterOffset: -26 }
		visible: !Audio.there; room: 440
		symbol: "volume_off"; title: "The sound is not running"
		text: "This command starts it again:"
	}
	Row {
		visible: !Audio.there
		anchors { horizontalCenter: parent.horizontalCenter; top: mute_.bottom; topMargin: 14 }
		spacing: 8
		Rectangle {
			width: written.implicitWidth + 26; height: 34; radius: Theme.round.inner; color: Theme.surface
			Label { id: written; anchors.centerIn: parent; text: root.cure; font.family: Theme.mono }
		}
		Button {
			objectName: "copy the command"
			primary: true
			symbol: root.copied ? "check" : "content_copy"
			text: root.copied ? "Copied" : "Copy"
			key: "C"
			onPressed: root.copyCure()
		}
	}
}
