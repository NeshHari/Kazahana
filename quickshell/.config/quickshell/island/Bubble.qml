import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.seseragi
import qs.parts
import "seseragi/water.mjs" as Motion

// The tile that is dragged, as a ball of something thick. Let go, it goes on as the hand went,
// slows down, sinks onto its place while it still moves, and runs out into the shape of its window
// (Ooze). What is dragged and where to is in Carry.qml.
PanelWindow {
	id: root
	anchors { top: true; bottom: true; left: true; right: true }
	exclusionMode: ExclusionMode.Ignore
	WlrLayershell.layer: WlrLayer.Overlay
	WlrLayershell.namespace: "island-drag"
	WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
	mask: Region {}
	color: "transparent"
	visible: one.busy || two.busy || first.active || signalLevel.value > 0.002

	// Two, so that the next can be in the hand while one still runs out.
	property Ball hand: one
	Ball { id: one }
	Ball { id: two }
	// The graphics card needs a tenth of a second to get ready for the fluid. A hidden drop makes it do
	// that when the first tile is lifted, not when it lands.
	Ooze {
		id: first
		property bool done: false
		diameter: 2; ink: "transparent"; shine: "transparent"; shade: "transparent"
	}
	Connections {
		target: Carry
		function onHeldChanged() {
			if (!Carry.held) { root.hand.drop(); return; }
			if (Carry.again && root.hand.phase !== "") { root.hand.gather(); return; }
			if (root.hand.phase !== "") root.hand = root.hand === one ? two : one;
			root.hand.take();
			if (!first.done) { first.done = true; first.start(0); }
		}
		function onImageChanged() { if (Carry.held && Carry.image) root.hand.picture = Carry.image; }
		function onTargetChanged() { if (Carry.held) root.hand.dest = Carry.target; }
	}

	component Ball: Item {
		id: ball
		anchors.fill: parent
		// "" while idle, then "held", "falling" until it touches, "sinking" until its window is in place.
		property string phase: ""
		property bool letting: false
		z: root.hand === ball ? 1 : 0
		property string picture: ""
		property rect start
		property rect dest
		readonly property bool busy: (phase !== "" && ready) || cover.value > 0.002
		readonly property bool held: phase === "held"
		// The place it was lifted from is covered while it is held, and let go over another place until xmonad
		// has moved its window there. It reads `phase` itself: over `held` it would be false for a moment.
		readonly property bool covers: phase === "held"
			|| phase !== "" && root.hand === ball && !Carry.moved && (dest.x !== start.x || dest.y !== start.y)
		readonly property bool ready: shot.status === Image.Ready
		readonly property bool wobbling: wobble.active
		readonly property point at: Qt.point(cx.value, cy.value)
		readonly property real shown: ready ? cover.value : 0
		// By the time it touches it fits its place, even a very narrow one.
		readonly property real whole: Math.min(296, Math.max(152, Math.min(start.width, start.height) * 0.46))
		readonly property real fits: Math.min(whole, dest.width, dest.height)
		readonly property real down: smooth((1 - high.value) / (1 - low))
		readonly property real diameter: whole + (fits - whole) * down
		// How low it is when it touches.
		readonly property real low: 0.35
		function smooth(x: real): real { const t = Math.max(0, Math.min(1, x)); return t * t * (3 - 2 * t); }

		function take() {
			ooze.stop(); waited = 2;
			picture = Carry.image;
			start = Carry.source; dest = Carry.target;
			phase = "held";
			wobble.still();
			lift.from(0); high.from(1); sink.from(0); cling.from(1);
			cx.from(Carry.pointer.x); cy.from(Carry.pointer.y);
		}
		// Grabbed again before it lay flat: the same ball draws itself together again, from as far as it
		// had run out.
		function gather() {
			const wide = ooze.active ? 2 * ooze.form[2] : diameter, side = Math.min(dest.width, dest.height);
			const drawn = phase === "falling" ? lift.value : side > fits ? Math.max(0, Math.min(1, (side - wide) / (side - fits))) : 1;
			ooze.stop(); waited = 2;
			start = Carry.source; dest = Carry.target;
			phase = "held";
			lift.from(drawn); sink.from(0); cover.from(1); veil.from(0); cling.from(0);
		}
		function drop() {
			if (phase !== "held") return;
			dest = Carry.target;
			// Its picture never came, or motion is reduced: nothing will cover the window.
			if (!ready || Water.reduced) { end(); covered(); return; }
			// Grabbed again and let go at once, it may be low already: `letting` makes it touch with the next
			// step, and not in the middle of this change.
			letting = true; phase = "falling"; letting = false;
			veil.from(1);
			waited = 0;
			wobble.free();
			cx.push(Carry.thrown.x - cx.velocity); cy.push(Carry.thrown.y - cy.velocity);
		}
		// xmonad puts the window there once its cover is on the screen. The first frame may have been begun
		// before the cover was up; the second one has it.
		property int waited: 2
		Connections {
			target: ball.waited < 2 ? ball.Window.window : null
			function onFrameSwapped() { if (++ball.waited === 2) ball.covered(); }
		}
		function covered() {
			waited = 2;
			const s = root.screen, x = dest.x + dest.width / 2, y = dest.y + dest.height / 2;
			if (x >= s.x && x < s.x + s.width && y >= s.y && y < s.y + s.height) Carry.covered();
		}
		// It need not arrive first: it touches as soon as it is low and over its place, still moving, and
		// the fluid takes on what is left of its speed.
		function touch() {
			if (letting || phase !== "falling" || high.value > low) return;
			// Let go at once, it is still drawing itself together. The fluid begins round, so it waits for that.
			if (lift.value < 0.95) return;
			if (high.value > 0.02 && Math.hypot(cx.value - cx.to, cy.value - cy.to) > diameter * 0.4) return;
			phase = "sinking";
			ooze.lean = Qt.point(cx.velocity, cy.velocity);
			// The fluid begins with the ball's present stretch, in its direction. The rest of its sway fades.
			const angle = Math.atan2(wobble.drawn.y, wobble.drawn.x) / 2, by = Math.hypot(wobble.drawn.x, wobble.drawn.y);
			ooze.drawn = Qt.point(by * Math.cos(angle), by * Math.sin(angle));
			ooze.touch(Math.hypot(cx.velocity, cy.velocity));
			// From here on the fluid covers what it has not reached.
			veil.from(0);
			if (!ooze.active) end();
		}
		// The ball is out of sight, so all its springs stop.
		function end() {
			phase = ""; picture = "";
			for (const s of [lift, high, sink, cling, veil, cx, cy]) s.from(s.to);
			wobble.still();
		}

		Spring { id: lift; to: ball.phase !== "" && ball.ready ? 1 : 0; epsilon: 0.001; feel: Water.calm; onValueChanged: ball.touch() }
		// How high it is over the desktop. It comes down when it is let go.
		Spring { id: high; to: ball.held || ball.phase === "" ? 1 : 0; epsilon: 0.001; feel: Water.calm; onValueChanged: ball.touch() }
		Spring { id: sink; to: ball.phase === "sinking" ? 1 : 0; epsilon: 0.001; feel: Water.snap }
		// Over the place it left, and over the window that waits where it lands.
		Spring { id: cover; to: ball.covers && ball.ready ? 1 : 0; epsilon: 0.001; feel: ball.held ? Water.snap : Water.calm }
		Spring { id: veil; to: ball.phase === "falling" ? 1 : 0; epsilon: 0.001; feel: Water.snap }
		// It goes with the hand, and then on by itself, slowed as if by something thick.
		Spring {
			id: cx
			to: ball.held ? Carry.pointer.x : ball.dest.x + ball.dest.width / 2
			feel: ball.held ? Water.snap : Water.honey
			follow: ball.held
			onValueChanged: ball.touch()
			onVelocityChanged: wobble.wake()
		}
		Spring {
			id: cy
			to: ball.held ? Carry.pointer.y : ball.dest.y + ball.dest.height / 2
			feel: ball.held ? Water.snap : Water.honey
			follow: ball.held
			onValueChanged: ball.touch()
			onVelocityChanged: wobble.wake()
		}
		// How much still sticks to the place it was lifted from.
		Spring { id: cling; to: ball.ready ? 0 : 1; epsilon: 0.002; feel: [0.8, 0] }

		// Its body lags behind the hand, and swings on where that stops: WOBBLE in water.mjs. Values are in
		// radii of the ball. Let go, it only gets round again.
		QtObject {
			id: wobble
			property point sway
			property point drawn
			property point pear
			property bool active: false
			readonly property var state: Motion.wobble()
			function wake() {
				if (active || !ball.held || Water.reduced || Math.hypot(cx.velocity, cy.velocity) < 2) return;
				active = true;
				Water.add(wobble);
			}
			function free() { Motion.wobbleFree(state); }
			function still() { Motion.wobbleRound(state); show(); }
			function show() {
				sway = Qt.point(state[0], state[1]);
				drawn = Qt.point(state[2], state[3]);
				pear = Qt.point(state[4], state[5]);
			}
			function advance(dt: real): bool {
				if (ball.held) Motion.wobbleStep(state, cx.velocity, cy.velocity, dt);
				else Motion.wobbleFreed(state, dt);
				if (Water.reduced || Motion.wobbleStill(state)) { still(); active = false; return false; }
				show();
				return true;
			}
			Component.onDestruction: Water.forget(wobble)
		}
		readonly property real stretch: held ? Math.min(0.14, Math.hypot(cx.velocity, cy.velocity) / 15000) : 0
		readonly property real mix: Math.max(0, Math.min(1, lift.value))
		// The corners pull in before the body contracts.
		readonly property real round: 1 - Math.pow(1 - mix, 2)
		readonly property real ballX: Math.max(1, start.width * (1 - mix) + diameter * mix)
		readonly property real ballY: Math.max(1, start.height * (1 - mix) + diameter * mix)
		// While it fades over the fluid, it takes the fluid's width and position.
		readonly property bool sinking: phase === "sinking" && ooze.active
		readonly property real ran: sinking
			? Math.min(2 * Math.sqrt(ooze.form[2] * ooze.form[11]), Math.max(fits, Math.min(dest.width, dest.height)))
			: 0
		readonly property real sizeX: Math.max(ballX, ran)
		readonly property real sizeY: Math.max(ballY, ran)
		// And stretched as far, in the same direction.
		readonly property real longer: sinking && ran > ballX - 1 ? Math.sqrt(ooze.form[2] / ooze.form[11]) - 1 : 0
		readonly property point drawn: sinking
			? Qt.point(longer * (2 * ooze.form[12] * ooze.form[12] - 1), longer * 2 * ooze.form[12] * ooze.form[13])
			: wobble.drawn
		readonly property real homeX: start.x + start.width / 2 - root.screen.x
		readonly property real homeY: start.y + start.height / 2 - root.screen.y
		// How far its rim is from the hand at an angle, counting only where it bulges outwards.
		function rim(a: real): real {
			const w = wobble,
				by = w.sway.x * Math.cos(a) + w.sway.y * Math.sin(a) + w.drawn.x * Math.cos(2 * a) + w.drawn.y * Math.sin(2 * a)
					+ w.pear.x * Math.cos(3 * a) + w.pear.y * Math.sin(3 * a);
			return diameter / 2 * (1 + Math.max(0, by) * mix);
		}
		// How far its mass is from the hand.
		readonly property real swayX: wobble.sway.x * diameter / 2 * mix
		readonly property real swayY: wobble.sway.y * diameter / 2 * mix
		readonly property real px: homeX * (1 - mix) + mix * (cx.value - root.screen.x)
		readonly property real py: homeY * (1 - mix) + mix * (cy.value - root.screen.y)
		// The foot it keeps where it was: smaller the farther it is drawn away, and pulled along a little
		// before it lets go.
		readonly property real away: Math.hypot(px - homeX, py - homeY)
		readonly property real foot: held ? 0.66 * diameter * smooth(cling.value * 2) * (1 - smooth(away / (2.6 * diameter))) : 0
		readonly property real footX: homeX + (px - homeX) * 0.12
		readonly property real footY: homeY + (py - homeY) * 0.12

		// Covers the place the window was taken from. The layout keeps that place until the drop.
		Rectangle {
			x: ball.start.x - root.screen.x; y: ball.start.y - root.screen.y
			width: ball.start.width; height: ball.start.height; radius: 10
			color: Theme.base; opacity: cover.value
			border { width: 2; color: Theme.line }
		}
		Rectangle {
			x: ball.dest.x - root.screen.x; y: ball.dest.y - root.screen.y
			width: ball.dest.width; height: ball.dest.height; radius: 10
			color: Theme.base; opacity: veil.value
		}
		// The picture's aspect, which may differ from that of the new place.
		readonly property real aspect: shot.implicitWidth > 0 && shot.implicitHeight > 0 ? shot.implicitWidth / shot.implicitHeight : 1
		Image { id: shot; visible: false; cache: false; source: ball.picture }
		Ooze {
			id: ooze
			x: ball.px + ball.swayX - width / 2; y: ball.py + ball.swayY - height / 2
			diameter: ball.fits
			ink: Theme.alpha(Theme.accent, Theme.lightTheme ? 0.34 : 0.44); shine: Theme.alpha("white", 0.7)
			shade: Theme.lightTheme ? Theme.alpha(Theme.accent, 0.4) : "#000000"
			bare: Theme.base
			picture: ball.ready ? shot : null
			basin: Qt.rect(ball.dest.x - root.screen.x - x, ball.dest.y - root.screen.y - y, ball.dest.width, ball.dest.height)
			// In a place of another shape the picture keeps its own proportions, and begins where the
			// window begins, since most windows have their content there.
			readonly property real tall: Math.max(basin.height, basin.width / ball.aspect)
			pictureRect: Qt.rect(basin.x, basin.y, tall * ball.aspect, tall)
			onActiveChanged: if (!active && ball.phase === "sinking") ball.end()
		}
		Rectangle {
			x: ball.dest.x - root.screen.x; y: ball.dest.y - root.screen.y
			width: ball.dest.width; height: ball.dest.height; radius: 11
			color: Theme.alpha(Theme.accent, 0.18)
			border { width: 4; color: Theme.accent }
			visible: ball.ready && opacity > 0
			opacity: ball.phase === "" ? 0 : ball.mix * (1 - ball.down)
		}
		Item {
			x: ball.px - width / 2 + (ball.sinking ? ooze.form[0] - ooze.width / 2 : 0)
			y: ball.py - height / 2 + (ball.sinking ? ooze.form[1] - ooze.height / 2 : 0)
			width: ball.sizeX; height: ball.sizeY
			visible: ball.ready && ball.phase !== "" && opacity > 0
			opacity: 1 - ball.smooth(sink.value)
			Pool {
				// Only what it still holds on to: the foot and the neck. As much of the ball is in it as stays
				// hidden under the ball, however that wobbles.
				visible: ball.foot > 4
				readonly property real less: 0.5 * (
					Math.hypot(wobble.drawn.x, wobble.drawn.y) + Math.hypot(wobble.pear.x, wobble.pear.y)
				) * ball.mix
				readonly property real l: Math.min(0, ball.footX - ball.foot / 2 - parent.x) - 48
				readonly property real t: Math.min(0, ball.footY - ball.foot / 2 - parent.y) - 48
				x: l; y: t
				width: Math.max(parent.width, ball.footX + ball.foot / 2 - parent.x) + 48 - l
				height: Math.max(parent.height, ball.footY + ball.foot / 2 - parent.y) + 48 - t
				a: Qt.rect(
					ball.swayX + parent.width * less - l, ball.swayY + parent.height * less - t, parent.width * (1 - 2 * less),
					parent.height * (1 - 2 * less)
				)
				radiusA: Math.min(a.width, a.height) / 2 * ball.round + 14 * (1 - ball.round)
				b: Qt.rect(ball.footX - ball.foot / 2 - parent.x - l, ball.footY - ball.foot / 2 - parent.y - t, ball.foot, ball.foot)
				radiusB: ball.foot / 2
				reach: ball.diameter * 1.6
				edge: Theme.alpha(Theme.accent, 0.55)
				color: Water.mix(Theme.base, Theme.accent, 0.3)
				shade: Theme.alpha(lens.shadow, lens.shadow.a * lens.held)
				shadeSize: lens.shadeSize; shadeDrop: lens.shadeDrop
			}
			ShaderEffect {
				id: lens
				// Room for its shadow and its wobble.
				readonly property real room: 52 + ball.diameter * 0.26
				anchors { fill: parent; margins: -room }
				readonly property size body: Qt.size(parent.width, parent.height)
				readonly property point sway: Qt.point(ball.swayX, ball.swayY)
				readonly property point drawn: Qt.point(ball.drawn.x * ball.mix, ball.drawn.y * ball.mix)
				readonly property point pear: Qt.point(wobble.pear.x * ball.mix, wobble.pear.y * ball.mix)
				// While there is a foot, the Pool above draws the shadow.
				readonly property real held: Math.min(1, Math.max(0, ball.foot - 4) / 40)
				readonly property color shadow: Theme.lightTheme ? Theme.alpha(Theme.accent, 0.4) : Qt.rgba(0, 0, 0, 0.5)
				readonly property color shade: Theme.alpha(shadow, shadow.a * (1 - held))
				readonly property real shadeSize: 36 - 20 * ball.down
				readonly property real shadeDrop: 12 - 9 * ball.down
				readonly property color edge: Theme.alpha(Theme.accent, 0.55)
				property var picture: shot
				readonly property real roundness: ball.round
				readonly property size area: Qt.size(width, height)
				readonly property real shape: body.width / body.height / ball.aspect
				// Held, it shows the middle of its picture. By the time it touches, the picture is where it is in
				// the fluid and as large (ooze.frag), so that the two match while one fades over the other.
				readonly property real settled: ball.down
				readonly property rect seen: ooze.pictureRect
				readonly property real gather: 1
					+ (Math.max(1, Math.min(seen.width, seen.height) / ball.fits) - 1) * (ball.sinking ? ooze.form[7] : 1)
				readonly property real drawnIn: Math.min(1, (gather - 1) * 2)
				readonly property real larger: 1 + (gather - 1) * drawnIn
				readonly property real midX: ((ball.sinking ? ooze.form[0] : ooze.width / 2) - seen.x) / seen.width
				readonly property real midY: ((ball.sinking ? ooze.form[1] : ooze.height / 2) - seen.y) / seen.height
				readonly property point midst: Qt.point(
					0.5 + (midX - 0.5) * (1 - drawnIn) * settled, 0.5 + (midY - 0.5) * (1 - drawnIn) * settled
				)
				readonly property point fit: Qt.point(
					Math.min(1, shape) * (1 - settled) + body.width * larger / seen.width * settled,
					Math.min(1, 1 / shape) * (1 - settled) + body.height * larger / seen.height * settled
				)
				readonly property color tint: Theme.accent
				vertexShader: Qt.resolvedUrl("seseragi/shaders/plain.vert.qsb")
				fragmentShader: Qt.resolvedUrl("seseragi/shaders/lens.frag.qsb")
			}
		}
	}

	Loader {
		active: Quickshell.env("ISLAND_FRAMES") === "1"
		x: 18; y: 86
		sourceComponent: Frames { what: "bubble"; moving: [one, two].some(b => b.phase !== "" && (!b.held || b.wobbling)) }
	}

	Spring { id: signalLevel; to: Carry.flashing ? 1 : 0; feel: Water.snap; epsilon: 0.001 }
	Spring { id: travel; to: Carry.flashing ? 1 : 0; feel: Water.drop; epsilon: 0.001 }
	Arrow {
		readonly property real radians: bearing*Math.PI/180
		readonly property bool key: !Carry.token
		readonly property real offset: key ? (travel.value-1)*70 : root.hand.rim(radians) + 38
		readonly property var output: Desk.screens.find(s => Carry.pointer.x >= s.x && Carry.pointer.x < s.x+s.w &&
			Carry.pointer.y >= s.y && Carry.pointer.y < s.y+s.h)
		function place(pos, delta, origin, extent) {
			return key || !output ? pos + delta : Math.max(origin + 30, Math.min(origin + extent - 30, pos + delta));
		}
		x: place(key ? Carry.cue.x : root.hand.at.x, offset*Math.cos(radians), output?.x, output?.w) - root.screen.x
		y: place(key ? Carry.cue.y : root.hand.at.y, offset*Math.sin(radians), output?.y, output?.h) - root.screen.y
		opacity: key ? signalLevel.value : Math.max(0, (root.hand.mix-0.55)/0.45) * root.hand.shown
		bearing: Carry.bearing
		pull: key ? Math.abs(travel.velocity)*12 : 500*root.hand.stretch
		ink: Theme.accent; glass: Theme.alpha(Theme.base,0.92); rim: Theme.alpha(Theme.text,0.65)
	}
}
