import QtQuick
import qs
import qs.door
import qs.seseragi

// The way into the lock: the windows disappear into the light of the wallpaper until only the
// wallpaper is left, exactly as in the lock's first frame. With less motion it is a plain fade.
Item {
	id: root
	property bool on: false
	// Which wallpaper, and its state (Living.wall).
	property var paper: null
	readonly property bool there: on || dusk.value > 0.002
	// Gone at once: the lock covers it now.
	function drop() { dusk.velocity = 0; dusk.value = 0; }
	Spring { id: dusk; to: root.on ? 1 : 0; feel: root.on ? [0.3, 0] : Water.calm; epsilon: 0.002 }
	Loader {
		id: sheet
		anchors.fill: parent
		active: root.there || flat.opacity > 0
		sourceComponent: Wall { paper: root.paper; theme: Theme.walls; frozen: true; whole: true; hidden: true }
	}
	Way {
		anchors.fill: parent
		visible: root.there && !Water.reduced && sheet.item !== null
		source: sheet.item?.picture ?? null; way: 1 - dusk.value
		sun: Qt.point(sheet.item?.disc.x ?? 0, sheet.item?.disc.y ?? 0)
		disc: sheet.item?.disc.r ?? 100
		glow: sheet.item?.disc.colour ?? Theme.accent
	}
	onOnChanged: if (on && Water.reduced) flat.melt(1); else flat.put(0)
	Door.Calm {
		id: flat; anchors.fill: parent; opacity: 0; visible: Water.reduced && opacity > 0
		ShaderEffectSource { anchors.fill: parent; sourceItem: sheet.item?.picture ?? null }
	}
}
