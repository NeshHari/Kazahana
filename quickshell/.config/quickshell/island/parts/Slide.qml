import QtQuick
import qs
import qs.seseragi
import qs.seseragi.effects

// A thick slider with its symbol inside and its value at the end.
//   Slide { symbol: "volume_up"; value: Audio.volume; stuff: "water"; onMoved: v => Audio.set(v); onTapped: Audio.toggle() }
// A click, a drag and the wheel emit moved(), a press on the symbol tapped(). `most` above 1
// allows more than 100%: a line marks 100%, and what is beyond it has another colour.
Rectangle {
	id: root
	property real value: 0
	property real most: 1
	property string symbol: ""
	property string said: Math.round(shows * 100)
	// Whose volume it is, small beside the symbol, for when it could be either of two. `aloud` is what
	// a screen reader says.
	property string of: ""
	property string aloud: of
	Accessible.role: Accessible.Slider
	Accessible.name: aloud
	Accessible.ignored: aloud === ""
	readonly property real minimumValue: 0
	readonly property real maximumValue: most
	property bool dull: false
	// Neutral, unless it is given a colour: what it is shows in how it moves.
	property color colour: Theme.accent
	// The hero of its view (Hero.qml) runs from the accent to its companion.
	property bool hero: false
	// What fills it (Fill.qml): "water" for a volume, "light" for brightness. A setting is no amount of anything, and plain.
	property string stuff: "plain"
	signal moved(real value)
	signal tapped()
	onMoved: Sounds.held()
	onValueChanged: Sounds.reached(value, most)

	implicitHeight: 40
	radius: Math.min(10, height / 2)
	// Under the pointer only the track answers, by less than the neutral filling differs from it. By day
	// it goes past the colour of a panel, in which it would be lost.
	color: track.value
	Tint {
		id: track
		to: near.hovered || root.held ? Theme.mix(Theme.surface, Theme.text, Theme.lightTheme ? 0.13 : 0.06) : Theme.surface
		feel: Water.snap
	}
	HoverHandler { id: near }

	readonly property bool plain: Qt.colorEqual(colour, Theme.accent)
	readonly property color calm: Theme.mix(Theme.surface, Theme.text, Theme.lightTheme ? 0.26 : 0.2)
	// Muted is less than that, in whatever colour it was: only its edge still says how much there is.
	readonly property color muted: Theme.mix(Theme.surface, Theme.text, Theme.lightTheme ? 0.12 : 0.09)
	readonly property color ink: dull ? Theme.soft : plain ? hero ? Theme.overAccent : Theme.text
		: Theme.contrast(colour, Theme.base) >= Theme.contrast(colour, Theme.text) ? Theme.base : Theme.text
	readonly property color beyond: Theme.hue("peach")
	readonly property real whole: width / most
	readonly property real filled: filling.reach
	readonly property bool over: most > 1 && filled > whole + 0.5
	function at(x: real): real {
		const v = Math.max(0, Math.min(1, x / width)) * most;
		// It snaps to 100% when it is near, so that this is easy to find.
		return most > 1 && Math.abs(v - 1) < 0.025 ? 1 : v;
	}
	// While it is dragged it is where the pointer is, whatever is reported back by then.
	readonly property bool held: area.sliding
	readonly property real shows: held ? area.wish : value

	// A new colour flows in.
	Tint { id: fill; to: root.dull ? root.muted : root.plain && !root.hero ? root.calm : root.colour }
	Tint { id: end; to: root.hero && root.plain && !root.dull ? Theme.companion : fill.to }

	component Said: Label {
		x: root.width - width - 12; height: root.height
		text: root.said
		font {
			weight: Font.Medium
			pixelSize: root.height < 30 ? Theme.type.small : Theme.type.body
			features: ({ tnum: 1, cv05: 1, cv08: 1 })
		}
	}
	component Of: Label {
		visible: root.of !== ""; x: root.symbol ? 38 : 12
		width: Math.min(implicitWidth, root.width - x - 40); height: root.height
		text: root.of
		font.pixelSize: Theme.type.small
	}
	Said { color: Theme.soft }
	Of { color: Theme.soft }
	Hairline { visible: root.most > 1; x: Math.round(root.whole); thick: 1.5; height: parent.height; color: Theme.alpha(Theme.text, 0.22) }
	Item {
		width: root.filled; height: parent.height
		Glow { of: parent; radius: root.radius; color: Theme.shine; on: root.hero && !root.dull && root.shows > 0; strength: Theme.glow }
	}
	// Beyond 100% it is the very same liquid in another colour.
	Fill {
		id: filling
		anchors.fill: parent; radius: root.radius
		value: Math.min(1, root.shows / root.most); held: root.held; stuff: root.stuff
		least: root.symbol ? root.height : root.shows > 0 ? root.radius * 2 : 0
		tone: fill.value; far: end.value; ground: root.color; mark: root.most > 1 ? root.whole : -1; beyond: root.dull ? root.muted : root.beyond
	}
	// The same words again in the ink for the filled part, cut to that.
	Item {
		width: root.filled; height: parent.height; clip: true
		Symbol { x: 11; height: parent.height; visible: root.symbol !== ""; text: root.symbol; color: root.ink }
		Of { color: root.ink }
		Said {
			color: root.over && !root.dull
				? (Theme.contrast(root.beyond, Theme.base) >= Theme.contrast(root.beyond, Theme.text) ? Theme.base : Theme.text)
				: root.ink
		}
	}
	MouseArea {
		id: area
		// Sliding here is not a swipe to the next widget.
		preventStealing: true
		cursorShape: Qt.PointingHandCursor
		anchors.fill: parent
		property bool sliding: false
		property real wish: 0
		property real from: 0
		// clicked() comes after released().
		property bool slid: false
		readonly property bool signed: root.symbol !== ""
		function go(x: real) { wish = root.at(x); sliding = slid = true; root.moved(wish); }
		// It jumps to the pointer on the press. The symbol is a separate button, until the pointer has
		// clearly gone on from it: a hand is never quite still.
		onPressed: e => { from = e.x; slid = false; if (!signed || e.x >= 40) go(e.x); }
		onPositionChanged: e => { if (sliding || Math.abs(e.x - from) > 5) go(e.x); }
		onReleased: sliding = false
		onCanceled: sliding = false
		onClicked: if (!slid) root.tapped()
		// See Click.qml.
		onDoubleClicked: { }
		// `within`, as sliders may lie in a list that scrolls.
		Notches { id: notches; every: 16; within: root.parent }
		// The next step adds to the last one, even if that has not been reported back yet.
		property double turned: 0
		onWheel: e => {
			const by = notches.up(e), now = Date.now();
			if (!by) return;
			wish = Math.max(0, Math.min(root.most, Math.round(((now - turned < 250 ? wish : root.value) + by * 0.05) * 1000) / 1000));
			turned = now;
			root.moved(wish);
		}
	}
}
