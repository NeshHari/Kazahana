import Quickshell
import Quickshell.Services.Notifications
import QtQuick
import qs
import qs.parts
import qs.seseragi

// A notification that has just come in.
Item {
	id: root
	// Kept while it fades out: a binding would lose it with the notification itself.
	property var notice: null
	// The drop it hangs in, as seen from here. It swings a little past its size, and the red of an urgent one goes with it.
	property rect drop: Qt.rect(0, 0, width, height)
	Component.onCompleted: notice = Notices.current
	Connections { target: Notices; function onCurrentChanged() { if (Notices.current) root.notice = Notices.current; } }
	implicitWidth: Math.max(440, card.broad)
	readonly property int more: Math.max(0, Notices.queue.length - 1)
	implicitHeight: card.implicitHeight + (more ? 20 : 0)
	// It stays while the pointer is on it.
	readonly property bool held: rests.hovered
	onHeldChanged: Notices.held = held
	HoverHandler { id: rests }
	Component.onDestruction: Notices.held = false
	NoticeCard {
		id: card
		x: aside.value; width: parent.width; notice: root.notice; flat: true; drop: root.drop; onDone: Notices.next()
		opacity: 1 - Math.min(1, Math.abs(aside.value) / (width * 0.9))
		// The next notification starts in place.
		onSaidByChanged: { aside.jump(0); aside.to = 0; }
	}
	// Thrown aside, it is dismissed; let go short of that, it comes back.
	Spring { id: aside; feel: to ? [0.36, 0] : Water.drop; onSettled: if (to !== 0) Notices.dismiss() }
	Hand { id: toss; spring: aside }
	DragHandler {
		target: null; yAxis.enabled: false; dragThreshold: 8; enabled: aside.to === 0
		grabPermissions: PointerHandler.CanTakeOverFromAnything | PointerHandler.ApprovesCancellation
		onActiveTranslationChanged: if (active) toss.moveTo(activeTranslation.x)
		onActiveChanged: {
			if (active) { toss.take(activeTranslation.x); return; }
			toss.letGo(end => { if (Math.abs(end) > root.width * 0.3) aside.to = Math.sign(end) * (root.width + 40); });
		}
	}
	// How many wait behind it.
	Label {
		visible: root.more > 0
		x: 66; y: card.implicitHeight - 6; height: 16
		text: "and " + root.more + " more"
		color: root.notice && Notices.urgent(root.notice) ? Theme.soft : Theme.faint
		font.pixelSize: Theme.type.note
	}
}
