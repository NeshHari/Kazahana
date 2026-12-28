import QtQuick
import "water.mjs" as Motion

// A rounded box that is poured from one place to the next like honey: its front starts at
// once, its thick body follows slowly, and the liquid between them thins to a thread, tears
// and is drawn in. Poured draws it; Dipped draws the text it runs under.
//
//     Pour { id: light }
//     Poured { pour: light; color: "#cba6f7" }
//     MouseArea { onClicked: light.go(200, 10, 80, 30, 9) }
QtObject {
	id: root
	// The target box.
	property real x: 0
	property real y: 0
	property real width: 0
	property real height: 0
	property real radius: 0
	// How far it has grown, 0 to 1.
	property real there: 0
	readonly property bool shown: there > 0
	readonly property bool moving: active

	// Flow there. If nothing is shown yet, it grows there.
	function go(x: real, y: real, width: real, height: real, radius: real) { send(x, y, width, height, radius, false); }
	// Fade out here and in there, without the way between.
	function hop(x: real, y: real, width: real, height: real, radius: real) { send(x, y, width, height, radius, true); }
	// Its target has moved: move along at once, also halfway.
	function put(x: real, y: real, width: real, height: real, radius: real) {
		root.x = x; root.y = y; root.width = width; root.height = height; root.radius = radius;
		if (shown && !Water.reduced) form();
		if (active) about();
	}
	// A rectangle it stays inside on its way. Empty is no limit.
	property rect within
	onWithinChanged: if (active) { form(); about(); }
	// Shrink away in place.
	function leave() { away = false; goal = 0; wake(); }
	// Set its shape directly, for example from a finger. wide: its width when not stretched.
	// gone: how much of it has reached the front, from 0 (thick) to 1 (a thread).
	function hold(left: real, right: real, top: real, height: real, radius: real, wide: real, rightward: bool, gone: real) {
		Water.forget(root); active = false; away = false; there = goal = 1; pace[0] = 0;
		const w = Math.max(1, Math.min(wide, right - left)), behind = Math.max(0, right - left - w) * (rightward ? -1 : 1);
		Motion.honeyThere(at); at[4] = behind; at[2] = behind * (1 - Math.max(0, Math.min(1, gone)));
		root.x = rightward ? right - w : left; root.y = top; root.width = w; root.height = height; root.radius = radius;
		form();
		span = Qt.rect(left - 4, top - 4, right - left + 8, height + 8);
	}
	// Finish at once.
	function jump() { Water.forget(root); finish(); }

	// Private. The numbers of its shape, by the names the shaders read.
	property real headX: 0
	property real headY: 0
	property real headW: 0
	property real headH: 0
	property real headR: 0
	property real tailX: 0
	property real tailY: 0
	property real tailW: 0
	property real tailH: 0
	property real tailR: 0
	property real thread: 0
	property real reach: 0
	property real wideX: 0
	property real wideY: 0
	// Its opacity. Full at a third of `there`, so that it swells more than it fades in.
	readonly property real solid: Math.min(1, there * 3)
	// The area this movement can reach, set as it begins and when its target moves.
	property rect span
	property real goal: 0
	property bool away: false
	property bool active: false
	readonly property var at: Motion.honey()
	readonly property var pace: [0, 0, 0]
	readonly property var out: new Array(14).fill(0)

	function send(x: real, y: real, width: real, height: real, radius: real, over: bool) {
		const cx = root.x + root.width / 2, cy = root.y + root.height / 2;
		if (there < 0.1) { Motion.honeyThere(at); there = 0; pace[0] = 0; }
		else {
			Motion.honeySent(at, 0, cx - x - width / 2); Motion.honeySent(at, 1, cy - y - height / 2);
			Motion.honeySent(at, 2, root.width - width);
			Motion.honeySent(at, 3, root.height - height);
			Motion.honeySent(at, 4, root.radius - radius);
		}
		put(x, y, width, height, radius);
		away = over && there >= 0.1; goal = away ? 0 : 1; wake();
	}
	function form(moves = active) {
		const o = Motion.honeyForm(at, x + width / 2, y + height / 2, width, height, radius, there, out);
		headX = o[0]; headY = o[1]; headW = o[2]; headH = o[3]; headR = o[4];
		tailX = o[5]; tailY = o[6]; tailW = o[7]; tailH = o[8]; tailR = o[9]; thread = o[10]; reach = o[11]; wideX = o[12]; wideY = o[13];
		if (moves && within.width > 0) keep();
	}
	function keep() {
		const l = within.x, t = within.y, r = l + within.width, b = t + within.height;
		headW = Math.min(headW, (r - l) / 2); headX = Math.max(l + headW, Math.min(r - headW, headX));
		tailW = Math.min(tailW, (r - l) / 2); tailX = Math.max(l + tailW, Math.min(r - tailW, tailX));
		headH = Math.min(headH, (b - t) / 2); headY = Math.max(t + headH, Math.min(b - headH, headY));
		tailH = Math.min(tailH, (b - t) / 2); tailY = Math.max(t + tailH, Math.min(b - tailH, tailY));
	}
	function about() {
		// Sent back at full speed, it goes on a little first.
		const mx = 4 + 0.03 * Math.abs(at[1]), my = 4 + 0.03 * Math.abs(at[7]);
		const l = Math.min(x, headX - headW, tailX - tailW) - mx, t = Math.min(y, headY - headH, tailY - tailH) - my;
		span = Qt.rect(
			l, t, Math.max(x + width, headX + headW, tailX + tailW) + mx - l, Math.max(y + height, headY + headH, tailY + tailH) + my - t
		);
	}
	function wake() {
		if (Water.reduced) { jump(); return; }
		form(); about();
		if (active) return;
		if (there === goal && Motion.honeyStill(at)) { finish(); return; }
		active = true;
		// The first step at once, as Spring does.
		if (advance(Water.first())) Water.add(root);
	}
	function finish() {
		if (away) { away = false; goal = 1; }
		Motion.honeyThere(at); there = goal; pace[0] = 0; form(false);
		active = false;
	}
	function advance(dt: real): bool {
		if (Water.reduced) { finish(); return false; }
		// It shrinks faster than it grows, and fastest in a hop.
		Motion.step(there, pace[0], goal, away ? 0.12 : goal ? 0.26 : 0.24, 0, dt, pace);
		const t = pace[0]; pace[0] = pace[1];
		there = Math.max(0, Math.min(1, t));
		if (away) {
			if (there < 0.08) { away = false; goal = 1; there = 0.02; pace[0] = 0; Motion.honeyThere(at); }
		} else Motion.honeyStep(at, dt);
		if (!away && Motion.still(there, pace[0], goal, 0.01) && Motion.honeyStill(at)) { finish(); return false; }
		form();
		return true;
	}
	Component.onDestruction: Water.forget(root)
}
