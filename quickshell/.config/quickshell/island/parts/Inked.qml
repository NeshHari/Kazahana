import QtQuick
import qs
import qs.seseragi

// Words that a highlight in the accent's colour runs under (Honey.qml): dark on it, light beside it,
// and split at its edge on the way, so that they can be read in every frame. What is in it takes
// `ink` for its colour, at any opacity, and no other. A Button has it built in; for a row or a tab
// of your own:
//
//     Inked { id: words; anchors.fill: parent; of: tab; light: choice; Label { text: "Day"; color: words.ink } }
//
// `of` is the item given to `light.over(…)`. Without a highlight this is just an Item.
Item {
	id: root
	property Honey light: null
	required property Item of
	property color beside: Theme.text
	property color over: Theme.overAccent
	readonly property color ink: lies ? over : beside

	// Private.
	// Asked of the highlight, which stays a moment after the button is no longer chosen.
	readonly property bool lies: light !== null && light.under === of
	// When `of` shrinks under a press, this goes with it towards its middle.
	readonly property point at: {
		if (!light) return Qt.point(0, 0);
		const here = light.place(root), s = of.scale;
		if (s === 1) return here;
		const all = light.place(of), x = all.x + of.width / 2, y = all.y + of.height / 2;
		return Qt.point(x + (here.x + width / 2 - x) * s - width / 2, y + (here.y + height / 2 - y) * s - height / 2);
	}
	readonly property bool cut: {
		if (!light || !light.moving) return false;
		const s = light.pour.span;
		return at.x < s.x + s.width && at.x + width > s.x && at.y < s.y + s.height && at.y + height > s.y;
	}
	property bool used: false
	property var pour: null
	onCutChanged: if (cut) { pour = light.pour; used = true; }
	// A sibling of the words, not a child, as it draws them.
	Loader {
		parent: root.parent; anchors.fill: root
		active: root.used
		sourceComponent: Dipped {
			pour: root.pour; of: root; at: root.at; shown: root.of.scale
			beside: root.beside; over: root.over; dots: Dots.of(root); visible: root.cut
		}
	}
}
