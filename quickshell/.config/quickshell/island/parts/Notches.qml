import QtQuick

// Turns a wheel or two fingers into whole steps, for whatever moves one at a time: a value, a
// month, a song. A wheel gives one for each notch, however quick they come, a touchpad one for
// each `every` pixels, so that it does not run away.
//
//     MouseArea { onWheel: e => { const by = notches.up(e); if (by) root.go(by); } Notches { id: notches } }
//
// up() is above 0 for up and below 0 for down, left() the same for sideways. A gesture that goes
// mostly the other way gives 0 and is passed on, so that a swipe still goes to the next widget.
QtObject {
	id: root
	property real every: 24
	// What it lies in, if that is a list. While that list is being scrolled the wheel goes on
	// scrolling it, instead of changing whatever has come under the pointer.
	property Item within: null

	function up(e: var): int { return take(e, fine(e).y, e.angleDelta.y, e.angleDelta.x); }
	function left(e: var): int { return take(e, fine(e).x, e.angleDelta.x, e.angleDelta.y); }
	// Qt gives pixels for a wheel as well. Only a gesture of the fingers has phases.
	function fine(e: var): point { return e.phase === Qt.NoScrollPhase ? Qt.point(0, 0) : e.pixelDelta; }

	// Private.
	property real sum: 0
	property double then: 0
	function scrolls(): bool {
		for (let i = within; i; i = i.parent) if (i.moving === true && i.contentY !== undefined) return true;
		return false;
	}
	function take(e: var, pixels: real, coarse: real, aside: real): int {
		e.accepted = coarse !== 0 && Math.abs(coarse) >= Math.abs(aside) && !scrolls();
		if (!e.accepted) return 0;
		const now = Date.now(), by = pixels ? pixels / every : coarse / 120;
		if (now - then > 300 || by * sum < 0) sum = 0;
		then = now;
		// A notch of a wheel may arrive as a hair less than a whole step.
		const whole = Math.trunc(sum + by + Math.sign(by) * 0.001);
		sum += by - whole;
		return whole;
	}
}
