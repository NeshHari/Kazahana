import Quickshell
import QtQuick
import qs
import qs.door
import qs.seseragi

// The way from the lock to the desktop. It draws the lock's picture once more, exactly where
// the lock stopped, and goes on from there: the bird takes off, the windows appear through the
// light of the wallpaper, and the bird flies home into the island. It takes no key and no click.
//
//   prepare()     load it ahead of time; nothing is drawn yet
//   begin(state)  show the lock's state (Door.state())
//   go()          the lock has let go: play the rest
//   over()        signal: it has finished
Item {
	id: root
	property point home: Qt.point(width / 2, 24)
	readonly property bool there: copy.item !== null
	// This copy's wallpaper, for the desktop's own to take its state from (Backdrop.unlocked).
	readonly property Item wall: up && going ? copy.item?.wall ?? null : null
	// Which wallpaper, until the lock has sent its state.
	property var paper: null
	// Loaded, including the wallpaper, which may be slow to read.
	readonly property bool ready: copy.item !== null && (copy.item.wall?.ready ?? true)
	// "up" is shown, "going" is on its way out.
	property bool up: false
	property bool going: false
	signal over()

	function prepare() {
		if (copy.active) return;
		copy.active = true;
		tell();
	}
	// Tells the bird where home is, or it would stay in the sky and be cut off there. This is called
	// again in begin(), because the scene may exist only once the lock has sent its wallpaper.
	function tell() {
		const scene = copy.item?.scene;
		if (!scene?.hold || scene.homing) return;
		scene.hold(); scene.home = Qt.binding(() => root.home);
	}
	// Draws it once so that the shaders are compiled (Opening.qml, "warming").
	function practise() { prepare(); up = true; }
	function begin(state: var) {
		if (going || plain !== !!state.plain || bare !== !!state.bare) rest();
		plain = !!state.plain; bare = !!state.bare;
		prepare();
		open.hold(); open.put(0, 0);
		copy.item.now = new Date(state.now);
		if (state.paper) copy.item.paper = state.paper;
		tell();
		if (!plain && !bare) copy.item.scene?.take(state);
		up = true;
	}
	function go() {
		if (!up || going) return;
		going = true;
		if (Water.reduced) { stage.melt(0); return; }
		const scene = plain ? null : copy.item?.scene;
		// Not earlier: `air` lifts the bird above the rest, and until now the layers must match the lock's.
		if (scene) { scene.air = sky; scene.release(); }
		open.release();
	}
	// Unloads everything.
	function rest() { up = false; going = false; stage.put(1); open.hold(); open.put(0, 0); copy.active = false; }
	property bool plain: false
	property bool bare: false
	// A window may learn a scale like 1.5 only after its first frame. The textures made for the
	// old scale are then rendered again.
	readonly property real dots: QsWindow.window?.devicePixelRatio ?? 1
	onDotsChanged: copy.item?.renew()

	Spring { id: open; to: 1; feel: [0.86, 0]; epsilon: 0.0015; onSettled: root.look() }
	// The bird gets home a little after the rest of the picture is gone.
	readonly property bool flying: !plain && (copy.item?.scene?.flying ?? false)
	onFlyingChanged: look()
	function look() { if (going && open.value === 1 && !flying) Qt.callLater(end); }
	function end() { if (going && open.value === 1) { rest(); over(); } }

	Door.Calm {
		id: stage
		onGone: { root.rest(); root.over(); }
		// The layer has exactly the window's pixels: 1067 units at a scale of 1.5 are 1601 of them,
		// not 1600.5. With any other size it would not line up with the lock's.
		anchors.fill: parent
		layer.textureSize: Qt.size(Math.round(root.width * root.dots), Math.round(root.height * root.dots))
		visible: root.up && open.value < 1
		// On from the first frame: creating the layer when the lock lets go would cause a stutter there.
		layer.enabled: root.up && !Water.reduced
		layer.effect: Way {
			way: open.value
			sun: copy.item?.sunAt ?? Qt.point(width / 2, height / 2)
			disc: Number(copy.item?.sunSize) || 100
			glow: copy.item?.wall?.disc.colour ?? Theme.accent
		}
		Loader {
			id: copy
			active: false
			width: root.width; height: root.height
			sourceComponent: Door {
				copy: true
				enabled: false
				plain: root.plain; bare: root.bare
				paper: root.paper
				talk: DoorTalk { open: true; there: true }
			}
		}
	}
	Item { id: sky; anchors.fill: parent; visible: root.up }
}
