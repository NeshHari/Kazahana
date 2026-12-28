import QtQuick
import qs

// A picture from a file or a program's icon, loaded at the resolution it is shown at, so that it
// is sharp on every screen and takes no more memory than it needs. `shown` is its largest size: set
// it where the width moves or is not known yet, or the picture is loaded again at every step.
//   Clip { width: 206; height: 112; Photo { anchors.fill: parent; source: Said.uri(path) } }
Image {
	id: root
	property size shown: Qt.size(width, height)
	readonly property real dots: Dots.of(root)
	sourceSize: Qt.size(Math.ceil(shown.width * dots), Math.ceil(shown.height * dots))
	asynchronous: true
	// Fills its place. PreserveAspectFit shows the whole picture instead.
	fillMode: Image.PreserveAspectCrop
}
