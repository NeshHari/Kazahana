import QtQuick
import qs

// A button with a word, a symbol or both. `primary` is the one thing to do here, one to a widget,
// and its hero (Hero.qml) unless something else there is: `hero: false` then. `armed` asks for the
// second press, with its own ground and symbol (Danger.qml), and `text` then says what that does:
// "Again to delete". `runs` is for what goes on until it is pressed, like a recording: a quiet red.
//   Button { text: "Start"; key: "Space"; primary: true; onPressed: … }
Press {
	id: root
	property string text: ""
	property string symbol: ""
	aloud: text
	Accessible.selectable: choice !== null
	Accessible.selected: choice !== null && chosen
	// The key that does the same, drawn as a small cap beside it.
	property string key: ""
	property bool primary: false
	property bool hero: primary
	readonly property bool shines: primary && hero && !armed
	property bool chosen: false
	property bool armed: false
	property bool runs: false
	// For a group of buttons of which one is chosen: the highlight under that one. The group shares it, as
	// it shares the pointer's `honey` (Honey.qml), and it runs to the next one chosen.
	property Honey choice: null
	sense: [armed, chosen, symbol].join()
	readonly property bool lies: choice !== null && chosen && !armed
	readonly property color pick: shines ? Theme.accent : answers ? Theme.alpha(runs ? Theme.red : Theme.dye, (runs ? Theme.dim : Theme.steep) * 1.35)
		: runs ? Theme.alpha(Theme.red, Theme.dim) : Theme.quiet
	function tell() {
		if (!lies) { choice?.off(root); return; }
		choice.over(root, pick);
	}
	onLiesChanged: tell()
	onPickChanged: if (lies) tell()
	Component.onDestruction: choice?.off(root)
	implicitWidth: row.implicitWidth + (text ? 26 : 16)
	implicitHeight: 34
	width: implicitWidth; height: implicitHeight
	radius: Theme.round.inner
	rest: Theme.surface
	warns: armed
	full: armed || primary || chosen && !choice || runs
	lit: armed ? Theme.red : full ? pick : Theme.hover
	// The words turn dark or light as soon as that reads better: against the button's own highlight,
	// which is still thin at first, or against the shared one.
	readonly property color inked: armed ? Theme.base : shines ? Theme.overAccent
		: runs ? Theme.readable(Theme.red, 4.5, [Theme.mix(Theme.surface, Theme.red, Theme.dim * 1.35)]) : Theme.pressed
	readonly property color ink: {
		if (!strong || !shine) return words.ink;
		if (worn.a < 1) return inked;
		const ground = Theme.mix(rest, worn, Math.min(1, shine * 3));
		// The highlight that sinks in may belong to an earlier state, such as the red one, which needs its own ink.
		return [words.ink, inked, Theme.overAccent, Theme.base].reduce((a, b) => Theme.contrast(b, ground) > Theme.contrast(a, ground) ? b : a);
	}
	opacity: enabled ? 1 : 0.45
	Loader {
		active: root.shines
		anchors.fill: parent
		sourceComponent: Hero { radius: root.radius; opacity: Math.min(1, root.shine * 3); glow: root.enabled ? Theme.glow : 0; reach: 7 }
	}
	Inked {
		id: words
		anchors.fill: parent
		of: root; light: root.armed ? null : root.choice; over: Theme.pressed
		Row {
			id: row
			anchors.centerIn: parent
			spacing: 7
			// Many have no symbol and most no key: what is not there is not made.
			Loader {
				active: root.armed || root.symbol !== ""
				visible: active; anchors.verticalCenter: parent.verticalCenter
				sourceComponent: Symbol { text: root.armed ? "warning" : root.symbol; size: 18; color: root.ink }
			}
			Label {
				visible: root.text !== ""; anchors.verticalCenter: parent.verticalCenter
				text: root.text
				color: root.ink
				font.weight: Font.Medium
			}
			Loader {
				active: root.key !== ""
				visible: active; anchors.verticalCenter: parent.verticalCenter
				sourceComponent: KeyCap { text: root.key; ink: root.ink }
			}
		}
	}
}
