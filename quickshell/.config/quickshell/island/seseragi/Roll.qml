import QtQuick
import "water.mjs" as Motion

// A number whose digits roll to the next value, each by the shortest way. Other characters
// (12:45, 80%, -3°) stand still. At rest it is plain text.
//
//     Roll { text: volume + "%"; color: "white"; font.pixelSize: 22 }
//
// Give it a font with figures of one width, or `font.features: ({ tnum: 1 })`.
Item {
	id: root
	property string text: ""
	property color color: "black"
	property font font
	property var feel: Water.flow
	property bool enabled: true
	readonly property bool moving: Water.moving > 0 && places.children.some(c => c.rolling === true)
	// Summed here: a Row knows its width only when it is next drawn.
	implicitWidth: { let w = 0; for (const c of places.children) if (c.digit !== undefined) w += c.width; return w; }
	implicitHeight: zero.implicitHeight
	baselineOffset: places.y + zero.baselineOffset
	Accessible.role: Accessible.StaticText
	Accessible.name: text

	// Private.
	Text { id: zero; visible: false; text: "0"; font: root.font }
	FontMetrics { id: cut; font: root.font }
	// Every digit gets as much room as the widest, so that no two touch and none moves the others.
	readonly property real across: {
		let w = cut.font && zero.implicitWidth;
		for (let n = 0; n < 10; n++) { const own = cut.advanceWidth(String(n)); if (own > w + 0.5) w = own; }
		return w;
	}
	Row {
		id: places
		// From the right, so that 9 becoming 10 leaves the units where they are.
		layoutDirection: Qt.RightToLeft
		y: (root.height - zero.implicitHeight) / 2
		Repeater {
			model: line
			Item {
				id: place
				required property int index
				readonly property string sign: root.text.charAt(root.text.length - 1 - index)
				readonly property bool digit: sign >= "0" && sign <= "9"
				readonly property bool rolling: at.moving
				readonly property int low: Math.floor(at.value + 0.0005)
				readonly property real part: Math.max(0, at.value - low)
				function shown(n: int): string { return String((n % 10 + 10) % 10); }
				width: digit ? root.across : still.implicitWidth
				height: zero.implicitHeight
				onSignChanged: if (digit) at.to = Motion.rolled(at.to, Number(sign))
				Spring {
					id: at
					feel: root.feel; epsilon: 0.004; most: 0.12
					enabled: root.enabled
					Component.onCompleted: if (place.digit) jump(Number(place.sign))
				}
				// The digit that is there, and the one that comes in below it. Each has faded
				// before it leaves the line, so nothing has to be clipped.
				Text {
					id: still
					text: place.digit ? place.shown(place.low) : place.sign
					font: root.font; color: root.color; textFormat: Text.PlainText
					x: (place.width - implicitWidth) / 2
					y: place.digit ? -place.part * height * 0.62 : 0
					opacity: place.digit ? Math.max(0, 1 - place.part * 1.25) : 1
				}
				Text {
					visible: place.digit && place.part > 0.001
					text: place.shown(place.low + 1)
					font: root.font; color: root.color; textFormat: Text.PlainText
					x: (place.width - implicitWidth) / 2
					y: (1 - place.part) * height * 0.62
					opacity: Math.max(0, 1 - (1 - place.part) * 1.25)
				}
			}
		}
	}

	// Private.
	// One entry for each character, from the right, added and removed one by one: with a plain
	// number as the model all would be made anew, and none would roll.
	ListModel { id: line }
	function fit() {
		while (line.count < text.length) line.append({ place: line.count });
		while (line.count > text.length) line.remove(line.count - 1);
	}
	onTextChanged: fit()
	Component.onCompleted: fit()
}
