import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi
import qs.notices
import "../notices/said.mjs" as Said

// The waiting notices: the newest, or the newest three where there is room.
Place {
	id: root
	property double time: 0
	readonly property var all: Notices.all
	// Kept while the card fades out after the last one is gone.
	property var shown: []
	// Out of sight it is written anew when nothing moves, and not beside the notice that comes out of the pill.
	property bool live: true
	property bool due: false
	onAllChanged: later()
	onTallChanged: tell()
	onLiveChanged: if (live && due) tell()
	function later() {
		if (live) tell();
		else if (!due) { due = true; Yutori.later(() => { if (root?.due) root.tell(); }, "", true); }
	}
	function tell() {
		due = false;
		if (all.length)
			shown = [...all].reverse().slice(0, tall ? 3 : 1).map(
				n => ({
					id: n.id, app: Notices.appOf(n), entry: n.desktopEntry, urgent: Notices.urgent(n), title: Said.headline(n.summary, n.body, Notices.appOf(n)),
					body: n.summary.trim() ? plain(n.body) : "", icon: n.image || n.appIcon || "", since: Notices.since(n)
				})
			);
	}
	function plain(t: string): string { return Said.plain(t).replace(/\s+/g, " ").trim(); }
	function ago(ms: double): string {
		const m = Math.floor(Math.max(0, time - ms) / 60000);
		return m < 1 ? "now" : m < 60 ? m + " min" : Qt.formatDateTime(new Date(ms), Said.today(ms, time) ? "HH:mm" : "ddd HH:mm");
	}
	name: all.length === 1 ? "Notice" : "Notices"; sign: "notifications"
	note: all.length > shown.length && all.length ? all.length + " waiting" : shown[0] && !tall ? ago(shown[0].since) : ""
	Component.onCompleted: tell()
	// Puts away the newest. A near miss of the small button also counts, and does not open the card.
	signal away()
	spare: 28
	MouseArea { x: root.width - 40; width: 40; height: 36; onClicked: root.away() }
	Press {
		x: root.width - 34; y: 8; width: 26; height: 24
		aloud: "Put it away"
		onPressed: root.away()
		Symbol { anchors.centerIn: parent; text: "close"; size: 17; color: Theme.soft }
	}
	// Each notice keeps its row: one that is put away fades, and the others move up.
	Stays { id: stays; items: root.shown; live: root.moves }
	Repeater {
		model: ScriptModel { values: stays.all }
		Item {
			id: one
			required property var modelData
			readonly property var n: modelData?.item ?? { app: "", entry: "", urgent: false, title: "", body: "", icon: "", since: 0 }
			readonly property int number: modelData?.at ?? -1
			property int lane: 0
			onNumberChanged: if (number >= 0) lane = number
			Component.onCompleted: { lane = Math.max(0, number); down.from(down.to); }
			Spring { id: down; to: 40 + one.lane * one.step; feel: Water.flow; enabled: root.moves }
			opacity: modelData?.seen ?? 0
			y: down.value; width: root.width; height: step - 4
			// The fewer there are, the more lines each gets.
			readonly property int lines: root.tall ? Math.max(1, [0, 7, 3, 1][root.shown.length]) : 2
			readonly property real step: root.tall ? 162 / Math.max(1, root.shown.length) : 54
			Face { x: 13; y: 5; width: 32; app: one.n.app; entry: one.n.entry; icon: one.n.icon; urgent: one.n.urgent }
			Label {
				x: 56; y: 2; height: 19; width: root.width - x - (root.tall ? since.width + 20 : 14)
				text: one.n.title
				font.weight: Font.Medium
			}
			Label {
				id: since; visible: root.tall; x: root.width - width - 14; y: 2; height: 19
				text: root.ago(one.n.since)
				color: Theme.soft
				font.pixelSize: Theme.type.note
			}
			Label {
				x: 56; y: 21; width: root.width - x - 14
				text: one.n.body || Said.called(one.n.app)
				wrapMode: one.lines > 1 ? Text.Wrap : Text.NoWrap
				maximumLineCount: one.lines
				verticalAlignment: Text.AlignTop
				color: Theme.soft
				font.pixelSize: Theme.type.small
			}
		}
	}
}
