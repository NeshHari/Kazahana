import QtQuick
import Quickshell
import Quickshell.Io
import qs.seseragi
import qs.shabon

// The wallpaper chooser: every wallpaper in a soap bubble (shabon in Japanese), over the whole
// screen, from when the "wallpapers" panel opens until the last bubble has gone back into the island.
//
// The bubbles are drawn in the window the bar already has under it (Bar.qml, veil). Every window
// compiles all shaders again, so in a new window the bubbles would freeze halfway out. So a new
// strand (shabon/Strand.qml, all the bubbles) is made ahead for each opening, while nothing moves.
// It is not drawn until then, and is thrown away afterwards with its pictures.
Scope {
	id: root
	readonly property bool wanted: Desk.panel === "wallpapers"
	property bool there: false
	property var strand: null
	// Only the bubbles and the wall, for a picture or a film of them: no words, no keys, no tick, no pointer.
	property bool plain: false
	// The strand that is still being made.
	property var coming: null
	// A strand dropped for another screen lives on for a moment and must not open too.
	Component {
		id: strands
		Strand {
			id: one
			open: root.wanted && root.there && root.strand === one
			plain: root.plain
			onGone: if (root.strand === one) Qt.callLater(root.ended)
		}
	}
	Item { id: owner }
	// Made for the screen in use now, and stays there even if the pointer moves to another.
	function make(now: bool) {
		const under = Activities.bar?.under;
		if (!under) return;
		if (coming && now) coming.forceCompletion();
		if (strand && strand.host !== under) drop();
		if (strand || coming) return;
		// The window is only its visual parent, not its owner. When a screen is unplugged its window is destroyed at
		// once, and children it owned would be destroyed while they still read each other.
		const one = strands.incubateObject(owner, { parent: under.contentItem, host: under }, now ? Qt.Synchronous : Qt.Asynchronous);
		if (one.status === Component.Ready) { strand = one.object; return; }
		coming = one;
		one.onStatusChanged = status => {
			if (status === Component.Loading) return;
			root.coming = null;
			root.strand = status === Component.Ready ? one.object : null;
		};
	}
	// One Ready for each window the bubbles may open in: it draws everything once ahead.
	property var readies: []
	readonly property var ready: readies.find(r => r?.host && r.host === Activities.bar?.under) ?? null
	Component { id: first; Ready { may: root.calm && host === Activities.bar?.under } }
	// Idle: the start is over, the wallpaper and the panels have warmed up (Backdrop.qml, Yutori), nothing moves or
	// is open, the screen is neither locked nor dark, and no window is fullscreen.
	readonly property bool calm: Yutori.begun && Yutori.may("bubbles") && Yutori.due.length === 0
		&& (Living.warmed > 0 || !Living.enabled || Living.lowPower) && !there && Water.moving === 0 && Desk.panel === ""
		&& Desk.covered === 0 && !Idle.away && !Idle.dark && !(Activities.bar?.covered ?? true)
	// Yutori is asked once for each window whether there is room for that.
	onCalmChanged: if (calm) Qt.callLater(prepare)
	property var asked: []
	function prepare() {
		const under = Activities.bar?.under;
		if (!calm || !under || asked.includes(under)) return;
		asked = [...asked.filter(u => u?.screen), under];
		if (Yutori.room()) readies = [...readies.filter(r => r?.host), first.createObject(under.contentItem, { host: under })];
	}
	Connections { target: Activities; function onBarChanged() { later.restart(); root.prepare(); } }
	// Where there is no room to spare it is made as it is opened.
	readonly property bool may: Yutori.may("bubbles")
	onMayChanged: if (may) later.restart()
	// Where memory is short all of it goes, unless the bubbles are out, and is drawn ahead anew once there is room.
	readonly property bool gives: Yutori.scarce && !there && !wanted
	onGivesChanged: if (gives) { coming?.forceCompletion(); drop(); readies.forEach(r => r?.destroy()); readies = []; asked = []; }
	function drop() {
		const old = strand;
		strand = null;
		if (!old) return;
		if (old.host?.guest === old) old.host.guest = null;
		old.destroy();
	}
	function ended() { if (wanted) return; there = false; drop(); later.restart(); }
	onWantedChanged: {
		if (!wanted || there) return;
		make(true);
		if (!strand) return;
		strand.host.guest = strand;
		there = true;
	}
	Connections {
		target: Quickshell
		function onScreensChanged() {
			if (!root.strand || root.strand.host && Quickshell.screens.includes(root.strand.host.screen)) return;
			const was = root.there;
			root.there = false; root.drop(); later.restart();
			if (was && root.wanted) Desk.close();
		}
	}
	Timer {
		id: later
		interval: 1000
		repeat: true
		running: true
		onTriggered: if (!root.may) stop()
		else if (!root.there && Water.moving === 0 && Desk.panel === "" && Activities.bar) { stop(); root.make(false); }
	}
	// For the checks.
	IpcHandler {
		target: "shabon"
		function state(): string { return JSON.stringify(root.there && root.strand ? root.strand.said() : { there: false }); }
		// How many of the steps were drawn ahead.
		function ready(): string { return (root.ready?.step ?? 0) + " of " + (root.ready?.things.length ?? 0); }
		function frames(): int { return root.strand?.counted.frames ?? 0; }
		function plain(on: bool): void { root.plain = on; }
	}
}
