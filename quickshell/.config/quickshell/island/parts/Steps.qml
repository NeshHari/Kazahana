import QtQuick

// The wheel, or two fingers up and down, as steps: 1 is forward, -1 is back. Sideways is left to
// the stream, and at the end nothing is passed on.
//   Item { Steps { onStep: by => root.walk(by) } }
WheelHandler {
	id: root
	signal step(int by)
	orientation: Qt.Vertical
	acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
	onWheel: e => { const by = notches.up(e); if (by) root.step(-by); }
	readonly property Notches notches: Notches { every: 40 }
}
