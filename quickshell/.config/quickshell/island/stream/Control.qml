import Quickshell
import QtQuick
import qs
import qs.control
import qs.parts
import qs.seseragi
import "../names.mjs" as Names

// The control centre. On the left the switches, Wi-Fi and Bluetooth first and largest,
// then brightness and volume; on the right the look; along the bottom the ways to leave.
//
// Everything in it is a Spot with a name (control/Spot.qml). The arrows go to the
// nearest one that way, Enter uses it, and most have a letter that does the same
// from anywhere.
Widget {
	id: root
	insideWidth: 744; insideHeight: 476
	// The first one this machine has.
	readonly property string home: Radio.wifiThere || Radio.cable || Radio.other ? "wifi" : Radio.blueThere ? "blue" : "quiet"
	property string at: home
	property string armed: ""
	readonly property var spots: ({})
	onAtChanged: armed = ""
	onLiveChanged: { Audio.look(live); Radio.glance(live); if (live) Light.look(); else armed = ""; }
	onFreshens: { Audio.foresee(); Light.look(); }
	// A click on empty space disarms what waits for a second press.
	MouseArea { anchors.fill: parent; enabled: root.armed !== ""; onClicked: root.armed = "" }
	Timer { id: disarm; interval: 3000; onTriggered: root.armed = "" }
	says: ({
		at: at, armed: armed, wifi: wifi, blue: blue, going: Radio.wifiGoing || Radio.blueGoing, quiet: Notices.quiet, hushed: Notices.term,
		silenced: Audio.silenced, night: Night.said, warm: Night.warm, awake: Idle.awake, light: Light.level, volume: Audio.volume,
		muted: Audio.muted,
		theme: Theme.name, following: Theme.following, accent: Theme.choice, pointer: Pointers.choice, side: Desk.rail ? "left" : "top",
		calm: Water.reduced, tall: implicitHeight, levels: levels.rows,
		// The highlighted spots: there should never be more than one.
		lights: [tieLit, wayLit, levelLit, themeLit, hueLit, tipLit, oneLit, ways_.lit].filter(l => l.under).map(l => l.under.name),
		pours: themeLit.moving, still: Water.moving === 0 })

	// To the nearest spot that way. Distance off the line counts three times.
	function go(dx: int, dy: int) {
		const all = Object.values(spots).filter(s => s && s.visible && s.enabled).map(s => {
			const p = s.mapToItem(inside, 0, 0);
			return { name: s.name, x: p.x, y: p.y, w: s.width, h: s.height };
		});
		const me = all.find(s => s.name === at);
		if (!me) { at = home; return; }
		// The row of pointers is shorter than the accents above it: from there, and from
		// below, go to the pointer in use.
		if (dy > 0 && at.startsWith("accent ") || dy < 0 && (at === "paper" || at === "follow")) {
			at = "pointer " + Pointers.choice;
			return;
		}
		// A short row of accents ends before the pictures above it and the pointers below it do: on
		// the way down and up it is still the next one, and there is nothing to its right.
		const ofRow = at.startsWith("accent ") ? dx > 0
			: dy > 0 ? !!Theme.about(at.slice(6)).light && at.startsWith("theme ") : dy < 0 && at.startsWith("pointer ");
		const off = (a, b, c, d) => Math.max(0, c - b, a - d);
		let best = "", least = 1e9;
		for (const s of all) {
			if (s === me || ofRow && !s.name.startsWith("accent ")) continue;
			const far = dx > 0 ? s.x - me.x - me.w : dx < 0 ? me.x - s.x - s.w : dy > 0 ? s.y - me.y - me.h : me.y - s.y - s.h;
			if (far < -4) continue;
			const beside = dx ? off(me.y, me.y + me.h, s.y, s.y + s.h) : off(me.x, me.x + me.w, s.x, s.x + s.w);
			// Aligned by their middles or by their near edges.
			const middle = dx ? Math.min(Math.abs(s.y + s.h / 2 - me.y - me.h / 2), Math.abs(s.y - me.y))
				: Math.min(Math.abs(s.x + s.w / 2 - me.x - me.w / 2), Math.abs(s.x - me.x));
			const cost = Math.max(0, far) + 3 * beside + 0.1 * middle + 0.001 * (dx ? s.y : s.x);
			if (cost < least) { least = cost; best = s.name; }
		}
		if (best) at = best;
	}
	// The next theme may not have the chosen accent.
	Connections {
		target: Theme
		function onNamesChanged() {
			const was = root.at.startsWith("accent ") ? Theme.data.wears?.[root.at.slice(7)] : "";
			if (was) root.at = "accent " + was;
		}
	}
	function turn(by: int, fine: bool) {
		const d = by * (fine ? 0.01 : 0.05);
		if (at === "light") Light.set(Math.round((Light.level + d) * 100) / 100);
		else if (at === "sound") Audio.set(Math.round((Audio.volume + d) * 100) / 100);
		else go(by, 0);
	}
	function flip() {
		const to = Theme.pairOf(asked || Theme.name);
		at = "theme " + to;
		wear(to);
	}
	// The highlights are not yet where they belong. What is left of their way at the end is less than one sees.
	readonly property bool pours: live && [tieLit, wayLit, levelLit, themeLit, hueLit, tipLit, oneLit].some(l => {
		const p = l.pour, last = p.goal ? 1 - p.there : p.there;
		return p.moving && (last > 0.04 || p.goal && [p.headX - p.x - p.width / 2, p.tailX - p.x - p.width / 2, p.headY - p.y - p.height / 2,
			p.tailY - p.y - p.height / 2].some(d => Math.abs(d) > 1));
	})
	onPoursChanged: Desk.pours = pours
	Component.onDestruction: if (pours) Desk.pours = false
	readonly property var way: Leaving.way(at)
	// While it is turning on or off it says so.
	readonly property string blue: Radio.blueGoing ? Names.say.wait : Radio.blueBrief
	readonly property string wifi: Radio.wifiGoing ? Names.say.wait : Radio.wifiSaid
	// The widget with the rest of it, where there is one.
	function more(name: string) {
		const to = { wifi: "links", blue: "links", mic: "sound", sound: "sound", side: "bar" }[name];
		if (to === "bar") Signs.back = "control";
		if (to) Desk.open(to);
	}
	// The theme that was just asked for, until it is there: what the keys do goes by it already.
	property string asked: ""
	Timer { id: late; interval: 3000; onTriggered: root.asked = "" }
	Connections { target: Theme; function onNameChanged() { if (Theme.name === root.asked) root.asked = ""; } }
	function wear(name: string) {
		if (asked || name !== Theme.name) { asked = name; late.restart(); }
		// The new look comes out of its picture here.
		const s = spots["theme " + name], p = s?.mapToItem(null, s.width / 2, s.height / 2);
		Theme.wear(name, live && p ? Qt.point(p.x, p.y) : null);
	}
	function use(name: string) {
		if (name.startsWith("theme ")) { wear(name.slice(6)); return; }
		if (name.startsWith("accent ")) { Theme.chooseAccent(name.slice(7)); return; }
		if (name.startsWith("pointer ")) { Pointers.choose(name.slice(8)); return; }
		switch (name) {
		case "wifi": if (Radio.wifiThere) Radio.toggleWifi(); else Desk.open("links"); break;
		case "blue": Radio.toggleBlue(); break;
		case "quiet": Notices.hush(!Notices.quiet, 0); break;
		case "mic": Audio.toggleSource(); break;
		case "night": Night.flip(); break;
		case "awake": Idle.keep(""); break;
		case "sound": Audio.toggle(); break;
		case "follow": Theme.setFollow(!Theme.following); break;
		case "paper": Desk.open("wallpapers"); break;
		case "side": Desk.toggleRail(); break;
		case "calm": Memory.put("calm", !Water.reduced); break;
		default: {
			const w = Leaving.way(name);
			if (!w) return;
			if (w.twice && armed !== name) { armed = name; disarm.restart(); return; }
			armed = "";
			Desk.close();
			Leaving.go(w);
		}
		}
	}
	readonly property string verb: {
		if (at.startsWith("theme ")) return at.slice(6) === (asked || Theme.name) ? "" : "Use this";
		if (at.startsWith("accent ")) return at.slice(7) === Theme.wears || at.slice(7) === Theme.choice ? "" : "Use this";
		if (at.startsWith("pointer ")) return at.slice(8) === Pointers.choice ? "" : "Use this";
		switch (at) {
		case "wifi": return !Radio.wifiThere ? "Open" : Radio.wifiBlocked || Radio.wifiGoing ? "" : Radio.wifiOn ? "Turn off" : "Turn on";
		case "blue": return !Radio.blueThere || Radio.blueBlocked || Radio.blueGoing ? "" : Radio.blueOn ? "Turn off" : "Turn on";
		case "quiet": return Notices.quiet ? "Turn off" : "Turn on";
		case "mic": return !Audio.source ? "" : Audio.silenced ? "Unmute" : "Mute";
		case "night": return Night.used ? "Turn off" : Night.trouble ? "Try again" : "Turn on";
		case "awake": return Idle.awake ? "Let it sleep" : "Keep awake";
		case "sound": return Audio.muted ? "Unmute" : "Mute";
		case "light": return "";
		case "follow": return Theme.following ? "Turn off" : "Turn on";
		case "paper": return "Choose one";
		case "side": return Desk.rail ? "To the top" : "To the left";
		case "calm": return Water.reduced ? "Turn off" : "Turn on";
		}
		return armed ? "Yes" : way?.called ?? "";
	}
	readonly property bool level: at === "light" || at === "sound"
	// Always two lines of hints, or the panel would change its height.
	keys: [
		...(level ? [["↑ ↓", "Choose"], ["← →", at === "light" ? "Brightness" : "Volume"]] : [["← ↑ ↓ →", "Choose"]]),
		...(verb ? [["Enter", verb]] : []), ...(at === "night" ? [["− +", "Warmth"]] : at === "quiet" ? [["− +", "How long"]] : []), ...(at === "side" ? [["I", "Its items"]] : []),
		...(at === "wifi" || at === "blue" ? [["O", "Connections"]] : []), ...(Radio.wifiThere ? [["W", "Wi-Fi"]] : []),
		...(Radio.blueThere ? [["B", "Bluetooth"]] : []), ["D", "Do not disturb"], ...(Audio.source ? [["M", "Mic"]] : []), ["N", "Night"],
		["A", "Awake"], ["T", "Dark, light"], ["C", "Accent"], ["P", "Wallpaper"], ["S", "Bar"], ["R", "Motion"],
		...(armed ? [["Esc", "Back"]] : [])]
	Keys.onPressed: e => {
		if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return;
		e.accepted = true;
		const fine = !!(e.modifiers & Qt.ShiftModifier),
			letter = {
				[Qt.Key_W]: "wifi", [Qt.Key_B]: "blue", [Qt.Key_D]: "quiet", [Qt.Key_M]: "mic", [Qt.Key_N]: "night", [Qt.Key_A]: "awake",
				[Qt.Key_P]: "paper", [Qt.Key_S]: "side", [Qt.Key_R]: "calm"
			}[e.key];
		if (letter) {
			if (!e.isAutoRepeat && !spots[letter]?.enabled) Sounds.play("no");
			else if (!e.isAutoRepeat) { at = letter; if (letter === "night") Night.next(); else use(letter); }
			return;
		}
		switch (e.key) {
		case Qt.Key_Left: case Qt.Key_H: turn(-1, fine); break;
		case Qt.Key_Right: case Qt.Key_L: turn(1, fine); break;
		case Qt.Key_Up: case Qt.Key_K: go(0, -1); break;
		case Qt.Key_Down: case Qt.Key_J: go(0, 1); break;
		case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Space: if (!e.isAutoRepeat) use(at); break;
		case Qt.Key_Plus: case Qt.Key_Equal: if (at === "night") Night.step(1); else if (at === "quiet") Notices.longer(1); break;
		case Qt.Key_Minus: if (at === "night") Night.step(-1); else if (at === "quiet") Notices.longer(-1); break;
		case Qt.Key_I: if (!e.isAutoRepeat) more("side"); break;
		case Qt.Key_O: if (!e.isAutoRepeat) Desk.open("links"); break;
		case Qt.Key_T: if (!e.isAutoRepeat) flip(); break;
		case Qt.Key_C: Theme.chooseAccent(fine ? "previous" : "next"); at = "accent " + Theme.wears; break;
		default: e.accepted = false;
		}
	}
	Keys.onEscapePressed: e => { if (armed) armed = ""; else e.accepted = false; }

	readonly property real west: 356
	readonly property real east: insideWidth - west - Theme.room.gap
	readonly property real upper: insideHeight - 60 - Theme.room.gap

	// --- Wi-Fi and Bluetooth. Each has a way on to Connections.
	Card {
		id: ties
		width: root.west; height: 132; pad: 8
		Honey { id: tieNear; anchors.fill: parent }
		Honey { id: tieLit; anchors.fill: parent }
		component Tie: Switch {
			id: tie
			honey: tieNear; light: tieLit; lit: on ? "transparent" : Theme.hover
			grand: true; spare: 34
			width: ties.width - 16; height: 56
			Press {
				objectName: "more " + tie.name; visible: tie.able
				aloud: "All of " + tie.called
				parent: tie
				x: parent.width - width - 6; anchors.verticalCenter: parent.verticalCenter
				width: 30; height: 36; radius: Theme.round.inner
				lit: Theme.alpha(Theme.text, 0.1)
				onPressed: Desk.open("links")
				Symbol { anchors.centerIn: parent; text: "chevron_right"; size: 20; color: Theme.soft }
			}
		}
		Tie {
			readonly property bool cable: !Radio.wifiThere && (Radio.cable !== null || !!Radio.other && !Radio.other.wifi)
			readonly property bool air: !Radio.wifiThere && !!Radio.other?.wifi
			name: "wifi"; symbol: cable ? "lan" : used ? "wifi" : "wifi_off"; used: Radio.wifiOn || cable || air; able: Radio.wifiThere || cable || air
			called: cable ? Names.say.wired : Radio.wifiOn && (Radio.cable || Radio.other && !Radio.other.wifi) ? "Wi-Fi and wired" : "Wi-Fi"
			said: (cable || air) && Radio.other ? "Online" : cable ? "Connected" : root.wifi; busy: Radio.wifiGoing
		}
		Tie {
			y: 60
			name: "blue"
			symbol: used ? "bluetooth" : "bluetooth_disabled"
			called: "Bluetooth"
			said: root.blue
			used: Radio.blueOn
			able: Radio.blueThere
			busy: Radio.blueGoing
		}
	}

	// --- The other switches.
	Card {
		id: ways
		y: 132 + Theme.room.gap; width: root.west; height: 116; pad: 8
		readonly property real each: (width - 2 * pad - 4) / 2
		component Way: Switch { honey: wayNear; light: wayLit; lit: on ? "transparent" : Theme.hover }
		Honey { id: wayNear; anchors.fill: parent }
		Honey { id: wayLit; anchors.fill: parent }
		Way {
			id: hush
			width: ways.each; height: 48
			name: "quiet"
			symbol: used ? "do_not_disturb_on" : "notifications"
			called: "Do not disturb"
			said: !used ? Names.say.off : Notices.span === 2 ? "Until tomorrow" : Notices.until ? Notices.said : "Urgent only"
			used: Notices.quiet
			// For how long. Shown when chosen or under the pointer, beside the state: the name needs all the width.
			readonly property bool near: on || over.hovered
			HoverHandler { id: over }
			Press {
				objectName: "how long"
				aloud: "For how long"
				parent: hush; visible: hush.near
				x: parent.width - width - 4; y: parent.height / 2 - 1
				width: 26; height: 21; radius: Theme.round.inner
				area.anchors { topMargin: -6; bottomMargin: -4; leftMargin: -4; rightMargin: -4 }
				lit: Theme.alpha(Theme.text, 0.1)
				onPressed: { root.at = "quiet"; Notices.hushFor(Notices.span % 3 + 1); }
				Symbol { anchors.centerIn: parent; text: "schedule"; size: 16; color: Theme.soft }
			}
		}
		Way {
			x: ways.each + 4; width: ways.each; height: 48
			name: "mic"
			symbol: used ? "mic" : "mic_off"
			called: "Microphone"
			able: Audio.source !== null
			used: able && !Audio.silenced
			said: !able ? Names.say.absent : !used ? "Muted"
				: Audio.listeners.length ? Audio.programName(Audio.listeners[0]) + " listens" : "On"
		}
		Way {
			id: lamp
			y: 52; width: ways.each; height: 48
			name: "night"
			symbol: "nightlight"
			called: "Night light"
			said: Night.said
			used: Night.used
			// How warm, and whether only from sunset. Shown when chosen or under the pointer.
			readonly property bool near: on || hover.hovered
			HoverHandler { id: hover }
			spare: near ? 26 : 0
			Press {
				id: how
				objectName: "how warm"
				aloud: "How warm"
				parent: lamp; visible: lamp.near
				x: parent.width - width - 4; anchors.verticalCenter: parent.verticalCenter
				width: 28; height: 36; radius: Theme.round.inner
				lit: Theme.alpha(Theme.text, 0.1)
				onPressed: { root.at = "night"; Night.turn(); }
				Symbol { anchors.centerIn: parent; text: "tune"; size: 17; color: Theme.soft }
			}
		}
		Way {
			x: ways.each + 4; y: 52; width: ways.each; height: 48; name: "awake"; symbol: "coffee"; called: "Keep awake"; used: Idle.awake
			said: used ? "Until you turn it off" : Idle.plan.dark > 0 ? "Off, dark in " + Math.round(Idle.plan.dark) + " min"
				: Idle.plan.lock > 0 ? "Off, locks in " + Math.round(Idle.plan.lock) + " min" : "Off"
		}
	}

	// --- Brightness and volume. Where one is missing, the other has the card alone.
	Card {
		id: levels
		y: 258 + Theme.room.gap; width: root.west; height: root.upper - y; pad: 10
		readonly property var rows: [...(Light.ready ? ["light"] : []), ...(Audio.ready ? ["sound"] : [])]
		readonly property bool alone: rows.length === 1
		// The two together stand in the middle of the card.
		readonly property real above: Math.max(0, (height - 2 * pad - 104) / 2)
		Honey { id: levelLit; hero: true; glow: 0; anchors.fill: parent }
		component Bar: Slide { x: 4; y: 4; width: parent.width - 8; height: 42 }
		component Level: Spot {
			readonly property int row: levels.rows.indexOf(name)
			// The slider in it speaks for itself.
			Accessible.ignored: true
			uses: false
			visible: row >= 0; ringed: true; light: levelLit; radius: Theme.round.inner + 4
			y: levels.alone ? 27 : levels.above + row * 54; width: levels.width - 20; height: 50
		}
		Item {
			visible: levels.alone
			x: 4; y: 2; width: parent.width - 8; height: 20
			Label { id: what; height: parent.height; text: Audio.ready ? "Volume" : "Brightness"; font.weight: Font.Medium }
			Label {
				anchors.right: parent.right
				width: Math.min(implicitWidth, parent.width - what.width - 12)
				height: parent.height
				text: Audio.ready ? Audio.outputName : ""
				color: Theme.soft
				font.pixelSize: Theme.type.small
			}
		}
		Level {
			name: "light"
			Bar {
				objectName: "level light"
				aloud: "Brightness"
				stuff: "light"
				symbol: Light.level < 0.35 ? "brightness_5" : "light_mode"
				value: Math.max(0, Light.level)
				onMoved: v => { root.at = "light"; Light.set(v); }
				onTapped: { root.at = "light"; Light.set(0.05); }
			}
		}
		Level {
			name: "sound"
			Bar {
				objectName: "level sound"
				aloud: "Volume of everything"
				hero: true
				stuff: "water"
				symbol: Audio.symbol
				value: Audio.volume
				dull: Audio.muted
				onMoved: v => { root.at = "sound"; Audio.set(v); }
				onTapped: { root.at = "sound"; if (!Click.again("sound")) Audio.toggle(); }
			}
		}
		Label {
			visible: levels.rows.length === 0; anchors.fill: parent
			horizontalAlignment: Text.AlignHCenter
			text: Names.lacks("brightness or volume")
			color: Theme.soft
		}
	}

	// --- How it looks.
	Card {
		id: look
		x: root.west + Theme.room.gap; width: root.east; height: root.upper; wave: 1
		title: "Look"; symbol: "palette"
		about: root.at.startsWith("theme ") ? Theme.about(root.at.slice(6)).title ?? "" : Theme.title
		readonly property real wide: width - 2 * pad
		Honey { id: themeLit; hero: true; glow: 0; anchors.fill: parent }
		// A column for each pair: its name, the dark one, the light one.
		Repeater {
			model: Theme.families
			Item {
				id: pair
				required property var modelData
				required property int index
				readonly property real each: (look.wide + 8 + 2) / Theme.families.length
				x: index * each - 4; width: each - 2; height: 160
				Label {
					x: 4; y: -3; width: parent.width - 4; height: 18
					text: pair.modelData.label
					color: [pair.modelData.dark, pair.modelData.light].includes(Theme.name) ? Theme.text : Theme.soft
					font { pixelSize: Theme.type.small; weight: Font.Medium }
				}
				Repeater {
					model: [pair.modelData.dark, pair.modelData.light]
					Picture {
						required property string modelData
						required property int index
						theme: Theme.about(modelData); name: "theme " + modelData; light: themeLit
						y: 15 + index * 72; width: pair.width; height: 72
					}
				}
			}
		}
		Item {
			id: hues
			y: 166; width: parent.width; height: 48
			readonly property string shown: root.at.startsWith("accent ") ? root.at.slice(7) : Theme.wears
			// Twelve fill the row. Fewer stand a little further apart, and the row ends sooner.
			readonly property real step: Math.min(28, (width - 12) / (Theme.names.length + 2))
			Honey { id: hueNear; anchors.fill: parent }
			Honey { id: hueLit; anchors.fill: parent }
			Label { height: 18; text: "Accent"; font.weight: Font.Medium }
			Label {
				anchors.right: parent.right; height: 18
				color: Theme.soft
				font.pixelSize: Theme.type.small
				text: hues.shown === "theme" ? "The theme’s own, " + Theme.called(Theme.nearest(Theme.own)).toLowerCase()
					: hues.shown === "wallpaper" ? "Nearest the wallpaper, " + Theme.called(Theme.nearest(Theme.found)).toLowerCase() : Theme.called(hues.shown)
			}
			component Hue: Spot {
				id: hue
				property string what: ""
				property color colour: Theme.accent
				property string symbol: ""
				readonly property bool taken: Theme.wears === what
				aloud: Theme.told(what) + (taken ? ", in use" : "")
				name: "accent " + what
				y: 21; width: hues.step; height: 27; radius: Theme.round.inner
				honey: hueNear; light: hueLit; shade: Theme.alpha(Theme.text, 0.13); lit: on ? "transparent" : Theme.alpha(Theme.text, 0.09)
				Rectangle {
					anchors.centerIn: parent; width: 21; height: 21; radius: 10.5
					color: "transparent"
					border { width: 2; color: hue.colour }
					opacity: held.value; visible: opacity > 0
					scale: 0.6 + 0.4 * held.value
				}
				Rectangle {
					anchors.centerIn: parent; width: 16 - 3 * held.value; height: width
					radius: width / 2
					color: hue.colour
					visible: hue.symbol === ""
				}
				Symbol {
					anchors.centerIn: parent; visible: hue.symbol !== ""
					text: hue.symbol
					size: 17 - 4 * held.value
					color: hue.taken ? Theme.mark : Theme.soft
				}
				Spring { id: held; to: hue.taken ? 1 : 0; feel: Water.drop; epsilon: 0.005 }
			}
			Hue { what: "theme"; colour: Theme.own; symbol: "format_paint" }
			Hue { x: hues.step; what: "wallpaper"; colour: Theme.found; symbol: "wallpaper" }
			Repeater {
				model: Theme.names
				Hue {
					required property string modelData
					required property int index
					x: 12 + (index + 2) * hues.step
					what: modelData
					colour: Theme.accents[index] ?? Theme.accent
				}
			}
		}
		// The mouse pointers, in the colours of the theme.
		Item {
			id: tips
			y: 220; width: parent.width; height: 34
			readonly property string shown: root.at.startsWith("pointer ") ? root.at.slice(8) : Pointers.choice
			// Five stand closer, to leave room for the longest name beside them.
			readonly property real step: Pointers.styles.length > 4 ? 51 : 56
			Honey { id: tipNear; anchors.fill: parent }
			Honey { id: tipLit; anchors.fill: parent }
			Label { height: 17; text: "Pointer"; font.weight: Font.Medium }
			Label { y: 17; height: 17; text: Pointers.label(tips.shown); color: Theme.soft; font.pixelSize: Theme.type.small }
			Repeater {
				model: Pointers.styles
				Spot {
					id: tip
					required property var modelData
					required property int index
					readonly property bool taken: Pointers.choice === modelData[0]
					aloud: Pointers.label(modelData[0]) + (taken ? ", in use" : "")
					name: "pointer " + modelData[0]
					x: tips.width - (Pointers.styles.length - index) * tips.step + 4
					width: tips.step - 4; height: 34; radius: Theme.round.inner
					honey: tipNear
					light: tipLit
					shade: Theme.alpha(Theme.text, 0.13)
					lit: on ? "transparent" : Theme.alpha(Theme.text, 0.09)
					Photo {
						anchors.centerIn: parent; width: 28; height: 28; scale: 0.88 + 0.12 * held.value; opacity: 0.85 + 0.15 * held.value
						source: Pointers.picture(tip.modelData[0])
					}
					Rectangle {
						anchors.horizontalCenter: parent.horizontalCenter; y: parent.height - 4
						width: 14 * held.value; height: 2; radius: 1
						color: Theme.mark
						opacity: held.value
					}
					Spring { id: held; to: tip.taken ? 1 : 0; feel: Water.drop; epsilon: 0.005 }
				}
			}
		}
		Item {
			id: few
			x: -6; y: 258; width: parent.width + 12; height: 98
			readonly property real each: (width - 4) / 2
			component One: Switch { honey: oneNear; light: oneLit; lit: on ? "transparent" : Theme.hover }
			Honey { id: oneNear; anchors.fill: parent }
			Honey { id: oneLit; anchors.fill: parent }
			One {
				width: few.each; height: 47
				name: "paper"
				symbol: "wallpaper"
				called: "Wallpaper"
				said: {
					const n = Wallpaper.current.split("/").pop().replace(/\.[^.]+$/, "");
					return n.charAt(0).toUpperCase() + n.slice(1)
						+ (Living.enabled && Living.sceneFor(Wallpaper.current) ? ", living" : "");
				}
			}
			One {
				x: few.each + 4; width: few.each; height: 47
				name: "follow"
				symbol: "routine"
				called: "Light by day"
				said: used ? "Dark from 19 to 7" : "Off"
				used: Theme.following
			}
			One {
				id: strip
				y: 49; width: few.each; height: 47; name: "side"; called: "Bar"; said: Desk.rail ? "On the left" : "At the top"; spare: 30
				// What stands in it.
				Press {
					objectName: "more side"
					aloud: "What the bar shows"
					parent: strip
					x: parent.width - width - 4; anchors.verticalCenter: parent.verticalCenter
					width: 28; height: 36; radius: Theme.round.inner
					lit: Theme.alpha(Theme.text, 0.1)
					onPressed: root.more("side")
					Symbol { anchors.centerIn: parent; text: "tune"; size: 17; color: Theme.soft }
				}
				Rectangle {
					anchors.centerIn: parent; width: 18; height: 14; radius: 3.5
					color: "transparent"
					border { width: 1.5; color: Theme.soft }
					Rectangle {
						x: 3; y: 3; radius: 1
						color: Theme.soft
						width: long.value; height: 2.5 + (12 - long.value) * 0.6
						Spring { id: long; to: Desk.rail ? 2.5 : 12; epsilon: 0.05 }
					}
				}
			}
			One {
				x: few.each + 4; y: 49; width: few.each; height: 47
				name: "calm"
				symbol: "animation"
				called: "Less motion"
				said: used ? "On, nothing slides" : "Off, everything flows"
				used: Water.reduced
			}
		}
	}

	// --- The ways to leave.
	Card {
		y: root.upper + Theme.room.gap; width: root.insideWidth; height: 60; pad: 6; wave: 1
		Leave { id: ways_; width: parent.width; height: parent.height; armed: root.armed; onNo: root.armed = "" }
	}
}
