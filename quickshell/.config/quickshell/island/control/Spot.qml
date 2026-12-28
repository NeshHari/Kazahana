import QtQuick
import qs
import qs.parts

// Something in the control centre that the arrows choose and Enter or a click uses.
// The widget finds it by its name and its place.
//   Spot { name: "wifi"; width: 200; height: 50; Label { … } }
Press {
	id: root
	property string name: ""
	property Item host: null
	readonly property bool on: host !== null && host.at === name
	// The highlight that the spots of one card share (parts/Honey.qml).
	property Honey light: null
	property color shade: ringed ? Theme.mark : Theme.picked
	// For a picture: a ring when it is chosen, not a filled ground. It covers all but the edge of the highlight.
	property bool ringed: false
	radius: Theme.round.inner
	lit: on ? "transparent" : Theme.alpha(Theme.text, 0.05)
	Lies {
		anchors.margins: root.ringed ? 2 : 0
		of: root.light
		on: root.on
		colour: root.shade
		radius: root.radius - (root.ringed ? 1 : 0)
		name: root.name
	}
	// Whether a click uses it or only chooses it, as round a slider.
	property bool uses: true
	// The left button uses it, the right one opens the widget with the rest of it (host.more).
	// Half a double click never counts as the second press that ends something.
	onOther: e => { if (host && e.button === Qt.RightButton) { host.at = name; host.more(name); } }
	onPressed: {
		if (!host) return;
		const armed = host.armed === name;
		host.at = name;
		if (uses && !Click.again(name, armed ? Click.sure : Click.twice)) host.use(name);
	}
	area.onDoubleClicked: { }
	Component.onCompleted: { let p = parent; while (p && !p.isWidget) p = p.parent; host = p; if (p) p.spots[name] = this; }
	Component.onDestruction: if (host && host.spots[name] === this) delete host.spots[name]
}
