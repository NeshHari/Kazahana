import QtQuick
import qs
import qs.parts
import qs.seseragi

// One notification in the list. It flows to its place, slides aside when it is put away,
// and back on Undo. "list" is the widget.
Item {
	id: root
	required property var modelData
	property var list
	readonly property var n: modelData
	property int ident: -1
	readonly property var place: list.layout.at[ident] ?? null
	readonly property int side: Notices.limbo[ident] ?? 0
	property bool headed: true
	property double came: 0
	readonly property var stamp: Notices.when[ident]
	onStampChanged: if (stamp) came = stamp
	property real goal: 0
	property bool hidden: false
	property bool many: false
	readonly property Item card: maker.item
	readonly property bool chosen: list.chosen === ident && side === 0
	readonly property real tall: maker.item?.implicitHeight ?? 0

	// One on its way out has no place and stays as it was.
	// Later, since what it shows may change its height, and with it every place.
	onPlaceChanged: Qt.callLater(follow)
	function follow() {
		if (!place) return;
		goal = place.y; headed = place.first; hidden = place.hidden; many = place.many;
		if (hidden || maker.active) return;
		// Nobody sees the list: then its card is made when nothing moves, and not beside the notice that comes out of the pill.
		if (list.live) maker.active = true;
		else Notices.ahead(() => !!root && !root.hidden && !root.maker.active && (root.maker.active = true));
	}
	readonly property bool looked: list.live
	onLookedChanged: {
		if (!looked) { flows = false; return; }
		// Not before it knows which one it is: a card without a number took itself for the one being answered (-1 and
		// -1), and its field took the keyboard from the list.
		if (ident < 0) return;
		if (!hidden) maker.active = true;
		// Its size is known now, and it is in its place at once.
		Qt.callLater(flow);
	}
	property bool flows: false
	function flow() { flows = looked && list.ready; }
	readonly property alias maker: maker
	onTallChanged: if (tall) list.measure(ident, tall)
	Component.onCompleted: {
		came = Notices.since(n); ident = n.id; follow();
		// The list catches up as it comes into sight: this one is there from the first picture on, as its ground is.
		if (list.catching) { Qt.callLater(flow); return; }
		// Came while the list is in sight: it grows in.
		flow();
		if (flows) seen.from(0);
	}

	width: list.across; height: high.value
	x: aside.value; y: at.value
	opacity: Math.max(0, seen.value) * (1 - Math.min(1, Math.abs(aside.value) / (width * 0.9)))
	visible: opacity > 0.004
	enabled: !hidden && side === 0
	clip: high.moving || seen.moving
	z: headed ? 1 : 0
	Spring { id: at; to: root.goal; feel: Water.flow; enabled: root.flows }
	Spring { id: high; to: root.tall || 84; feel: Water.flow; enabled: root.flows }
	Spring { id: seen; to: root.hidden ? 0 : 1; feel: root.hidden ? Water.still : Water.flow; epsilon: 0.004; enabled: root.flows }
	Spring { id: aside; to: root.side * (root.width + 40); feel: to ? [0.36, 0] : Water.drop }

	// In an open stack, a knot in the thread that runs down it.
	Rectangle {
		visible: !root.headed; x: 30; y: 15; width: 8; height: 8; radius: 4
		color: root.chosen ? Theme.accent : Theme.mix(Theme.raised, Theme.text, 0.3)
	}

	Loader {
		id: maker
		active: false
		sourceComponent: NoticeCard {
			width: root.width
			notice: root.n; led: true
			headed: root.headed; chosen: root.chosen
			whole: root.list.whole === root.ident; answering: root.list.busy && root.list.writing === root.ident
			now: root.list.now; when: root.came
			fresh: root.came > root.list.lookedAt
			spare: root.headed && root.many ? 60 : 0
			onOpened: root.list.go(root.ident)
			onAway: root.list.away([root.n], 1)
			onAnswer: root.list.write(root.ident)
			onAnswered: text => root.list.send(root.n, text)
			onLeave: root.list.leave()
			onActed: word => root.list.acted(word)
			onFieldChanged: root.list.typing = field
		}
	}

	// Under the pointer: read in full, put away, put the whole stack away.
	HoverHandler { id: beside }
	component Way: Press {
		property string symbol
		width: 25; height: 23; rest: Theme.mix(Theme.surface, Theme.text, 0.06); lit: Theme.mix(Theme.surface, Theme.text, 0.18)
		// Reaches half way to its neighbours, and a little above and below.
		area.anchors { leftMargin: -2; rightMargin: -2; topMargin: -3; bottomMargin: -3 }
		Symbol { anchors.centerIn: parent; text: parent.symbol; size: 15; color: Theme.soft }
	}
	Row {
		anchors { right: parent.right; rightMargin: root.headed && root.many ? 54 : 10 }
		y: 8; spacing: 4; visible: beside.hovered && !root.list.busy
		Way {
			visible: !!root.card && (root.card.hasMore || root.card.whole)
			symbol: root.card?.whole ? "unfold_less" : "unfold_more"
			aloud: root.card?.whole ? "Shorter" : "Read it all"
			onPressed: root.list.read(root.ident)
		}
		Way { symbol: "close"; aloud: "Put it away"; onPressed: root.list.away([root.n], 1) }
		Way { visible: root.headed && root.many; symbol: "clear_all"; aloud: "Put all of them away"; onPressed: root.list.awayStack(root.ident) }
	}

	// Thrown far enough aside it is put away; short of that it comes back.
	DragHandler {
		target: null
		yAxis.enabled: false
		dragThreshold: 8
		// Keeps the pointer once it has it, or the stream around it would take over the drag.
		grabPermissions: PointerHandler.CanTakeOverFromAnything | PointerHandler.ApprovesCancellation
		enabled: root.side === 0
		onActiveTranslationChanged: if (active) toss.moveTo(activeTranslation.x)
		onActiveChanged: {
			if (active) { toss.take(activeTranslation.x); return; }
			toss.letGo(end => { if (Math.abs(end) > root.width * 0.35) root.list.away([root.n], Math.sign(end)); });
		}
	}
	Hand { id: toss; spring: aside }
}
