import QtQuick
import Quickshell

// A strand of soap bubbles to try out: `PICTURES="/a.png /b.png" qs -p seseragi/strand.qml`.
// Left and Right select, Space bursts the large one and fills it again, the pointer drags
// the strand, Escape sends it back into its box and Enter brings it out.
//
//     GROUND=/wall.png              the picture behind
//     SUN="0.3 0.5 #f0e6c8"         where the moon stands in it, and its colour
//     HEARTS="0.3,0.5,1.5 0.5,0.5"  where to look in each picture, and how close
//     HOME_AT="6 300 34 200"        the box the bubbles come out of: x, y, width, height
//     SIZE=1920x1080  PLACE=2  LIGHT=1
//
// FILM="DIR 6 out@0 go4@0.8 burst@1.6 end@2.4" plays those acts at those seconds, in steps of
// 1/60 s, and saves every sixth frame in DIR, from keep@ on if there is one. Other acts:
//
//     home@ refill@
//     pull-20@    takes the strand and moves it 20 pixels to the left in each step; loose@ lets go
//     press80@    dents the large one by 80 of 100; press-60@ draws it to the pointer
FloatingWindow {
	id: win
	title: "Strand"
	readonly property var pictures: (Quickshell.env("PICTURES") || "").split(" ").filter(p => p)
	readonly property var hearts: (Quickshell.env("HEARTS") || "").split(" ").filter(h => h).map(h => h.split(",").map(Number))
	readonly property var sun: (Quickshell.env("SUN") || "0.34 -0.5 #ffffff").split(" ")
	readonly property bool light: Quickshell.env("LIGHT") === "1"
	readonly property color ink: light ? "#dce0e8" : "#11111b"
	readonly property var wide: (Quickshell.env("SIZE") || "1920x1080").split("x").map(Number)
	implicitWidth: wide[0]; implicitHeight: wide[1]
	color: ink
	property int chosen: Number(Quickshell.env("PLACE") || 0)
	property bool out: false
	readonly property var box: (Quickshell.env("HOME_AT") || "").split(" ").filter(w => w).map(Number)
	// The hand in the film: where it is, and how far it goes in each step.
	property real handX: 0
	property real pull: 0

	Item {
		id: stage
		function faceOf(i: int): Item { return i >= 0 && i < faces.count ? faces.itemAt(i) : null; }
		function fitOf(face: Item, soap: Soap, i: int): size {
			return face ? soap.cover(face.implicitWidth, face.implicitHeight, win.hearts[i]?.[2] ?? 1) : Qt.size(1, 1);
		}
		function heartOf(i: int): point { const h = win.hearts[i]; return h ? Qt.point(h[0], h[1]) : Qt.point(0.5, 0.5); }
		Image { id: small; visible: false; source: Quickshell.env("GROUND") || ""; sourceSize: Qt.size(24, 15) }
		width: win.wide[0]; height: win.wide[1]
		Image { anchors.fill: parent; source: Quickshell.env("GROUND") || ""; fillMode: Image.PreserveAspectCrop }
		Rectangle { anchors.fill: parent; color: win.ink; opacity: 0.55 }
		Rectangle {
			x: strand.home.x; y: strand.home.y; width: strand.home.width; height: strand.home.height
			radius: height / 2
			color: win.ink
		}
		Foam {
			id: strand
			count: win.pictures.length; place: win.chosen; out: win.out
			area: Qt.size(stage.width, stage.height)
			home: win.box.length === 4 ? Qt.rect(...win.box) : Qt.rect(stage.width / 2 - 100, 8, 200, 34)
		}
		Spout { foam: strand; color: win.ink }
		Repeater {
			id: faces
			model: win.pictures
			Image {
				required property string modelData
				source: "file://" + modelData
				visible: false
				sourceSize.height: Math.ceil(2 * strand.large)
				fillMode: Image.PreserveAspectFit
				mipmap: true
			}
		}
		Repeater {
			model: win.pictures.length
			Soap {
				required property int modelData
				readonly property Image face: stage.faceOf(modelData)
				foam: strand; index: modelData; z: strand.at(modelData).near
				picture: face; fit: stage.fitOf(face, this, modelData); heart: stage.heartOf(modelData)
				wall: small; sun: Qt.point(Number(win.sun[0]), Number(win.sun[1])); glow: win.sun[2]
				pictureBefore: stage.faceOf(modelData - 1); pictureAfter: stage.faceOf(modelData + 1)
				dim: 0.35 * (1 - strand.at(modelData).near)
				ink: win.ink
				night: !win.light
				fitBefore: stage.fitOf(pictureBefore, this, modelData - 1)
				fitAfter: stage.fitOf(pictureAfter, this, modelData + 1)
				heartBefore: stage.heartOf(modelData - 1); heartAfter: stage.heartOf(modelData + 1)
			}
		}
		MouseArea {
			anchors.fill: parent
			focus: true
			onPressed: e => strand.take(e.x, e.y)
			onPositionChanged: e => strand.drag(e.x, e.y)
			onReleased: win.chosen = strand.letGo()
			Keys.onPressed: e => {
				if (e.key === Qt.Key_Left) win.act("go" + (win.chosen - 1));
				else if (e.key === Qt.Key_Right) win.act("go" + (win.chosen + 1));
				else if (e.key === Qt.Key_Space) win.act(strand.at(win.chosen).empty > 0.5 ? "refill" : "burst");
				else if (e.key === Qt.Key_Escape) win.act("home");
				else if (e.key === Qt.Key_Return) win.act("out");
			}
		}
	}
	function act(what: string) {
		const b = strand.at(chosen), n = Number(what.replace(/^[a-z]+/, ""));
		if (what === "out") out = true;
		else if (what === "home") out = false;
		else if (what === "keep") keeps = true;
		else if (what === "burst") strand.burst(chosen, b.x - 0.35 * b.r, b.y - 0.3 * b.r);
		else if (what === "refill") strand.refill(chosen);
		else if (what.startsWith("pull")) { if (!strand.held) strand.take(handX = b.x, b.y); pull = n; }
		else if (what === "loose") { pull = 0; chosen = strand.letGo(); }
		else if (what.startsWith("press")) strand.poke(chosen, b.x + 0.55 * b.r, b.y - 0.3 * b.r, n / 100);
		else if (what.startsWith("go")) chosen = Math.max(0, Math.min(pictures.length - 1, n));
	}

	// The film.
	readonly property var film: (Quickshell.env("FILM") || "").split(" ").filter(w => w)
	property var acts: []
	property int step: 0
	property bool keeps: true
	property int kept: 0
	function next() {
		for (;;) {
			while (acts.length && acts[0].at * 60 <= step + 0.001) {
				const a = acts.shift();
				if (a.what === "end") { console.log("SAVED", kept); Qt.quit(); return; }
				act(a.what);
			}
			if (strand.held) strand.drag(handX += pull, strand.area.height / 2);
			if (strand.moving) strand.advance(1 / 60);
			step++;
			if (keeps && step % Number(film[1]) === 0) break;
		}
		Qt.callLater(() => stage.grabToImage(shot => {
			shot.saveToFile(film[0] + "/" + String(kept++).padStart(3, "0") + ".png");
			next();
		}));
	}
	Component.onCompleted: if (film.length) {
		Water.speed = 0; keeps = !film.some(w => w.startsWith("keep"));
		acts = film.slice(2).map(w => ({ what: w.split("@")[0], at: Number(w.split("@")[1]) }));
	} else act("out")
	Timer { running: win.film.length > 0; interval: 600; onTriggered: win.next() }
}
