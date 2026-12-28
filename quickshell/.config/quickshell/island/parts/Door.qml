import Quickshell
import QtQuick
import qs
import qs.door
import qs.seseragi

// What the lock and the login look like: the wallpaper, the bird that lives in it (door/Scene.qml),
// the time, and a twig to type on. All of it only shows the state in "talk". The bird's world is in a
// Loader: if it is missing or broken, the wallpaper, the time and the field still work, and without
// the wallpaper there is a plain sun.
FocusScope {
	id: root
	required property DoorTalk talk
	// Without the wallpaper and the bird's world: for a lock that has crashed twice in a row.
	property bool plain: false
	// Without the bird's world only: for the island's copy of a lock whose world was broken.
	property bool bare: false
	// Which wallpaper, and the state of its scene: DoorPaper.qml, Living.wall().
	property var paper: null
	readonly property Item wall: ground.item
	// Where the bird flies in from when the lock starts. Null: it is there already.
	property var comes: null
	property bool login: false
	property string who: ""
	// What the edge shows (see DoorEdge).
	property var known: ({})
	// Hints for keys, shown while there is no message.
	property var keys: []
	// What greeter.qml adds: the choice of a desktop.
	default property alias more: extra.data
	// The password was right and the lock's part is done. The picture stands still from here, and the
	// island goes on from it (DoorWay). The login plays its whole way out before this.
	signal gone()
	// The island's copy of the lock: shown in full at once, and takes no keys.
	property bool copy: false
	// All that DoorWay needs to draw the same picture. Null if the world cannot give its state.
	function state(): var {
		const s = scene ? scene.state?.() ?? null : { plain, bare: true };
		if (s) { s.now = now.getTime(); s.paper = wall?.stands() ?? null; }
		return s;
	}
	// Call it when the window's scale has changed.
	function renew() { scene?.renew?.(); depth.item?.renew(); }
	// The time shown. It stops once the lock opens, so that the minute cannot change on the way out.
	property date now: new Date()
	Binding on now { when: !root.copy && !root.talk.open; value: clock.date; restoreMode: Binding.RestoreNone }

	readonly property real unit: Math.max(0.72, Math.min(height / 1080, width / 1080))
	readonly property Item scene: world.status === Loader.Ready && !(world.item.failed ?? false) ? world.item : null
	readonly property bool less: Water.reduced
	readonly property bool awake: talk.there && !talk.tired || talk.busy || talk.open

	// Each has a default for when there is no world.
	readonly property rect timeRoom: scene?.timeRoom ?? Qt.rect(width * 0.1, height * 0.13, width * 0.8, height * 0.3)
	readonly property rect fieldRoom: scene?.fieldRoom ?? Qt.rect(width * 0.5 - 260 * unit, height * 0.62, 520 * unit, height * 0.2)
	readonly property rect edgeRoom: scene?.edgeRoom ?? Qt.rect(40 * unit, height - 86 * unit, width - 80 * unit, 46 * unit)
	readonly property real middle: place.x + place.width / 2
	// Without a world there is no telling which colour can be read on the picture, so a veil covers it.
	readonly property color ink: scene?.ink ?? Theme.text
	// The same for the ground, where the field and the edge are.
	readonly property color groundInk: scene?.groundInk ?? ink
	// How to align the text in a room, by where that is on the screen: -1 left, 1 right, 0 centred.
	function side(room: rect): int { const m = (room.x + room.width / 2) / Math.max(1, width); return m < 0.42 ? -1 : m > 0.58 ? 1 : 0; }
	// Where the desktop will appear.
	readonly property point sunAt: scene?.sunAt ?? (
		wall ? Qt.point(wall.disc.x, wall.disc.y) : undefined
	) ?? Qt.point(sun.x + sun.width / 2, sun.y + sun.height / 2)
	readonly property real sunSize: scene?.sunRadius ?? wall?.disc.r ?? sun.width / 2

	function listen() { if (!copy) field.forceActiveFocus(); }
	Component.onCompleted: { listen(); if (talk.typed) shown = true; }

	// The first frame is the wallpaper alone, as the desktop left it. The lock gets the keyboard only with its
	// first frame, and on a busy machine the world takes a while to load, so it loads after that.
	property bool up: copy
	Connections { target: root.Window.window; enabled: !root.up; function onFrameSwapped() { root.up = true; } }

	// The world, the time and the field appear together once the world is ready, but after 250 ms
	// at the latest, and at once when a key is typed.
	property bool shown: copy
	readonly property bool ready: world.status === Loader.Error || plain || bare || (world.item?.failed ?? false) || (scene?.ready ?? false)
	onReadyChanged: if (ready) shown = true
	Timer { interval: 250; running: root.up && !root.shown; onTriggered: root.shown = true }
	Connections {
		target: root.talk
		function onTypedChanged() { root.shown = true; if (field.text !== root.talk.typed) field.text = root.talk.typed; }
	}

	// The light on the time (DoorDepth) loads one frame later. The time is still transparent in
	// that frame, so nothing is seen to be missing, and the lock appears sooner.
	property bool drawn: copy
	Connections { target: root.Window.window; enabled: root.shown && !root.drawn; function onFrameSwapped() { root.drawn = true; } }

	// A plain fade, for less motion. DoorWay and DoorDusk use it too.
	component Calm: Item {
		id: calm
		signal gone()
		function put(part: real) { melting.stop(); opacity = part; }
		function melt(part: real) { melting.stop(); melting.to = part; melting.start(); }
		NumberAnimation {
			id: melting
			target: calm
			property: "opacity"
			duration: 320
			easing.type: Easing.InOutSine
			onFinished: if (to === 0) calm.gone()
		}
	}
	component Fade: Spring { feel: Water.calm; epsilon: 0.003 }
	Fade { id: here; to: root.shown ? 1 : 0 }
	Fade { id: seen; to: root.shown && root.scene ? 1 : 0; enabled: !root.copy }
	Fade { id: near; to: root.awake && !root.talk.open ? 1 : 0; feel: root.talk.open ? [0.18, 0] : Water.calm }
	// From here on nothing is drawn at all: see "dark" in DoorTalk.
	readonly property bool black: shade.value >= 0.998
	// The login fades to black behind the bird, because the desktop starts on a black screen. The lock
	// does not: its picture opens onto the desktop.
	readonly property real out: login && scene ? Math.max(0, Math.min(1, ((scene.flown ?? 0) - 0.45) / 0.4)) : 0
	Spring { id: shade; to: root.talk.open ? 0 : 1 - root.talk.light; feel: to > value ? [3.2, 0] : Water.calm; epsilon: 0.002 }
	// Fades with `part`. With less motion that is a plain fade, never a spring.
	component Soft: Item {
		property real part: 1
		property real calm: part
		visible: !root.black && opacity > 0.003; opacity: root.less ? calm : part
		Behavior on calm { enabled: root.less; NumberAnimation { duration: 420; easing.type: Easing.InOutSine } }
	}

	Rectangle { anchors.fill: parent; color: Theme.base; visible: !root.black }
	Loader {
		id: ground
		anchors.fill: parent
		// Only once the wallpaper is known, or another one would flash up first.
		active: !root.plain && root.paper !== null; visible: !root.black
		source: Qt.resolvedUrl("DoorWall.qml")
		onStatusChanged: if (status === Loader.Error) console.warn("the lock's wallpaper could not be loaded: it goes on without")
		onLoaded: {
			item.theme = Theme.walls;
			item.fades = !root.copy;
			item.paper = Qt.binding(() => root.paper);
			item.frozen = Qt.binding(() => root.less || root.black);
		}
	}
	// The veil for a wallpaper without a world: see `ink`.
	Rectangle {
		anchors.fill: parent
		color: Theme.base
		opacity: 0.62 * here.value
		visible: root.wall !== null && root.scene === null && root.ready && !root.black
	}
	// A plain sun, for when there is no wallpaper either.
	Rectangle {
		id: sun
		visible: !root.wall && root.shown && !root.black
		opacity: here.value * 0.9
		width: Math.min(root.width, root.height) * 0.62; height: width; radius: width / 2
		x: (root.width - width) / 2; y: root.height * 0.29 - width / 2
		gradient: Gradient {
			GradientStop { position: 0; color: Water.mix(Theme.base, Theme.hue("mauve"), 0.34) }
			GradientStop { position: 1; color: Water.mix(Theme.base, Theme.accent, 0.12) }
		}
	}
	Soft {
		anchors.fill: parent
		part: seen.value
		Loader {
			id: world
			anchors.fill: parent
			active: root.up && !root.plain && !root.bare
			source: Qt.resolvedUrl("DoorWorld.qml")
			onStatusChanged: if (status === Loader.Error) console.warn("the lock's world could not be loaded: it goes on without")
			onLoaded: {
				// Only the properties it has: its version may differ from this file's.
				const tell = {
					wall: () => root.wall, mood: () => root.mood, letters: () => Math.min(40, root.talk.typed.length),
					capitals: () => DoorKeys.capitals,
					weather: () => root.known.weather?.code ?? -1,
					night: () => root.known.weather?.night ?? (clock.hours < 7 || clock.hours >= 19),
					wrongs: () => root.talk.wrong,
					music: () => !!root.known.music?.playing, low: () => !!root.known.battery?.low, eye: () => root.eye,
					login: () => root.login,
					hour: () => root.login ? 6.2 : clock.hours + clock.minutes / 60
				};
				for (const name in tell) if (name in item) item[name] = Qt.binding(tell[name]);
				if (root.comes) Qt.callLater(() => root.scene?.arrive?.(root.comes));
			}
		}
	}
	// Where the lock itself stops: the bird is about to take off, and the field has faded out.
	readonly property bool poised: talk.open && !login && (scene?.poised ?? false) && near.value < 0.003
	onPoisedChanged: if (poised && !copy) leave()
	Connections { target: root.scene; ignoreUnknownSignals: true; function onGone() { root.leave(); } }

	// The bird shakes its head for about a second; the message stays.
	property bool refusing: false
	Timer { id: over; interval: root.talk.wrong > 2 ? 1500 : 1100; onTriggered: root.refusing = false }
	Connections { target: root.talk; function onBadChanged() { root.refusing = root.talk.bad; if (root.refusing) over.restart(); } }
	readonly property string mood: talk.open ? "open" : refusing ? "no" : talk.busy ? "looking" : !talk.there ? "asleep"
		: talk.tired || talk.barred && !talk.typed ? "tired" : "awake"

	// The password was right. The world plays its way out, but the timer limits how long that may take.
	property bool left_: false
	function leave() { if (talk.open && !left_ && !copy) { left_ = true; scene?.hold?.(); gone(); } }
	Timer {
		interval: (root.login ? 800 : root.scene ? 450 : 160) / Water.speed
		running: root.talk.open && !root.copy
		onTriggered: root.leave()
	}

	// --- The time, in the picture: in front of the sky and behind the bird.
	SystemClock { id: clock; precision: SystemClock.Minutes }
	// It counts to the next minute, and that stands still while the machine sleeps. So whoever comes back makes it look again.
	Connections {
		target: root.talk
		function onTouched() { if (Math.abs(Date.now() - clock.date) > 61000) { clock.enabled = false; clock.enabled = true; } }
	}
	Item { id: front; anchors.fill: parent }
	Soft {
		id: time
		parent: root.scene?.behind ?? front
		part: here.value
		x: root.timeRoom.x; y: root.timeRoom.y; width: root.timeRoom.width; height: root.timeRoom.height
		readonly property real size: Math.round(Math.min(height * 0.7, width * 100 / Math.max(1, figures.wide(100))))
		readonly property int side: root.side(root.timeRoom)
		Loader {
			id: depth
			anchors.fill: parent
			active: root.scene !== null && root.drawn
			source: Qt.resolvedUrl("DoorDepth.qml")
			onStatusChanged: if (status === Loader.Error) console.warn("the time stays flat")
			onLoaded: {
				item.figures = figures;
				const tell = {
					size: () => time.size, ink: () => root.ink, light: () => root.scene?.light, shadow: () => root.scene?.shade
				};
				for (const name in tell) item[name] = Qt.binding(tell[name]);
			}
		}
		// The digits are spaced by the width of their ink, because digits of one width
		// would leave a hole beside every 1. They are measured at 100 px.
		Item {
			id: figures
			readonly property string text: Qt.formatDateTime(root.now, "HH:mm")
			readonly property var look: ({ family: Theme.clock, weight: Theme.clockWeight, features: ({ lnum: 1 }), axes: Theme.clockAxes })
			readonly property real gap: 7
			// The ink rectangle of each sign, 0 to 9 and the colon.
			readonly property var ink: {
				const o = {};
				for (let i = 0; i < measures.count; i++) { const m = measures.objectAt(i); if (m) o[m.text] = m.tightBoundingRect; }
				return o;
			}
			// Roll centres a digit in a box as wide as the widest. This is the room on its left there.
			readonly property var middling: {
				const o = {}; let wide = 0;
				for (let i = 0; i < measures.count; i++) { const m = measures.objectAt(i); if (m && m.text !== ":") wide = Math.max(wide, m.advanceWidth); }
				for (let i = 0; i < measures.count; i++) {
					const m = measures.objectAt(i);
					if (m) o[m.text] = m.text === ":" ? 0 : (wide - m.advanceWidth) / 2;
				}
				return o;
			}
			function at(i: int): real {
				let x = 0;
				for (let k = 0; k < i; k++) x += (ink[text[k]]?.width ?? 60) + gap;
				return x - (ink[text[i]]?.x ?? 0) - (middling[text[i]] ?? 0);
			}
			// The width of four of the widest digit, so that the size stays the same all day.
			function wide(size: real): real {
				let w = 0;
				for (const n in ink) if (n !== ":") w = Math.max(w, ink[n].width);
				return ((w || 60) * 4 + (ink[":"]?.width ?? 20) + gap * 4) * size / 100;
			}
			readonly property real long: { let w = -gap; for (const c of text) w += (ink[c]?.width ?? 60) + gap; return w; }
			// The room left beside a time that is narrower than the widest.
			readonly property real slack: (wide(100) - long) * (1 + time.side) / 2
			width: Math.ceil(wide(time.size)); height: first.implicitHeight
			x: Math.round((parent.width - width) * (1 + time.side) / 2)
			// The height of the ink. The time is centred by it, because a line has empty space above its digits.
			readonly property real high: (ink["0"]?.height ?? 74) * time.size / 100
			y: Math.round((parent.height - high - time.size * 0.13 - date.height) / 2 + high - first.baselineOffset)
			Instantiator {
				id: measures
				model: ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", ":"]
				TextMetrics {
					required property string modelData
					text: modelData
					font {
						family: figures.look.family
						pixelSize: 100
						weight: figures.look.weight
						features: figures.look.features
						variableAxes: figures.look.axes
					}
				}
			}
			Repeater {
				model: 5
				Roll {
					required property int index
					text: figures.text[index]
					x: stands.value
					Spring {
						id: stands
						to: (figures.slack + figures.at(index)) * time.size / 100
						feel: Water.calm
						enabled: root.shown && !root.less && !time.fresh
					}
					color: root.ink
					feel: Water.calm
					font: first.font
				}
			}
			Text {
				id: first; visible: false
				text: "0"
				font {
					family: figures.look.family
					pixelSize: Math.max(1, time.size)
					weight: figures.look.weight
					features: figures.look.features
					variableAxes: figures.look.axes
				}
			}
		}
		// The digits slide only for a new minute, not when the size changes.
		property bool fresh: true
		onSizeChanged: { fresh = true; settle.restart(); }
		Timer { id: settle; interval: 400; running: true; onTriggered: time.fresh = false }
		Label {
			id: date
			x: Math.round((parent.width - width) * (1 + time.side) / 2)
			// Otherwise the lock antialiases it in grey and the island with subpixels, and the text would
			// change visibly at the handover.
			renderType: Text.CurveRendering
			y: Math.round(figures.y + first.baselineOffset + time.size * 0.13)
			// One line in the font of the bars' date.
			text: Qt.formatDateTime(root.now, "dddd d MMMM")
			color: root.ink
			font { pixelSize: Math.round(Math.max(18, time.size * 0.2)); weight: Font.Bold }
		}
	}

	// --- The password field.
	Soft {
		id: place
		// Aligned to the same side as the time. On the left the twig itself begins where the time does.
		readonly property int side: root.side(root.fieldRoom)
		x: root.fieldRoom.x + (root.fieldRoom.width - width) * (1 + side) / 2 - (side < 0 ? (width - twig.width) / 2 : 0)
		// The message must end above the edge's line, if that is below the field. A long one pushes the field up.
		readonly property real floor: root.edgeRoom.y > root.fieldRoom.y ? root.edgeRoom.y + root.edgeRoom.height - edge.implicitHeight
			: root.height
		readonly property real head: root.who ? 36 * root.unit : 0
		Spring { id: needs; to: Math.max(52 * root.unit, said.implicitHeight) + 82 * root.unit; feel: Water.calm }
		y: Math.min(root.fieldRoom.y + head, floor - needs.value)
		width: Math.min(root.fieldRoom.width, 540 * root.unit); height: root.fieldRoom.height
		part: here.value * near.value

		Twig {
			id: twig
			anchors.horizontalCenter: parent.horizontalCenter
			y: 42 * root.unit
			width: Math.min(500 * root.unit, parent.width); height: 24 * root.unit
			unit: root.unit
			ink: root.groundInk
			there: root.less ? 1 : 0.35 + 0.65 * near.value
			letters: root.talk.hidden && !root.reading ? root.talk.typed.length : 0
			busy: root.talk.busy; bad: root.talk.bad; open: root.talk.open
		}
		// The prompt while the field is empty, and what is typed while Tab or the eye is
		// held down (or always, for the login's name).
		Label {
			readonly property bool plainly: root.talk.typed !== "" && (root.reading || !root.talk.hidden)
			anchors { horizontalCenter: parent.horizontalCenter; bottom: twig.top; bottomMargin: 5 * root.unit }
			width: Math.min(implicitWidth, place.width)
			visible: plainly || root.talk.typed === "" && !root.talk.busy && !root.talk.open
			text: plainly ? root.talk.typed : root.talk.wanted
			elide: Text.ElideLeft
			color: root.groundInk
			// Hidden while berries still fall from the twig.
			opacity: plainly ? 1 : twig.clear
			font {
				family: plainly && root.talk.hidden ? Theme.mono : Theme.display
				pixelSize: 27 * root.unit
				weight: plainly && root.talk.hidden ? Font.Normal : Theme.displayWeight
				variableAxes: plainly && root.talk.hidden ? ({}) : Theme.axes
			}
		}
		Label {
			anchors { horizontalCenter: parent.horizontalCenter; bottom: twig.top; bottomMargin: 42 * root.unit }
			visible: root.who !== ""
			width: Math.min(implicitWidth, twig.width)
			text: root.who; color: root.groundInk
			font { family: Theme.display; pixelSize: 30 * root.unit; weight: Theme.displayWeight; variableAxes: Theme.axes }
		}
		Symbol {
			anchors { left: twig.right; leftMargin: 10 * root.unit; verticalCenter: twig.verticalCenter }
			visible: root.talk.hidden && root.talk.typed !== ""
			text: root.reading ? "visibility" : "visibility_off"; size: 21 * root.unit; color: root.groundInk
			opacity: look.containsMouse || root.reading ? 1 : 0.7
			MouseArea { id: look; anchors { fill: parent; margins: -8 } hoverEnabled: true; cursorShape: Qt.PointingHandCursor }
		}

		// The message, and below it Caps Lock, the layout and the key hints.
		Column {
			id: said
			anchors { horizontalCenter: parent.horizontalCenter; top: twig.bottom; topMargin: 12 * root.unit }
			spacing: 7 * root.unit
			Row {
				anchors.horizontalCenter: parent.horizontalCenter
				visible: root.talk.say !== ""
				spacing: 8 * root.unit
				Symbol {
					visible: text !== ""; anchors.top: parent.top
					text: root.talk.symbol
					size: 22 * root.unit
					color: root.groundInk
				}
				// A second sentence starts a new line, which looks better than a wrap in the middle. The line
				// ends it, so it needs no full stop.
				Label {
					text: root.talk.say.replace(/\.$/, "").replace(/\. /g, "\n")
					width: Math.min(implicitWidth, place.width - 30 * root.unit)
					wrapMode: Text.Wrap
					elide: Text.ElideNone
					color: root.groundInk
					font { pixelSize: 19 * root.unit; weight: Font.Medium }
				}
			}
			Row {
				anchors.horizontalCenter: parent.horizontalCenter
				spacing: 18 * root.unit
				Row {
					visible: DoorKeys.capitals && root.talk.hidden && !root.talk.bad
					spacing: 8 * root.unit
					Symbol { text: "keyboard_capslock"; size: 22 * root.unit; color: root.groundInk }
					Label { text: "Caps Lock is on"; color: root.groundInk; font { pixelSize: 19 * root.unit; weight: Font.Medium } }
				}
				Row {
					visible: DoorKeys.layout !== ""
					spacing: 6 * root.unit
					Symbol { text: "keyboard"; size: 20 * root.unit; color: root.groundInk }
					Label {
						text: DoorKeys.layout; color: root.groundInk; font { pixelSize: 17 * root.unit; underline: change.containsMouse }
						MouseArea { id: change; anchors { fill: parent; margins: -6 } hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: DoorKeys.next() } }
				}
				Repeater {
					model: root.talk.say ? [] : root.keys
					Row {
						required property var modelData
						spacing: 8 * root.unit
						// The key as a cap, as in the panels' hints.
						Rectangle {
							width: cap.implicitWidth + 14 * root.unit; height: words.height; radius: 7 * root.unit
							color: "transparent"
							border { width: Math.max(1, 1.5 * root.unit); color: Theme.alpha(root.groundInk, 0.5) }
							Label { id: cap; anchors.centerIn: parent; text: modelData[0]; color: root.groundInk; font.pixelSize: 15 * root.unit }
						}
						Label { id: words; text: modelData[1]; color: root.groundInk; font.pixelSize: 17 * root.unit }
					}
				}
			}
		}
	}
	Soft { id: extra; anchors.fill: parent; part: here.value * near.value }

	Soft {
		x: root.edgeRoom.x; width: root.edgeRoom.width
		// Where the edge is at the top, two lines need more than its room.
		y: Math.max(8 * root.unit, root.edgeRoom.y + root.edgeRoom.height - height); height: edge.implicitHeight
		part: here.value * near.value
		DoorEdge {
			id: edge; anchors.fill: parent
			known: root.known
			ink: root.groundInk
			unit: root.unit; tall: root.height > root.width || width < 980 * unit
			onAsked: what => root.talk.asked(what)
		}
	}

	Night { anchors.fill: parent; part: root.black ? 1 : Math.max(shade.value, root.out) }

	// The password is readable only while Tab or the eye is held, and for 5 seconds at most.
	readonly property bool reading: (tab || look.pressed) && field.activeFocus && !tired
	property bool tab: false
	property bool tired: false
	readonly property bool wants: tab || look.pressed
	onWantsChanged: tired = false
	Timer { interval: 5000; running: root.reading; onTriggered: root.tired = true }

	// The real text field, invisible: the twig shows what is in it. It is always there,
	// even while the lock is dark, so that no key is lost.
	TextInput {
		id: field
		enabled: !root.copy
		opacity: 0
		focus: true
		width: 1; height: 1; clip: true
		echoMode: TextInput.Password
		// PAM takes no more than this.
		maximumLength: 511
		cursorDelegate: Item { }
		// Catches the middle button, which would paste.
		MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onPressed: root.listen() }
		onTextEdited: root.talk.typed = text
		onAccepted: root.talk.enter()
		onActiveFocusChanged: if (!activeFocus) root.tab = false
		Keys.priority: Keys.BeforeItem
		Keys.onPressed: event => {
			DoorKeys.pressed(event);
			root.talk.touch();
			const only = event.modifiers & (Qt.ControlModifier | Qt.MetaModifier);
			event.accepted = true;
			// No pasting: holding Tab would show what was copied on the desktop.
			if (event.matches(StandardKey.Paste) || event.key === Qt.Key_Paste) return;
			// Holding Enter down counts once.
			if (event.isAutoRepeat && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)) return;
			if (event.key === Qt.Key_Escape) {
				if (root.talk.typed || root.talk.busy) { root.talk.typed = ""; root.talk.asked("stop"); } else root.talk.asked("back");
			}
			else if (only === Qt.ControlModifier && event.key === Qt.Key_U) root.talk.typed = "";
			else if (only === Qt.MetaModifier && event.key === Qt.Key_Space) DoorKeys.next();
			else if (event.key === Qt.Key_Tab) {
				if (root.talk.hidden && root.talk.typed) { if (!event.isAutoRepeat) root.tab = true; } else root.talk.asked("other");
			}
			else if (event.key === Qt.Key_Backtab) root.talk.asked("other");
			else if ([Qt.Key_MediaPlay, Qt.Key_MediaPause, Qt.Key_MediaTogglePlayPause].includes(event.key)) root.talk.asked("play");
			else if (event.key === Qt.Key_MediaNext) root.talk.asked("next");
			else if (event.key === Qt.Key_MediaPrevious) root.talk.asked("previous");
			else if (event.key === Qt.Key_VolumeUp) root.talk.asked("volume 5");
			else if (event.key === Qt.Key_VolumeDown) root.talk.asked("volume -5");
			else if (event.key === Qt.Key_VolumeMute) root.talk.asked("mute");
			else event.accepted = false;
		}
		Keys.onReleased: event => {
			DoorKeys.released(event);
			if (event.key === Qt.Key_Tab &&!event.isAutoRepeat) root.tab = false;
			if (event.key === Qt.Key_Super_L || event.key === Qt.Key_Super_R || event.key === Qt.Key_Alt) DoorKeys.look();
		}
	}

	// Moving the pointer wakes the lock too, but not a pointer that is just there when it starts.
	property point eye: Qt.point(-1, -1)
	property point from: Qt.point(-1, -1)
	HoverHandler {
		enabled: !root.copy
		cursorShape: root.awake ? Qt.ArrowCursor : Qt.BlankCursor
		onHoveredChanged: if (!hovered) { root.eye = Qt.point(-1, -1); root.from = root.eye; }
		onPointChanged: {
			const p = point.position;
			if (!hovered) return;
			if (root.from.x < 0) { root.from = Qt.point(p.x, p.y); return; }
			// This signal also comes with every frame, so only a pointer that has really moved counts.
			if (Math.hypot(p.x - root.from.x, p.y - root.from.y) < (root.talk.there ? 1 : 6)) return;
			root.from = Qt.point(p.x, p.y);
			root.eye = root.from;
			root.talk.touch();
		}
	}
	TapHandler { enabled: !root.copy; onTapped: { root.talk.touch(); root.listen(); } }
}
