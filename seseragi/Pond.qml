import QtQuick
import "water.mjs" as Motion

// A panel that takes the size of its content. When the content grows, shrinks or is
// replaced, the panel's size follows on a spring while the content stands still. It can open
// out of the button that was pressed (`seed`) and close back into it, and be reversed halfway.
//
//     Pond {
//         anchors { top: parent.top; horizontalCenter: parent.horizontalCenter }
//         stays: Item.Top; pad: 12; color: "#1e1e2e"
//         holds: many ? list : word
//         Column { id: list }
//         Text { id: word }
//     }
//
// Each item in it gives its size (implicitWidth, or else width) and the Pond positions it:
// set no anchors, x or y.
Item {
	id: root
	default property alias content: inside.data
	// The one that is shown; the others are hidden. With null the size stays as it was.
	property Item holds: inside.children[0] ?? null
	// The padding round it.
	property real pad: 0
	// A fixed size to animate to instead. 0 is the content's size.
	property real wide: 0
	property real high: 0
	// The size it is moving to, or has. The content may depend on these, never on width and height.
	readonly property real goalWidth: whole(wide > 0 ? wide : hadWidth > 0 ? hadWidth + 2 * pad : 0, shareX)
	readonly property real goalHeight: whole(high > 0 ? high : hadHeight > 0 ? hadHeight + 2 * pad : 0, shareY)
	// The point that stays still while the size changes. Use the one it is anchored by.
	property int stays: Item.TopLeft
	property real radius: 16
	property bool open: true
	// The box it opens out of and closes into, in its own coordinates. Without a width it grows
	// in place.
	property rect seed
	property real seedRadius: radius
	// The character of its size, and that of opening and closing.
	property var feel: [0.34, 0.004]
	property var opens: Motion.FEELS.open
	// When false, there is no motion.
	property bool flows: true
	// How far it is open, 0 to 1, with a slight overshoot.
	readonly property real shown: out.value
	// Its current outline, in its own coordinates, and its corner radius.
	readonly property rect body: seeded
		? Qt.rect(
			seed.x * (1 - shown), seed.y * (1 - shown), Math.max(0, seed.width + (width - seed.width) * shown),
			Math.max(0, seed.height + (height - seed.height) * shown)
		)
		: Qt.rect(less, less, Math.max(0, width - 2 * less), Math.max(0, height - 2 * less))
	readonly property real corner: seeded ? seedRadius + (radius - seedRadius) * Math.min(1, shown) : radius
	readonly property bool moving: out.moving || sideways.moving || downward.moving
	signal settled()

	// Whether it draws its surface. Turn it off to give `body` to a Pool of your own.
	property bool drawn: true
	property color color: "black"
	property color edge: "transparent"
	property color shade: "transparent"
	property real shadeSize: 24
	property real shadeDrop: 8
	// Up to ten more boxes of the same liquid, in its own coordinates, that merge with it and separate.
	property var others: []
	property real othersRadius: radius
	property real reach: 18

	// Go to the target at once.
	function jump() { out.from(out.to); fit(); }

	// Private.
	implicitWidth: sideways.value
	implicitHeight: downward.value
	readonly property real shareX: stays % 3 / 2
	readonly property real shareY: Math.floor(stays / 3) / 2
	readonly property bool seeded: seed.width > 0 && seed.height > 0
	readonly property real less: (1 - shown) * 0.1 * Math.min(width, height)
	readonly property bool awake: shown > 0.01
	readonly property bool many: berths.length > 1
	readonly property real ownWidth: !holds ? 0 : holds.implicitWidth > 0 ? holds.implicitWidth : holds.width
	readonly property real ownHeight: !holds ? 0 : holds.implicitHeight > 0 ? holds.implicitHeight : holds.height
	property real hadWidth: 0
	property real hadHeight: 0
	property var berths: []
	property bool laid: false
	// Closed all the way.
	property bool gone: false
	// Whole pixels, so that its sides are sharp at rest; an even number where its centre stays still.
	function whole(size: real, share: real): real { return share === 0.5 ? 2 * Math.ceil(size / 2 - 0.001) : Math.ceil(size - 0.002); }
	// The first size it is given: there is none to flow from.
	onOwnWidthChanged: if (ownWidth > 0) { if (!(hadWidth > 0)) soon(); hadWidth = ownWidth; }
	onOwnHeightChanged: if (ownHeight > 0) { if (!(hadHeight > 0)) soon(); hadHeight = ownHeight; }
	// Opened from nothing it has its size at once, whichever of `open` and `holds` changes first.
	// Opened again while it closes, it goes on from the size it has.
	onOpenChanged: if (open && gone) { gone = false; soon(); }
	function soon() { Qt.callLater(fit); }
	function fit() {
		// Still called when the Pond was destroyed in the same tick.
		if (!sideways?.jump) return;
		sideways.jump(); downward.jump();
		for (const b of berths) b.seen.from(b.seen.to);
	}
	function rested() { if (settled && !moving) settled(); }
	function berth() {
		const had = berths, kids = Array.from(inside.children);
		const now = kids.map(k => had.find(b => b.item === k) ?? place.createObject(root, { item: k }));
		berths = now;
		for (const b of had) if (!now.includes(b)) b.destroy();
	}
	Component.onCompleted: { hadWidth = ownWidth; hadHeight = ownHeight; berth(); fit(); laid = true; gone = !open; soon(); }

	Spring {
		id: out
		to: root.open ? 1 : 0; feel: root.opens; epsilon: 0.002; enabled: root.flows
		// An overshoot of 4 px at most. A share of a long distance would be a lurch.
		most: 4 / Math.max(40, root.goalWidth, root.goalHeight, Math.abs(root.seed.x), Math.abs(root.seed.y))
		onSettled: { root.gone = !root.open; Qt.callLater(root.rested); }
	}
	Extent {
		id: sideways
		to: root.goalWidth
		feel: root.feel
		enabled: root.laid && root.flows && root.awake
		onSettled: Qt.callLater(root.rested)
	}
	Extent {
		id: downward
		to: root.goalHeight
		feel: root.feel
		enabled: root.laid && root.flows && root.awake
		onSettled: Qt.callLater(root.rested)
	}

	// One for each item in it: its position and opacity. The old item has faded before the new
	// one can be read.
	Component {
		id: place
		QtObject {
			id: at
			property Item item
			readonly property bool on: root.holds === item
			readonly property real w: !item ? 0 : item.implicitWidth > 0 ? item.implicitWidth : item.width
			readonly property real h: !item ? 0 : item.implicitHeight > 0 ? item.implicitHeight : item.height
			readonly property Spring seen: Spring {
				to: at.on ? 1 : 0
				feel: to ? [0.3, 0] : [0.15, 0]
				epsilon: 0.002
				enabled: root.flows && root.awake
			}
			// Whole pixels from the point that stays still, so that text does not shimmer.
			readonly property Binding left: Binding {
				target: at.item
				property: "x"
				value: Math.floor((root.goalWidth - at.w) * root.shareX + root.pad * (1 - 2 * root.shareX))
			}
			readonly property Binding top: Binding {
				target: at.item
				property: "y"
				value: Math.floor((root.goalHeight - at.h) * root.shareY + root.pad * (1 - 2 * root.shareY))
			}
			readonly property Binding part: Binding {
				target: at.item
				property: "opacity"
				value: Math.max(0, Math.min(1, (at.seen.value - 0.25) / 0.75))
				when: root.many
			}
			readonly property Binding there: Binding {
				target: at.item
				property: "visible"
				value: at.on || at.seen.value > 0.002
				when: root.many
			}
			readonly property Binding hears: Binding { target: at.item; property: "enabled"; value: at.on; when: root.many }
		}
	}

	Loader {
		active: root.drawn && root.shown > 0.002
		sourceComponent: Pool {
			// Round all the boxes of the liquid, and as far as their shadow goes.
			readonly property real room: Math.ceil(
				Math.max(root.reach / 3, root.shade.a > 0 ? root.shadeSize * 1.2 + Math.abs(root.shadeDrop) : 0) + 2
			)
			readonly property rect all: {
				let l = root.body.x, t = root.body.y, r = l + root.body.width, b = t + root.body.height;
				for (const o of root.others) if (o.width > 0) {
					l = Math.min(l, o.x);
					t = Math.min(t, o.y);
					r = Math.max(r, o.x + o.width);
					b = Math.max(b, o.y + o.height);
				}
				l = Math.floor(l) - room; t = Math.floor(t) - room;
				return Qt.rect(l, t, Math.ceil(r) + room - l, Math.ceil(b) + room - t);
			}
			function other(i: int): rect {
				const o = root.others[i];
				return o && o.width > 0 ? Qt.rect(o.x - x, o.y - y, o.width, o.height) : Qt.rect(0, 0, 0, 0);
			}
			x: all.x; y: all.y; width: all.width; height: all.height
			opacity: Math.min(1, root.shown * (root.seeded ? 6 : 3))
			a: Qt.rect(root.body.x - x, root.body.y - y, root.body.width, root.body.height); radiusA: root.corner
			b: other(0); radiusB: root.othersRadius
			c: other(1); radiusC: root.othersRadius
			d: other(2); radiusD: root.othersRadius
			e: other(3); radiusE: root.othersRadius
			f: other(4); radiusF: root.othersRadius
			more: root.others.length > 5 ? root.others.slice(5, 10).map((_, i) => other(i + 5)) : []; moreRadius: root.othersRadius
			reach: root.reach
			color: root.color; edge: root.edge; shade: root.shade; shadeSize: root.shadeSize; shadeDrop: root.shadeDrop
		}
	}
	// Clips the content to the outline.
	Item {
		x: root.body.x; y: root.body.y; width: root.body.width; height: root.body.height
		clip: root.moving || !root.open
		visible: root.shown > 0.002
		enabled: root.open
		opacity: Math.max(0, Math.min(1, (root.shown - 0.3) / 0.5))
		Item {
			id: inside
			x: (root.width - root.goalWidth) * root.shareX - root.body.x; y: (root.height - root.goalHeight) * root.shareY - root.body.y
			width: root.goalWidth; height: root.goalHeight
			onChildrenChanged: if (root.berths.length) root.berth()
		}
	}
}
