import QtQuick

// A pointer: an arrow in a glass capsule. `bearing` is where it points, in degrees clockwise
// from the right; `pull` stretches the capsule behind it like a drop, up to 72 pixels. The
// item's own origin is the middle of the arrow.
//
//     Arrow { x: 200; y: 100; bearing: 90; pull: 40; ink: "white"; glass: "#e611111b"; rim: "#40ffffff" }
Item {
	id: root
	required property color ink
	required property color glass
	required property color rim
	required property real bearing
	required property real pull
	// Counts on past 360, so that it always turns the short way round.
	property real turn: 0
	onBearingChanged: turn += ((bearing - turn) % 360 + 540) % 360 - 180
	Component.onCompleted: turn = bearing
	rotation: aim.value
	Spring { id: aim; to: root.turn; feel: Water.snap }
	Spring { id: tail; to: Math.min(72, root.pull); feel: Water.flow }
	Pool {
		x: -140; y: -54; width: 194; height: 108
		a: Qt.rect(114 - tail.value, 28, 52 + tail.value, 52)
		radiusA: 26
		color: root.glass; edge: root.rim
		shade: Qt.rgba(0, 0, 0, 0.36); shadeDrop: 3; shadeSize: 16
	}
	Canvas {
		x: -22; y: -22; width: 44; height: 44
		property color stroke: root.ink
		onStrokeChanged: requestPaint()
		onPaint: {
			const c = getContext("2d");
			c.reset();
			c.lineWidth = 3.5;
			c.lineCap = "round";
			c.lineJoin = "round";
			c.strokeStyle = stroke;
			c.shadowColor = stroke;
			c.shadowBlur = 6;
			c.beginPath();
			c.moveTo(12,22); c.lineTo(32,22);
			c.moveTo(23,13); c.lineTo(32,22); c.lineTo(23,31);
			c.stroke();
		}
	}
}
