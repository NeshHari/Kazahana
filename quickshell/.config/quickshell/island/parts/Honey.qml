import QtQuick
import qs
import qs.seseragi
import qs.seseragi.effects

// The highlight under a group of buttons, one for all of them: it runs from one to the next like
// honey, instead of going out here and on there. It lies behind them.
//
//     Honey { id: near; anchors.fill: buttons }
//     Row { id: buttons; Button { honey: near; … } Button { honey: near; … } }
//
// Where one of them is chosen, a second highlight lies under that one. The Button draws its glow and
// keeps its text readable wherever the highlight is:
//
//     Honey { id: picked; anchors.fill: buttons }
//     Button { honey: near; choice: picked; chosen: … }
//
// In a list whose selection the keys move, say which row it is:
//
//     Honey { under: list.currentItem; colour: Theme.picked }
//
// Its parent has to contain the buttons, at any depth. It follows whatever moves in between,
// scrolling too, and shrinks with a button that is pressed. Further than `leap` buttons, or from a
// row that has been scrolled out of sight, it does not run: it goes out here and comes on there.
// Text of your own that lies on the accent goes into `Inked`.
//
// Where the chosen one is the hero of its view (Hero.qml), `hero: true` lets the highlight run to the
// accent's companion and glow. While it moves, any highlight in the accent trails the companion.
//
// How it moves and looks on the way is in seseragi/Pour.qml. At rest it is a plain rounded box,
// and nothing is drawn again.
Item {
	id: root
	// The item it lies under. Null sends it away.
	property Item under: null
	property color colour: Theme.hover
	property real radius: under?.radius ?? Theme.round.inner
	property bool hero: false
	// How strongly it glows. 0 is not at all.
	property real glow: hero && colour.a === 1 ? Theme.glow : 0
	property real leap: 6
	// For a highlight that follows the pointer over a list: a jump is counted from where it still is, not from the row
	// it was on its way to, so that it never runs far behind.
	property bool brisk: false
	readonly property bool moving: pour.moving

	// A button calls over() when the pointer comes and off() when it goes. off() waits a little, so
	// that across the gap between two buttons the second takes the highlight from the first.
	function over(item: Item, lit: color) {
		gone.stop();
		if (item !== under) wear();
		colour = lit; under = item;
	}
	function off(item: Item) { if (under === item) gone.restart(); }
	Timer { id: gone; interval: 90; onTriggered: root.under = null }

	// Where an item is, seen from here. Unlike mapFromItem, a binding on this updates when anything on
	// the way moves.
	function place(item: Item): point {
		let x = -root.x, y = -root.y;
		for (let i = item; i && i !== root.parent; i = i.parent) { x += i.x; y += i.y; }
		return Qt.point(x, y);
	}
	// An item's opacity times that of everything it lies in, so that its background fades with its row.
	function seen(item: Item): real {
		let o = 1;
		for (let i = item; i && i !== root.parent; i = i.parent) o *= i.opacity;
		return o;
	}
	// Where the buttons put their backgrounds, below the highlight.
	readonly property alias plates: plates
	Item { id: plates; anchors.fill: parent }
	// The highlight itself, for Inked, which has to know where it is.
	readonly property alias pour: pour

	// Private.
	// A hidden button in a visible group has no highlight under it.
	readonly property bool lies: under !== null && under.visible
	readonly property rect now: {
		if (!under) return Qt.rect(0, 0, 0, 0);
		const p = place(under), s = under.scale, w = under.width * s, h = under.height * s;
		return Qt.rect(p.x + (under.width - w) / 2, p.y + (under.height - h) / 2, w, h);
	}
	property Item had: null
	// The items it has come from on this run. It stays inside the area of these and the goal, wherever
	// they are by now: they may move in the moment one of them is chosen.
	property list<Item> starts
	readonly property rect within: {
		if (!starts.length || !under) return Qt.rect(0, 0, 0, 0);
		// Not from `now`, which may still be the last item's.
		const o = place(under);
		let l = o.x, t = o.y, r = l + under.width, b = t + under.height;
		for (let i = 0; i < starts.length; i++) {
			const s = starts[i];
			if (!s) return Qt.rect(0, 0, 0, 0);
			const p = place(s);
			l = Math.min(l, p.x); t = Math.min(t, p.y); r = Math.max(r, p.x + s.width); b = Math.max(b, p.y + s.height);
		}
		return Qt.rect(l, t, r - l, b - t);
	}
	property color was: colour
	// The colour at its far end: the companion, for a hero.
	readonly property color far: hero && ours && !(Theme.gilt && colour.a < 1) ? Theme.alpha(Theme.companion, colour.a) : colour
	// Whether it has the accent. Only a hero needs to know, and one that moves: there are hundreds of these, and an accent
	// that fades would ask all of them in every frame.
	readonly property bool ours: (hero || pour.moving) && [Theme.accent, Theme.mark, Theme.dye].some(
		c => Math.abs(c.r - colour.r) + Math.abs(c.g - colour.g) + Math.abs(c.b - colour.b) < 0.02
	)
	property color wasFar: far
	// Just made, or shown again: it is there at once.
	property bool fresh: true
	function wear() { was = Water.mix(was, colour, dyed.value); wasFar = Water.mix(wasFar, far, dyed.value); dyed.from(0); }
	// Whether a list has scrolled it out of sight altogether.
	function hidden(item: Item): bool {
		if (!item) return false;
		let x = 0, y = 0;
		for (let i = item; i.parent && i !== root.parent; i = i.parent) {
			x += i.x; y += i.y;
			const p = i.parent;
			if (p.clip && (x >= p.width || y >= p.height || x + item.width <= 0 || y + item.height <= 0)) return true;
		}
		return false;
	}
	function from() {
		if (!had) starts = [];
		else if (!pour.moving) starts = [had];
		else if (starts.length && !starts.includes(had)) starts.push(had);
	}
	// Whatever changes together is one movement, whichever signal comes first.
	function look() {
		// While it is made or destroyed its springs may not exist.
		if (!pour?.jump || !dyed?.from) return;
		const it = under && under.visible ? under : null, r = radius;
		if (it) {
			const p = place(it), s = it.scale, w = it.width * s, h = it.height * s, x = p.x + (it.width - w) / 2,
				y = p.y + (it.height - h) / 2;
			if (it !== had) from();
			if (had && it !== had && !fresh) Sounds.moved(it);
			const late = brisk && pour.moving && pour.shown, dx = late ? pour.tailX - pour.tailW - x : pour.x - x,
				dy = late ? pour.tailY - pour.tailH - y : pour.y - y;
			if (it === had) pour.put(x, y, w, h, r);
			else if (hidden(had) || Math.abs(dx) > leap * Math.max(w, 44) || Math.abs(dy) > leap * Math.max(h, 24))
				pour.hop(x, y, w, h, r);
			else pour.go(x, y, w, h, r);
		} else if (had) pour.leave();
		had = it;
		if (fresh || !visible) { pour.jump(); dyed.from(1); }
	}
	onUnderChanged: look()
	onLiesChanged: look()
	onNowChanged: look()
	onRadiusChanged: look()
	onVisibleChanged: { fresh = true; look(); Qt.callLater(settle); }
	Component.onCompleted: { look(); Qt.callLater(settle); }
	function settle() { fresh = false; }

	Pour { id: pour; within: root.within; onMovingChanged: if (moving) root.used = true; else root.starts = [] }
	Spring { id: dyed; to: 1; feel: Water.snap; epsilon: 0.01 }
	Loader {
		active: root.glow > 0 && pour.shown && !pour.moving
		sourceComponent: Item {
			Item { id: box; x: pour.x; y: pour.y; width: pour.width; height: pour.height }
			Glow { of: box; radius: pour.radius; color: root.hero ? Theme.shine : root.colour; strength: root.glow; size: 7 }
		}
	}
	Rectangle {
		x: pour.x; y: pour.y; width: pour.width; height: pour.height; radius: Math.min(pour.radius, height / 2)
		color: root.colour; visible: pour.shown && !pour.moving
		gradient: root.hero ? both : null
		Gradient {
			id: both
			orientation: Gradient.Horizontal
			GradientStop { position: 0; color: root.colour }
			GradientStop { position: 1; color: root.far }
		}
	}
	// Where a wash cannot be in the accent, the accent goes round it as a line.
	Loader {
		active: Theme.gilt && root.colour.a < 1 && Qt.colorEqual(Qt.rgba(root.colour.r, root.colour.g, root.colour.b, 1), Theme.dye)
		sourceComponent: Rectangle {
			x: pour.x; y: pour.y; width: pour.width; height: pour.height; radius: Math.min(pour.radius, height / 2)
			color: "transparent"; border { width: 1.5; color: Theme.accent }
			opacity: pour.shown ? rim.value : 0; visible: opacity > 0
			Spring { id: rim; to: pour.shown && !pour.moving ? 1 : 0; feel: Water.still; epsilon: 0.004 }
		}
	}
	// Made the first time it moves, and kept.
	property bool used: false
	Loader {
		active: root.used
		sourceComponent: Poured {
			pour: root.pour
			visible: root.pour.shown && root.pour.moving
			color: root.colour
			was: root.was
			end: root.far
			wasEnd: root.wasFar
			trail: root.ours ? Theme.alpha(Theme.companion, root.colour.a) : root.colour
			dye: dyed.value
			glow: root.glow
		}
	}
}
