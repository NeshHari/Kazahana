import QtQuick

// Draws a Foam's bubbles leaving their box and coming back: the box swells, and drops hang from
// it on necks that thin and tear. It is a Pool of the Foam's `home` and the bubbles near it.
// Put it under the bubbles, at 0, 0 of the item whose coordinates the Foam uses, in the
// colour of the box.
//
//     Spout { foam: strand; radius: 17; color: "#1e1e2e" }
Pool {
	id: root
	property Foam foam
	// The corners of the box. Fully round, unless you set it.
	property real radius: Math.min(foam?.home.width ?? 0, foam?.home.height ?? 0) / 2

	// Private.
	width: foam?.area.width ?? 0; height: foam?.area.height ?? 0
	visible: false
	radiusA: radius
	radiusB: b.width / 2; radiusC: c.width / 2; radiusD: d.width / 2; radiusE: e.width / 2; radiusF: f.width / 2
	readonly property rect none: Qt.rect(0, 0, 0, 0)
	function look() {
		const n = foam ? foam.till - foam.from + 1 : 0;
		if (n <= 0) { visible = false; return; }
		const near = [];
		let full = 0;
		for (let i = foam.from; i <= foam.till; i++) {
			const s = foam.at(i);
			// Only while it is still a drop. After that it is a bubble, with nothing under it.
			if (s.there > 0 && s.there < 0.62) { near.push(s); full += 1 - s.there; }
		}
		visible = near.length > 0;
		if (!visible) return;
		near.sort((x, y) => y.there - x.there);
		const box = k => {
			const s = near[k];
			if (!s) return none;
			const r = s.r * 0.95 * Math.min(1, (0.62 - s.there) / 0.08);
			return Qt.rect(s.x - r, s.y - r, 2 * r, 2 * r);
		};
		const h = foam.home, more = Math.min(0.16, 0.035 * full), wide = h.width >= h.height;
		a = Qt.rect(
			h.x - (wide ? 0.4 * more * h.height : 0), h.y, h.width + (wide ? 0.8 * more * h.height : more * h.width),
			h.height * (wide ? 1 + more : 1)
		);
		reach = 4.4 * Math.min(h.width, h.height);
		b = box(0); c = box(1); d = box(2); e = box(3); f = box(4);
	}
	readonly property Connections heard: Connections { target: root.foam; function onStepsChanged() { root.look(); } }
	onFoamChanged: look()
}
