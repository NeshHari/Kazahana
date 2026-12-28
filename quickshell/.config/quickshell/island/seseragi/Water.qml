pragma Singleton

import QtQuick
import "water.mjs" as Motion

// What every part shares: one clock, which stops while nothing moves, and the named
// characters.
//
//     Spring { to: open ? 600 : 200; feel: Water.drop }
//     Component.onCompleted: Water.speed = 0.1
QtObject {
	id: root

	// [seconds to settle, overshoot as a share of the distance], from water.mjs.
	readonly property var still: Motion.FEELS.still   // text, colour, opacity
	readonly property var calm: Motion.FEELS.calm     // large things
	readonly property var flow: Motion.FEELS.flow     // most things
	readonly property var drop: Motion.FEELS.drop     // small things that land
	readonly property var snap: Motion.FEELS.snap     // under a finger
	readonly property var honey: Motion.FEELS.honey   // thick liquid

	// No motion, for people it makes sick: everything goes to its target at once.
	property bool reduced: false
	// Below 1 is slow motion, to look closely.
	property real speed: 1

	// Mixes two colours, `part` from 0 to 1. In OKLab, so that the middle is neither duller nor
	// darker than both.
	function mix(from: color, to: color, part: real): color {
		const c = Motion.blend([from.r, from.g, from.b, from.a], [to.r, to.g, to.b, to.a], part);
		return Qt.rgba(c[0], c[1], c[2], c[3]);
	}

	// How many parts are moving.
	property int moving: 0
	// How many of them only the wallpaper shows: nothing waits for those.
	property int behind: 0
	// After each step, with its length in seconds.
	signal ticked(real dt)

	// What the parts themselves use.

	// Logs a mistake in the use of a part, each only once.
	property var said: []
	function complain(who: string, what: string) {
		const text = "seseragi: " + who + ": " + what;
		if (said.includes(text)) return;
		said.push(text);
		console.warn(text);
	}
	// Whether `feel` is a valid character. With an invalid one a part goes straight to its target.
	function sound(who: string, feel: var): bool {
		const what = Motion.wrong(feel);
		if (what) complain(who, what);
		return !what;
	}

	property var springs: []
	// How many steps the clock has made.
	property int steps: 0

	function add(s) {
		springs.push(s);
		moving = springs.length;
	}
	// For a part that is destroyed, perhaps in the middle of a tick: its place stays empty until
	// the tick is over.
	function forget(s) {
		for (let i = springs.length - 1; i >= 0; i--) if (springs[i] === s) springs[i] = null;
	}
	function tick(seconds: real) {
		const dt = seconds * speed, all = springs, n = all.length;
		// Moving one can remove others or add new ones, so the list itself is
		// only tidied afterwards. New ones have had their first step already.
		for (let i = 0; i < n; i++) {
			const s = all[i];
			if (!s) continue;
			let more = false;
			// One that fails must not stop the rest, nor fail again every frame.
			try { more = s.advance(dt); } catch (e) { console.warn("seseragi: a spring was dropped:", e); if (s.active) s.active = false; }
			if (!more) all[i] = null;
		}
		let kept = 0;
		for (let i = 0; i < all.length; i++) if (all[i]) all[kept++] = all[i];
		all.length = kept;
		moving = kept;
		steps++;
		ticked(dt);
	}
	// The step a part makes as it wakes, before the clock has ticked.
	function first(): real { return Motion.first(pacer) * speed; }
	// Makes the steps even and skips a stall: see pace() in water.mjs.
	readonly property var pacer: Motion.pacer()
	readonly property FrameAnimation clock: FrameAnimation {
		running: root.moving > 0
		// Also as it stops: the first step of the next movement is made before the clock runs.
		onRunningChanged: Motion.rested(root.pacer)
		onTriggered: root.tick(Motion.pace(root.pacer, frameTime))
	}
}
