import Quickshell
import QtQuick
import qs
import qs.door
import qs.seseragi

// Enaga on its twig, as a Perch asks for it. Only springs move it: no timer, and at rest no frame.
Item {
	id: root
	property Item of: null
	readonly property bool still: Water.reduced || Living.lowPower
	function begin() {
		// A bird that starts awake has no snow on its head. Where it snows, this puts it there.
		if (Enaga.snows) bird.shaken = false;
		bird.still();
		if (still) { rest(); return; }
		if (of.greets === "look") about.from(0);
		else if (of.greets === "nod") bird.nod(1.6);
		else if (!of.asleep) bird.land(0.4);
	}
	// Later, once every binding has updated: until then its springs have their old goals, and would
	// move after all.
	function rest() { if (still) Qt.callLater(() => { if (bird) bird.still(); }); }
	function says(): var {
		return {
			screen: Screen.name, asleep: bird.asleep, wake: bird.waking, snow: bird.snow, eyes: bird.eyes.x, moving: bird.moving,
			seen: visible && (parent?.opacity ?? 0) > 0, frames: seen.count
		};
	}
	Component.onCompleted: Enaga.made = [...Enaga.made, root]
	Component.onDestruction: Enaga.made = Enaga.made.filter(b => b !== root)

	// To one side, to the other, and to the front again.
	Spring { id: about; to: 1; value: 1; feel: [1.9, 0]; epsilon: 0.004 }

	// At this size its down and its edge would break up into single pixels, so it is painted larger
	// and scaled down. The layer keeps the result: a panel that moves does not paint it anew.
	readonly property real size: of?.size ?? 0.3
	readonly property real finer: Screen.devicePixelRatio > 1.7 ? 2 : 3
	component Fine: Item {
		default property alias inner: feet.data
		readonly property real unit: root.size * root.finer
		x: -112 * root.size; y: -180 * root.size; width: 248 * unit; height: 252 * unit
		scale: 1 / root.finer; transformOrigin: Item.TopLeft
		layer { enabled: true; smooth: true; mipmap: true }
		Item { id: feet; x: 112 * parent.unit; y: 180 * parent.unit }
	}
	Fine { parent: root.of?.behind ?? root; Item { id: rear } }
	Item {
		width: 1; height: 1; visible: (root.of?.twig.length ?? 0) > 0
		Limb {
			curve: root.of?.twig.length ? root.of.twig : [0, 0, 1, 0, 2, 0, 3, 0]
			thick: root.of?.thick ?? 3
			bark: Theme.mix(Theme.base, Theme.text, 0.42)
		}
	}
	Fine {
		Bird {
			id: bird
			size: parent.parent.unit; rear: rear
			mood: root.of?.asleep ? "asleep" : "awake"; capped: Enaga.snows
			light: Theme.lightTheme; lit: 1; sun: root.of?.sun ?? Qt.point(0, -1); glow: root.of?.glow ?? Theme.accent
			strength: root.of?.strength ?? 0; keyLight: glow
			eyes: Qt.point(about.moving ? -0.9 * Math.sin(2 * Math.PI * about.value) : 0, 0)
			onMoodChanged: root.rest()
		}
	}
	// ISLAND_ENAGA_FRAMES=1: how many frames its window showed, for the check that at rest there are none.
	QtObject { id: seen; property int count: 0 }
	Connections { target: Quickshell.env("ISLAND_ENAGA_FRAMES") ? root.Window.window : null; function onFrameSwapped() { seen.count++; } }
}
