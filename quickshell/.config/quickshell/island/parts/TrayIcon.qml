import QtQuick
import Quickshell
import qs
import "../signs.mjs" as Row

// The icon of a program in the tray, or the island's own sign for one if there is none to be found.
//   TrayIcon { width: 17; height: 17; icon: item.icon; ink: Theme.soft }
Clip {
	id: root
	property string icon: ""
	property color ink: Theme.soft
	readonly property var places: Row.icons(icon, name => Quickshell.hasThemeIcon(name))
	property int at: 0
	onPlacesChanged: at = 0
	Photo {
		id: photo
		anchors.fill: parent
		fillMode: Image.PreserveAspectFit
		source: root.places[root.at] ?? ""
		onStatusChanged: if (status === Image.Error) Qt.callLater(root.next, source.toString())
	}
	function next(failed: string) { if (photo.status === Image.Error && photo.source.toString() === failed) at++; }
	readonly property bool bare: at >= places.length
	Symbol { anchors.centerIn: parent; visible: root.bare; text: "widgets"; size: root.height; color: root.ink }
}
