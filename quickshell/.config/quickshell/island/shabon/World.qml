import QtQuick
import qs
import qs.parts
import qs.seseragi
import "../door/place.mjs" as Place
import "../shelf.mjs" as Said

// One wallpaper in a soap bubble. Its picture is read once, at the size of the middle bubble. A
// living wallpaper moves while it is there.
Item {
	id: root
	property int i: 0
	property Foam foam
	// The Strand.
	property var wall
	property string path: ""
	// It is the one in the middle.
	property bool looked: false
	// It is that one or next to it.
	property bool beside: looked
	// Its picture may not be read yet.
	property bool waits: false
	// It is the wallpaper now, and its bubble is empty.
	property bool spilt: false
	// It is tried on, but a window hides the wall, so its bubble keeps the picture.
	property bool marked: false
	// Its picture is on its way back from the wall.
	property bool comes: false
	// Its bubble is painted on the current wallpaper, so it is there from the start and does not come out of the pill.
	property bool stands: false
	onStandsChanged: if (stands) forms.from(0); else wall.formed = true
	// From the size and place it is painted at to its place in the strand.
	Spring {
		id: forms
		to: root.ready ? 1 : 0
		feel: Water.calm
		epsilon: 0.002
		onSettled: if (root.stands && root.ready) root.wall.formed = true
	}
	readonly property bool glides: stands && !wall.formed && painted !== null && ready && forms.value !== 1
	readonly property real grown: glides ? 1 + (painted.r * tall / Math.max(1, foam.large) - 1) * (1 - forms.value) : 1
	readonly property point off: {
		if (!glides) return Qt.point(0, 0);
		foam.steps;
		const b = foam.at(i), a = foam.area;
		return Qt.point(
			(a.width / 2 + (painted.x - 0.5) * tall * wide(still) / Math.max(1, high(still)) - b.x) * (1 - forms.value),
			(a.height / 2 + (painted.y - 0.5) * tall - b.y) * (1 - forms.value)
		);
	}
	signal here()

	readonly property var at: { foam.steps; return foam.at(i); }
	// at() gives the same object each time, so what is bound to it is bound to these.
	readonly property real near: { foam.steps; return foam.at(i).near; }
	readonly property real r: { foam.steps; return foam.at(i).r; }
	readonly property real across: foam.large * 2
	readonly property bool there: r > 0.5
	anchors.fill: parent
	visible: there
	z: near

	// What Soap draws from. A wallpaper with a scene is drawn by the scene, as its still picture was
	// (seseragi/still.qml), so there is no file to wait for. Any other is read from its file.
	readonly property var spec: Living.sceneFor(path)
	readonly property Item picture: scene ?? still
	// Which spot of the picture the bubble shows, and how close.
	Note { id: note; picture: root.spec || root.waits ? "" : root.path }
	readonly property var painted: note.painted
	// The painted bubble is on the wall exactly where this one hangs, within two pixels, so the change cannot be
	// seen. Otherwise this one glides there from the painted place.
	readonly property bool same: {
		const w = wide(still), h = high(still), a = foam.area, k = w > 0 && h > 0 ? Math.max(a.width / w, a.height / h) : 0;
		return painted !== null && k > 0 && Math.abs((painted.x - 0.5) * w * k) < 2
			&& Math.abs((painted.y - 0.5) * h * k + (0.5 - foam.middle) * a.height) < 2 && Math.abs(painted.r * h * k - foam.large) < 2;
	}
	// In that case cut it by where this bubble hangs, to match pixel for pixel, not by the rounded numbers in the file.
	readonly property var exact: same
		? { x: 0.5, y: 0.5 + (foam.middle - 0.5) * foam.area.height / tall, r: foam.large / tall, close: 0.5 * tall / foam.large }
		: painted
	readonly property real tall: high(still) * Math.max(
		foam.area.width / Math.max(1, wide(still)), foam.area.height / Math.max(1, high(still))
	)
	readonly property var about: exact ?? Place.heart(path)
	readonly property point heart: Qt.point(about?.x ?? 0.5, about?.y ?? 0.5)
	readonly property real close: about?.close ?? 1
	readonly property size fit: exact ? Qt.size(2 * exact.r * high(picture) / Math.max(1, wide(picture)), 2 * exact.r)
		: soap.cover(wide(picture), high(picture), close)
	Photo {
		id: still
		visible: false
		shown: Qt.size(root.across, root.across)
		// One with a painted bubble is read at full size, to match the wall pixel for pixel.
		sourceSize: root.painted ? undefined : Qt.size(Math.ceil(shown.width * dots), Math.ceil(shown.height * dots))
		source: root.path && !root.spec && !root.waits ? Said.uri(root.path) : ""
	}
	readonly property Item scene: scenes.count ? scenes.itemAt(0) : null
	// A new scene for each wallpaper: a hidden LivingScene does not change its sceneName.
	Repeater {
		id: scenes
		model: root.spec && !root.waits ? [root.spec] : []
		LivingScene {
			required property var modelData
			// 16:10 like its picture; Soap cuts it to the bubble.
			width: Math.ceil(root.across * 1.6 * root.close); height: Math.ceil(root.across * root.close)
			visible: false
			// Drawn larger than shown, to smooth the scenes' hard edges. Bubbles farther out are never
			// seen large and get fewer pixels.
			readonly property real sharp: (root.beside ? root.across < 700 ? 1.25 : 1 : 0.6) * root.wall.devicePixelRatio
			layer { enabled: true; smooth: true; mipmap: true; textureSize: Qt.size(Math.ceil(width * sharp), Math.ceil(height * sharp)) }
			sceneName: modelData.name; isLight: modelData.light; dress: modelData.dress
			fine: Living.quality; dpr: root.wall.devicePixelRatio
			readonly property bool wakes: root.awake && Living.enabled && !Living.lowPower
			hourArc: wakes ? Living.hourArc : 0; windSpeed: wakes ? WeatherState.wind : 0
			frozen: !wakes || Water.reduced
		}
	}
	// It comes to life when it stays in the middle for a moment, not when it is only passed: it moves
	// as on arriving at a workspace, then rests. If you go on meanwhile, the movement runs out.
	property bool awake: false
	readonly property bool plays: looked && spec !== null && wall.open && !spilt && near > 0.2
	onPlaysChanged: plays ? stir.restart() : stir.stop()
	Component.onCompleted: if (plays) stir.restart()
	Timer {
		id: stir
		interval: 90
		onTriggered: {
			Living.sampleHour();
			root.awake = true;
			for (const kind of ["arrive", "workspace"]) root.scene?.react(kind, root.wall.way, 0.5, 0.5);
		}
	}
	readonly property bool ready: spec ? scene !== null : still.status === Image.Ready
	readonly property bool broken: !spec && still.status === Image.Error
	readonly property bool done: ready || broken
	onDoneChanged: if (done) here()
	Spring { id: come; to: root.ready ? 1 : 0; feel: Water.calm; epsilon: 0.004 }
	// It was the wallpaper already when it came into sight, so the bubble is just empty and does not burst.
	property bool bare: false
	onSpiltChanged: if (!spilt) bare = false
	onPathChanged: { bare = spilt; awake = false; come.from(spec ? 1 : 0); if (plays) stir.restart(); }
	// How empty the bubble is, apart from bursting. On the way back it fills only as the wall's circle
	// closes, so that the picture is never seen twice.
	readonly property real out: bare ? 1 : comes ? Math.min(1, Wallpaper.opening / 0.08) : 0
	readonly property real clear: { foam.steps; return Math.max(foam.at(i).empty, out); }

	function wide(item): real { return item instanceof Image ? item.implicitWidth : item?.width ?? 0; }
	function high(item): real { return item instanceof Image ? item.implicitHeight : item?.height ?? 0; }

	Soap {
		id: soap
		foam: root.foam; index: root.i
		readonly property World before: root.wall.world(root.i - 1)
		readonly property World after: root.wall.world(root.i + 1)
		picture: root.picture; fit: root.fit; heart: root.heart
		pictureBefore: before?.picture ?? null; fitBefore: before?.fit ?? fit; heartBefore: before?.heart ?? heart
		pictureAfter: after?.picture ?? null; fitAfter: after?.fit ?? fit; heartAfter: after?.heart ?? heart
		wall: root.wall.small; sun: root.wall.sun; glow: root.wall.glow
		dim: (1 - Math.max(0, root.near)) * (Theme.lightTheme ? 0.16 : 0.34)
		ink: Theme.base; drop: root.wall.pill; night: !Theme.lightTheme
		empty: Math.max(root.painted && root.stands && !root.wall.formed ? root.ready ? 0 : 1 : 1 - come.value, root.out)
		skin: root.painted ? 0 : 1
		transform: [
			Scale {
				xScale: root.grown
				yScale: root.grown
				origin.x: { root.foam.steps; return root.foam.at(root.i).x - soap.x; }
				origin.y: { root.foam.steps; return root.foam.at(root.i).y - soap.y; }
			},
			Translate { x: root.off.x; y: root.off.y }
		]
	}
	// A disc behind the mark, so that it can be seen on any picture.
	Rectangle {
		visible: mark.visible; anchors.centerIn: mark; width: mark.size * 1.7; height: width
		radius: width / 2; opacity: mark.opacity
		color: Theme.alpha(Theme.base, 0.78)
	}
	// The mark in a bubble: a tick for the wallpaper that is tried on, or a sign that the picture cannot be read.
	Symbol {
		id: mark
		readonly property bool says: root.spilt || root.broken || root.marked
		visible: says && !root.wall.plain && root.r > 20 && opacity > 0
		opacity: root.broken || !root.spilt ? 1 : root.clear
		x: { root.foam.steps; return root.foam.at(root.i).x - width / 2; }
		y: { root.foam.steps; return root.foam.at(root.i).y - height / 2 + (root.marked && !root.spilt ? root.r * 0.68 : 0); }
		text: root.broken ? "broken_image" : "check"; size: Math.round(root.foam.small * 0.5); color: root.broken ? Theme.soft : Theme.mark
	}
}
