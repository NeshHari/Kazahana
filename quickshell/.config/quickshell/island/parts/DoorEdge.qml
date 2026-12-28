import QtQuick
import qs
import qs.seseragi

// The line at the edge of the lock: weather, song, timer, battery and so on, each
// only while there is one. Anybody can read a locked screen, so what is yours is there
// as counts and times, never as text, except for the song. "known" comes from the island (Opening.qml).
Item {
	id: root
	property var known: ({})
	property color ink: Theme.text
	property real unit: 1
	// There is room for a second line: on an upright screen, and where the room is short (Nagisa's sand).
	property bool tall: width < 980 * unit
	// What the rest leaves for the song, and for its title between the cover and the buttons. If that is
	// too little for the title, the song goes above the rest. Without room there, first the title is left
	// out and then the song.
	readonly property real spare: width - (facts.length ? line.width * line.scale + 40 * unit : 0)
	readonly property real named: Math.min(260 * unit, narrow ? 260 * unit : spare - 178 * unit)
	readonly property bool narrow: tall && spare < 338 * unit
	readonly property var music: known.music ?? null
	signal asked(string what)
	implicitHeight: narrow && music && facts.length ? 92 * unit : 46 * unit

	readonly property var facts: {
		const all = list(true);
		// About how long the line will be: a sign is 9 wide, a symbol with the gaps round it 57. If that is
		// too long, the weather is told in degrees alone.
		return all.reduce((sum, f) => sum + f[1].length * 9 + 57, -26) * unit > width ? list(false) : all;
	}
	function list(words: bool): var {
		const k = known, out = [];
		if (k.weather) out.push([k.weather.symbol, k.weather.degrees + (words ? "  " + k.weather.words : "")]);
		if (k.next) out.push(["event", "Next at " + k.next]);
		if (k.over) out.push(["timer", "Time’s up"]);
		else if (k.timer) out.push(["timer", "Timer until " + k.timer]);
		if (k.recording) out.push(["radio_button_checked", "Recording"]);
		if (k.battery) out.push([k.battery.symbol, k.battery.words]);
		if (k.notices) out.push(["notifications", k.notices === 1 ? "1 notice" : k.notices + " notices"]);
		return out;
	}

	Row {
		visible: !!root.music && (root.narrow || root.spare >= 166 * root.unit)
		x: root.narrow ? (root.width - width) / 2 : 0
		y: root.height - height - (root.narrow && root.facts.length ? 46 * root.unit : 0)
		height: 46 * root.unit
		spacing: 12 * root.unit
		Cover { width: 46 * root.unit; height: width; radius: 9 * root.unit; source: root.music?.art ?? "" }
		Column {
			anchors.verticalCenter: parent.verticalCenter
			visible: !!root.music?.title && root.named >= 90 * root.unit
			spacing: 1
			Label {
				text: root.music?.title ?? ""
				width: Math.min(implicitWidth, root.named)
				color: root.ink
				font { family: Theme.display; pixelSize: 18 * root.unit; weight: Theme.displayWeight; variableAxes: Theme.axes }
			}
			Label {
				text: root.music?.artist ?? ""
				visible: text !== ""; width: Math.min(implicitWidth, root.named)
				color: root.ink
				opacity: 0.82
				font.pixelSize: 15 * root.unit
			}
		}
		Row {
			anchors.verticalCenter: parent.verticalCenter
			Repeater {
				model: [
					["skip_previous", "previous", "The one before"],
					root.music?.playing ? ["pause", "play", "Pause"] : ["play_arrow", "play", "Play"],
					["skip_next", "next", "The next one"]
				]
				Press {
					required property var modelData
					width: 36 * root.unit; height: width
					aloud: modelData[2]
					lit: Theme.alpha(root.ink, 0.16)
					onPressed: root.asked(modelData[1])
					Symbol { anchors.centerIn: parent; text: parent.modelData[0]; size: 22 * root.unit; color: root.ink }
				}
			}
		}
	}
	Row {
		id: line
		x: root.narrow ? (root.width - width) / 2 : root.width - width
		y: root.height - height
		// If even this line alone is too long, it is drawn smaller.
		scale: Math.min(1, root.width / Math.max(1, width)); transformOrigin: root.narrow ? Item.Bottom : Item.BottomRight
		height: (root.narrow ? 34 : 46) * root.unit
		spacing: 26 * root.unit
		Repeater {
			model: root.facts
			Row {
				required property var modelData
				height: parent.height
				spacing: 8 * root.unit
				Symbol { height: parent.height; text: parent.modelData[0]; size: 23 * root.unit; color: root.ink }
				Label {
					height: parent.height
					text: parent.modelData[1]
					color: root.ink
					font { pixelSize: 18 * root.unit; features: ({ tnum: 1 }) }
				}
			}
		}
	}
}
