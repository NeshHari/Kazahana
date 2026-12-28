import QtQuick
import qs
import qs.parts

// Copies that were just forgotten. Each row stays while its room closes, so that the rows
// below slide up instead of jumping. `of` is a list of { row, open }, open being a Spring to 0.
Column {
	id: root
	property var of: []
	readonly property int tall: 56
	readonly property real room: { let h = 0; for (const g of of) h += Math.max(0, g.open.value) * tall; return h; }
	height: room
	Repeater {
		model: root.of
		Item {
			id: one
			required property var modelData
			readonly property real part: Math.max(0, modelData?.open.value ?? 0)
			width: root.width; height: root.tall * part; clip: true
			opacity: Math.max(0, Math.min(1, part * 1.6 - 0.6))
			Danger { width: one.width; height: root.tall; radius: Theme.round.card }
			Clipping { width: one.width; row: one.modelData?.row ?? null; leaving: true }
		}
	}
}
