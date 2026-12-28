import Quickshell
import QtQuick
import QtQuick.Shapes
import qs
import qs.parts
import qs.seseragi
import "../sky.mjs" as Sky

// The weather: a drawn sky on top, the hours as a curve below it, then seven days, and
// wind, UV, humidity and air quality. All of it shows one hour: now, or the one
// chosen on the curve.
Widget {
	id: root
	insideWidth: 720; insideHeight: 480
	readonly property var weather: WeatherState.weather
	readonly property bool whole: Sky.whole(weather)
	readonly property var place: WeatherState.place

	// Once a minute while in sight, so that the sun moves on.
	property double time: Date.now()
	Timer {
		interval: 60000
		repeat: true
		running: root.live
		triggeredOnStart: true
		onTriggered: { root.time = Date.now(); WeatherState.ask(900000); }
	}

	// The hour shown, as an index into the forecast, -1 for now. The hour under the
	// pointer comes before the chosen one, until the pointer leaves.
	property int picked: -1
	property int pointed: -1
	property int day: 0
	readonly property int here: whole ? Math.floor(Sky.hourOf(weather, Sky.there(weather, time))) : 0
	readonly property var days: whole ? Sky.days(weather, time) : []
	readonly property int from: day === 0 || !days[day] ? here : Math.round((days[day].at - Sky.read(weather.hours.start)) / 3600000)
	readonly property var row: whole ? Sky.hours(weather, from, 25) : []
	readonly property int at: pointed >= 0 ? pointed : picked
	readonly property var now: Sky.present(weather, time)
	readonly property var shown: at >= 0 ? Sky.hour(weather, at) ?? now : now
	readonly property var look: shown ? Sky.look(shown.code, shown.night) : null
	readonly property var above: whole ? Sky.above(weather, at >= 0 ? at : Sky.hourOf(weather, Sky.there(weather, time))) : null
	readonly property var tells: Sky.say(weather, time, WeatherState.miles)
	function spot(what: Item, x: var, y: var): var {
		const p = what.mapToItem(null, x ?? what.width / 2, y ?? what.height / 2);
		return [Math.round(p.x), Math.round(p.y)];
	}
	says: ({ day, picked, sheet, armed, here, warm: WeatherState.fahrenheit, place: named.text, named: list.map(p => p.name ?? p.label),
		// Where things are on the screen, for a test's pointer.
		at: Water.moving === 0
			? {
				place: spot(whereTo), now: spot(toNow), units: spot(inUnits), hour: spot(plot, curveCard.step * 5, 60),
				days: spot(week, 60, 35), field: spot(field), row: spot(rows, 60, 16), away: spot(rows, rows.width - 20, 16)
			}
			: null,
		choice, places: list.length, light: (sheet ? placeLit : dayLit).under?.name ?? "", still: !placeLit.moving && !dayLit.moving })
	onPlaceChanged: home()
	// Drops the results of the last search.
	Component.onCompleted: WeatherState.forget()
	onFreshens: { time = Date.now(); WeatherState.ask(900000); }
	function home() { picked = -1; pointed = -1; day = 0; }
	function walk(by: int) {
		if (!row.length) return;
		pointed = -1;
		const to = (picked < 0 ? here : picked) + by, last = from + row.length - 1;
		if (to <= here) { home(); return; }
		if (to > last) { if (day >= days.length - 1) return; day++; }
		else if (to < from) day--;
		picked = to;
	}
	// The same hour of another day, or noon when coming from today.
	function turn(by: int) {
		const to = Math.max(0, Math.min(days.length - 1, day + by));
		if (to === day) return;
		pointed = -1;
		if (to === 0) { home(); return; }
		const hourOf = day === 0 ? 12 : ((picked < 0 ? here : picked) % 24 + 24) % 24;
		day = to;
		picked = Math.min(from + hourOf, from + row.length - 1);
	}
	function degrees(t: var): string { return t === null || t === undefined ? "" : WeatherState.degrees(t); }

	// The list of places: a sheet over everything below the sky.
	property bool sheet: !place
	property int choice: 0
	property string asked: ""
	property bool armed: false
	property double asks: 0
	onArmedChanged: if (armed) asks = Date.now()
	onChoiceChanged: armed = false
	onLiveChanged: if (!live) armed = false
	Timer { id: disarm; interval: 3000; onTriggered: root.armed = false }
	readonly property var list: WeatherState.found ?? (field.text ? [] : WeatherState.places)
	onListChanged: { choice = Math.max(0, WeatherState.found ? 0 : Math.min(choice, list.length - 1)); armed = false; }
	Spring { id: over; to: root.sheet ? 1 : 0; feel: Water.flow; epsilon: 0.003 }
	wants: sheet ? field.input : root
	function places() {
		WeatherState.forget(); field.text = ""; asked = "";
		choice = Math.max(0, WeatherState.places.findIndex(p => Sky.key(p) === Sky.key(place)));
		sheet = true;
		field.input.forceActiveFocus();
	}
	function back() {
		if (field.text || WeatherState.found) { field.text = ""; WeatherState.forget(); asked = ""; if (place) return done(); return; }
		if (place) done(); else Desk.close();
	}
	function done() { sheet = false; armed = false; root.forceActiveFocus(); }
	function submit() {
		const name = field.text.trim();
		if (WeatherState.finding) return;
		if (name && name !== asked) { if (name.length > 1) { asked = name; WeatherState.find(name); } }
		else if (list[choice]) { WeatherState.choose(list[choice]); WeatherState.forget(); field.text = ""; asked = ""; done(); }
	}
	function remove() {
		if (WeatherState.found || field.text || !list[choice]) return;
		if (!armed) { armed = true; disarm.restart(); return; }
		armed = false;
		WeatherState.remove(list[choice]);
	}
	// By the pointer: a double click asks, but does not confirm itself.
	function removeAt(i: int) { choice = i; if (!armed || Date.now() - asks > 350) remove(); }
	function units() { Memory.put("fahrenheit", !WeatherState.fahrenheit); }
	Binding {
		target: Desk; property: "weatherView"; when: Desk.panel === "weather"; restoreMode: Binding.RestoreNone
		value: WeatherState.finding || (WeatherState.busy && !root.weather) ? "busy"
			: root.sheet ? (WeatherState.found?.length ? "places" : "search") : !root.whole ? "nothing"
			: root.at >= 0 && root.shown ? "forecast " + Sky.weekday(root.shown.at) + " " + Sky.clock(root.shown.at) : "forecast"
	}

	keys: sheet ? [
		["↑ ↓", "Choose"], ["Enter", field.text && field.text.trim() !== asked ? "Search" : "Show"],
		...(!WeatherState.found && !field.text && WeatherState.places.length ? [["Del", armed ? "Again to remove" : "Remove"]] : []),
		...(place ? [["Esc", "Back"]] : [])
	]
		: [
			["← →", "Hour"], ["↑ ↓", "Day"], ...(WeatherState.places.length > 1 ? [["P", "Next place"]] : []), ["A", "Places"],
			["U", WeatherState.fahrenheit ? "°C" : "°F"], ["R", "Ask again"]
		]
	Keys.onPressed: e => {
		const ctrl = e.modifiers & Qt.ControlModifier;
		e.accepted = true;
		if (ctrl && e.key === Qt.Key_U || !sheet && e.key === Qt.Key_U) units();
		else if (sheet && e.key === Qt.Key_Down) { if (list.length) choice = (choice + 1) % list.length; armed = false; }
		else if (sheet && e.key === Qt.Key_Up) { if (list.length) choice = (choice + list.length - 1) % list.length; armed = false; }
		else if (sheet || ctrl) e.accepted = false;
		else switch (e.key) {
		case Qt.Key_Right: case Qt.Key_L: walk(1); break;
		case Qt.Key_Left: case Qt.Key_H: walk(-1); break;
		case Qt.Key_Down: case Qt.Key_J: turn(1); break;
		case Qt.Key_Up: case Qt.Key_K: turn(-1); break;
		case Qt.Key_Home: case Qt.Key_N: home(); break;
		case Qt.Key_P: WeatherState.step(e.modifiers & Qt.ShiftModifier ? -1 : 1); break;
		case Qt.Key_A: case Qt.Key_Slash: case Qt.Key_Return: case Qt.Key_Enter: if (!e.isAutoRepeat) places(); break;
		case Qt.Key_R: if (!e.isAutoRepeat) WeatherState.ask(0); break;
		default:
			if (e.key >= Qt.Key_1 && e.key <= Qt.Key_9) WeatherState.choose(WeatherState.places[e.key - Qt.Key_1]);
			else e.accepted = false;
		}
	}

	// --- The sky.
	SkyScene {
		id: sky
		width: 720; height: 178
		cover: root.look
			? Math.max(
				root.look.cover,
				root.look.rain || root.look.snow ? 0 : Math.min(0.9, (root.shown.cloud ?? 0) / 100 * 0.9) * (root.look.cover > 0 ? 1 : 0)
			)
			: 0.3
		rain: root.look?.rain ?? 0; snow: root.look?.snow ?? 0; fog: root.look?.fog ?? 0; bolt: root.look?.bolt ?? false
		wind: root.shown?.wind ?? 0
		part: root.above?.part ?? 0.32; day: root.above?.day ?? !(root.shown?.night ?? false); light: root.above?.light ?? (day ? 1 : 0)
		moonAge: Sky.moon(root.shown?.at || root.time).age
		readonly property color ink: write(Theme.text, 7)
		readonly property color second: write(Theme.soft, 5)

		// The place: a click opens the list.
		Press {
			id: whereTo
			aloud: "Places"
			x: 8; y: 7; width: named.x + named.width + 20; height: 30; radius: Theme.round.inner
			enabled: !!root.place; lit: Theme.alpha(sky.ink, 0.1)
			onPressed: { if (root.sheet) root.back(); else root.places(); }
		}
		Symbol { x: 14; y: 12; height: 20; text: "location_on"; size: 16; color: sky.second }
		Symbol {
			x: named.x + named.width + 3; y: 12; height: 20; visible: !!root.place
			text: "keyboard_arrow_down"
			size: 16
			color: sky.second
			rotation: 180 * over.value
		}
		Title {
			id: named; x: 34; y: 12; height: 20; width: Math.min(implicitWidth, 200)
			text: root.place ? root.place.name ?? root.place.label.split(",")[0] : "The weather"
			color: sky.ink
		}
		Label {
			id: hourSaid
			x: whereTo.x + whereTo.width + 4; y: 13; height: 20
			visible: root.whole
			text: root.at >= 0 && root.shown ? Sky.weekday(root.shown.at) + ", " + Sky.clock(root.shown.at)
				: Sky.weekday(Sky.there(root.weather, root.time)) + ", " + Sky.clock(Sky.there(root.weather, root.time)) + " there"
			color: sky.second
		}
		// Back from another hour or day.
		Press {
			id: toNow
			aloud: "Back to now"
			x: hourSaid.x + hourSaid.width + 6; y: 9; width: 48; height: 26; radius: Theme.round.inner
			visible: root.whole && !root.sheet && (root.picked >= 0 || root.day > 0)
			lit: Theme.alpha(sky.ink, 0.14)
			rest: Theme.alpha(sky.ink, 0.07)
			onPressed: root.home()
			Label { anchors.centerIn: parent; height: 20; text: "Now"; font.weight: Font.Medium; color: sky.ink }
		}
		Figure {
			id: big
			x: 14; y: 30; height: 78
			visible: !!root.shown
			Spring { id: warm; to: root.shown?.temperature ?? 0; feel: Water.flow; epsilon: 0.05 }
			text: root.degrees(warm.value); size: Theme.type.hero; still: true; color: sky.ink
		}
		Title {
			x: big.x + big.width + 16; y: 46; visible: !!root.shown
			text: root.look?.words ?? ""
			size: Theme.type.title
			color: sky.ink
			width: 210
		}
		Label {
			x: big.x + big.width + 16; y: 76
			visible: !!root.shown
			readonly property var d: root.whole && root.shown
				? root.days.find(d => root.shown.at >= d.at && root.shown.at < d.at + 86400000)
				: null
			text: "Feels like " + root.degrees(root.shown?.feels)
				+ (d ? "   ·   " + root.degrees(d.low) + " to " + root.degrees(d.high) : "")
			color: sky.second
		}
		Column {
			x: 16; y: 116; spacing: 3
			visible: root.whole
			readonly property var lines: {
				const s = root.shown;
				if (!s) return [];
				if (root.at < 0) return root.tells.length ? root.tells.slice(0, 2) : ["No forecast for this hour"];
				const l = root.look, drops = (s.amount ?? 0) >= 0.1 ? ", " + WeatherState.fallen(s.amount) : "";
				return [
					s.rain === 0 && !drops ? "No rain"
						: (l.snow > l.rain ? "Snow " : "Rain ") + (s.rain === null ? "not known" : s.rain + "%") + drops,
					"Wind " + WeatherState.speed(s.wind) + " " + WeatherState.pace + (s.direction === null ? "" : " from the " + Sky.compass(s.direction))];
			}
			Label { height: 20; text: parent.lines[0] ?? ""; font { pixelSize: Theme.type.lead; weight: Font.Medium } color: sky.ink }
			Label { height: 18; text: parent.lines[1] ?? ""; color: sky.second }
		}
		Column {
			x: 16; y: 62; spacing: 6
			visible: !root.shown
			Title {
				text: !root.place ? "Where shall I look?" : WeatherState.failed ? "No answer yet" : "Looking at the sky…"
				size: Theme.type.title
				color: sky.ink
			}
			Label {
				text: !root.place ? "Type the name of a town below. Nothing is sent until then."
					: WeatherState.failed ? WeatherState.why : "One moment…"
				color: sky.second
			}
			Button {
				visible: !!root.place && WeatherState.failed
				text: WeatherState.busy ? "Asking…" : "Ask again"
				symbol: "refresh"
				key: "R"
				primary: true
				onPressed: WeatherState.ask(0)
			}
		}
		// Sunrise and sunset, at the ends of the arc.
		component Edge: Label { y: sky.height - 22; height: 14; font.pixelSize: Theme.type.note; color: sky.second }
		Edge { x: sky.arcFrom - width / 2; visible: !!root.above && !isNaN(root.above.rise); text: "↑ " + Sky.clock(root.above?.rise ?? 0) }
		Edge { x: sky.arcTo - width / 2; visible: !!root.above && !isNaN(root.above.set); text: "↓ " + Sky.clock(root.above?.set ?? 0) }
		// How old the forecast is when it is not fresh, then refresh and units.
		Row {
			anchors { right: parent.right; rightMargin: 8 }
			y: 7; height: 30; spacing: 2
			visible: root.whole
			component Way: Press { height: 30; radius: Theme.round.inner; lit: Theme.alpha(sky.ink, 0.1) }
			Row {
				height: 30; spacing: 6; rightPadding: 6
				visible: WeatherState.old || WeatherState.failed
				Symbol { height: 30; text: WeatherState.failed ? "cloud_off" : "history"; size: 16; color: sky.second }
				Label {
					height: 30
					text: (WeatherState.failed ? "No answer, from " : "From ") + Sky.ago(root.time - WeatherState.got)
					font.pixelSize: Theme.type.small
					color: sky.second
				}
			}
			Way {
				width: 30; onPressed: WeatherState.ask(0)
				aloud: "Ask again"
				Symbol { anchors.centerIn: parent; text: "refresh"; size: 18; color: sky.second; opacity: WeatherState.busy ? 0.4 : 1 }
			}
			// The unit in use is bold.
			Way {
				id: inUnits
				width: 52; onPressed: root.units()
				aloud: WeatherState.fahrenheit ? "In Celsius" : "In Fahrenheit"
				Row {
					anchors.centerIn: parent; height: 20; spacing: 5
					Label {
						height: 20
						text: "°C"
						font.weight: WeatherState.fahrenheit ? Font.Normal : Font.Bold
						color: WeatherState.fahrenheit ? sky.second : sky.ink
						opacity: WeatherState.fahrenheit ? 0.85 : 1
					}
					Label {
						height: 20
						text: "°F"
						font.weight: WeatherState.fahrenheit ? Font.Bold : Font.Normal
						color: WeatherState.fahrenheit ? sky.ink : sky.second
						opacity: WeatherState.fahrenheit ? 1 : 0.85
					}
				}
			}
		}
	}

	// Open-Meteo asks for a link wherever its weather is shown.
	Label {
		visible: root.whole
		x: 720 - width - 16; y: 36; height: 16
		text: "Open-Meteo"; color: sky.second; font { pixelSize: Theme.type.note; underline: source.containsMouse }
		MouseArea {
			id: source
			anchors { fill: parent; margins: -3 }
			hoverEnabled: true; cursorShape: Qt.PointingHandCursor
			onClicked: { Desk.close(); Desk.start(["xdg-open", "https://open-meteo.com/"]); }
		}
	}

	// --- Below the sky.
	Item {
		y: 188; width: 720; height: 292
		visible: over.value < 0.99; enabled: !root.sheet && over.value < 0.5
		opacity: 1 - Math.min(1, over.value * 1.4)
		transform: Translate { y: over.value * 24 }

		Card {
			id: curveCard
			width: 720; height: 130; pad: 0
			// When the hours change, every point flows to its new place.
			property var before: []
			property var after: []
			readonly property var aim: root.row
			onAimChanged: {
				const was = mixed;
				if (!aim.length) return;
				before = was.length === aim.length ? was : aim;
				after = aim;
				pour.from(0);
			}
			Spring { id: pour; to: 1; feel: Water.flow; epsilon: 0.003 }
			readonly property var mixed: {
				const s = pour.value, b = before;
				if (b.length !== after.length || s === 1) return after;
				return after.map(
					(h, i) => ({
						temperature: b[i].temperature + (h.temperature - b[i].temperature) * s,
						rain: (b[i].rain ?? 0) + ((h.rain ?? 0) - (b[i].rain ?? 0)) * s
					})
				);
			}
			readonly property real step: 672 / 24
			// The nights: [first hour, number of hours].
			readonly property var nights: {
				const out = [];
				for (let i = 0; i < root.row.length - 1; i++) if (root.row[i].night) {
					const last = out[out.length - 1];
					if (last && last[0] + last[1] === i) last[1]++;
					else out.push([i, 1]);
				}
				return out;
			}
			readonly property var warmth: mixed.map(h => h.temperature)
			readonly property real least: warmth.length ? Math.min(...warmth) : 0
			readonly property real most: warmth.length ? Math.max(...warmth) : 1

			Item {
				id: plot
				x: 24; width: 672; height: 130
				visible: root.row.length > 1
				Repeater {
					// At most two in 24 hours. They move along with the hours.
					model: 2
					Rectangle {
						id: night
						required property int index
						readonly property var now: curveCard.nights[index] ?? null
						property real from: 0
						function tell() { if (!now) return; from = now[0]; if (wide.value < 0.1) at.from(from); }
						onNowChanged: tell()
						Component.onCompleted: tell()
						Spring { id: at; to: night.from; feel: Water.flow; epsilon: 0.01 }
						Spring { id: wide; to: night.now?.[1] ?? 0; feel: Water.flow; epsilon: 0.01 }
						x: at.value * curveCard.step; y: 1
						width: Math.max(0, Math.min(wide.value, 24 - at.value)) * curveCard.step
						visible: width > 0; height: 81
						color: Theme.alpha(Theme.hue("blue"), Theme.lightTheme ? 0.07 : 0.05)
					}
				}
				Repeater {
					model: 24
					Rectangle {
						required property int index
						readonly property real much: (curveCard.mixed[index]?.rain ?? 0) / 100
						x: index * curveCard.step + 4; width: curveCard.step - 8
						height: Math.max(0, much * 40); y: 82 - height
						radius: 3; visible: much > 0.04
						color: Theme.alpha(Theme.hue("sapphire"), Theme.lightTheme ? 0.34 : 0.32)
					}
				}
				Hairline { y: 82; width: parent.width; color: Theme.alpha(Theme.text, 0.08) }
				Curve {
					id: curve
					y: 26; width: parent.width; height: 48
					values: curveCard.warmth
					// At least five degrees high, so that an even day does not look like a mountain.
					readonly property real spread: Math.max(5, curveCard.most - curveCard.least)
					low: (curveCard.most + curveCard.least - spread) / 2; high: low + spread
					colour: Theme.hue("peach"); thick: 2.5
				}
				Repeater {
					model: 9
					Item {
						id: mark
						required property int index
						readonly property int i: index * 3
						readonly property var h: root.row[i] ?? null
						readonly property bool beside: chosen.on && Math.abs(i - chosen.spot) < 1.6
						x: i * curveCard.step; visible: !!h
						Label {
							anchors.horizontalCenter: parent.horizontalCenter
							y: curve.y + curve.py(curveCard.warmth[mark.i] ?? 0) - 20; height: 14
							text: root.degrees(mark.h?.temperature)
							font { pixelSize: Theme.type.small; weight: Font.Medium }
							opacity: mark.beside ? 0 : 1
						}
						Label {
							anchors.horizontalCenter: parent.horizontalCenter; y: 88; height: 14
							text: root.day === 0 && mark.i === 0 ? "Now" : Sky.clock(mark.h?.at ?? 0)
							font.pixelSize: Theme.type.note
							color: Theme.soft
							opacity: mark.beside ? 0 : 1
						}
					}
				}
				// Rain and wind, every three hours, between the labels of the hours.
				Repeater {
					model: 8
					Row {
						id: facts
						required property int index
						readonly property var part: root.row.slice(index * 3, index * 3 + 3)
						readonly property real rain: Math.max(0, ...part.map(h => h.rain ?? 0))
						readonly property var h: part[1] ?? part[0] ?? null
						x: (index * 3 + 1.5) * curveCard.step - width / 2; y: 107; height: 14; spacing: 2
						visible: !!h
						Symbol { visible: facts.rain >= 5; height: 14; size: 12; text: "water_drop"; color: Theme.write("sapphire") }
						Label {
							visible: facts.rain >= 5; height: 14
							rightPadding: 3
							text: Math.round(facts.rain) + "%"
							font.pixelSize: Theme.type.note
							color: Theme.write("sapphire")
						}
						Symbol {
							height: 14
							size: 12
							text: "navigation"
							renderType: Text.QtRendering
							rotation: (facts.h?.direction ?? 180) + 180
							color: Theme.soft
						}
						Label { height: 14; text: WeatherState.speed(facts.h?.wind ?? 0); font.pixelSize: Theme.type.note; color: Theme.soft }
					}
				}
				// The chosen hour.
				Item {
					id: chosen
					readonly property bool on: root.at >= root.from && root.at < root.from + root.row.length
					readonly property real spot: root.at - root.from
					Spring { id: slide; to: chosen.on ? chosen.spot : 0; feel: Water.drop; epsilon: 0.01 }
					Spring { id: seen; to: chosen.on ? 1 : 0; feel: Water.still; epsilon: 0.004 }
					readonly property real height_: {
						const v = curveCard.warmth, i = Math.max(0, Math.min(v.length - 2, Math.floor(slide.value))), f = slide.value - i;
						return v.length > 1 ? curve.py(v[i] + (v[i + 1] - v[i]) * f) : 0;
					}
					x: slide.value * curveCard.step
					visible: seen.value > 0.004; opacity: seen.value
					Hairline { x: -0.75; y: 8; thick: 1.5; height: 78; color: Theme.alpha(Theme.accent, 0.55) }
					Rectangle {
						x: -6; y: curve.y + chosen.height_ - 6; width: 12; height: 12; radius: 6
						color: Theme.companion
						border { width: 2.5; color: Theme.raised }
					}
					Hero {
						x: Math.max(-chosen.x - 18, Math.min(plot.width - chosen.x + 18 - width, -width / 2))
						y: 86; width: 46; height: 18; radius: 9
						reach: 6
						Label {
							anchors.centerIn: parent
							text: root.shown ? Sky.clock(root.shown.at) : ""
							font { pixelSize: Theme.type.note; weight: Font.Medium }
							color: Theme.overAccent
						}
					}
				}
			}
			Nothing {
				anchors.centerIn: parent; visible: root.whole && root.row.length < 2
				title: "The forecast ends before this"
				text: "Click here to ask for a new one."
			}
			Label {
				anchors.centerIn: parent; visible: !root.whole
				text: WeatherState.busy ? "Fetching the forecast…" : "No forecast"
				color: Theme.soft
			}
			MouseArea {
				anchors.fill: parent; hoverEnabled: true
				function under(x: real): int {
					return root.row.length < 2 ? -1
						: root.from + Math.max(0, Math.min(root.row.length - 1, Math.round((x - plot.x) / curveCard.step)));
				}
				onPositionChanged: e => root.pointed = under(e.x)
				onExited: root.pointed = -1
				cursorShape: Qt.PointingHandCursor
				// Another click on the chosen hour goes back to now, but not the second click of a double click.
				onClicked: e => {
					const i = under(e.x);
					if (i < 0) { WeatherState.ask(0); return; }
					if (i <= root.here && root.day === 0 || i === root.picked) root.home();
					else root.picked = i;
				}
				onDoubleClicked: {}
				Steps { onStep: by => root.walk(by) }
			}
		}

		Card {
			id: week
			y: 140; width: 424; height: 152; pad: 0; wave: 1
			readonly property real least: root.days.length ? Math.min(...root.days.map(d => d.low)) : 0
			readonly property real most: root.days.length ? Math.max(...root.days.map(d => d.high)) : 1
			Steps { onStep: by => root.turn(by) }
			Honey { id: dayNear; anchors.fill: parent }
			Honey { id: dayLit; anchors.fill: parent }
			Repeater {
				model: 7
				Item {
					id: one
					required property int index
					readonly property var d: root.days[index] ?? null
					readonly property var l: d ? Sky.look(d.code) : null
					x: 6; y: 6 + index * 20; width: week.width - 12; height: 20
					visible: !!d
					readonly property bool on: !!d && index === root.day
					Lies { of: dayNear; radius: Theme.round.card - 6; on: over_.containsMouse && !one.on; colour: Theme.hover }
					Lies { of: dayLit; radius: Theme.round.card - 6; on: one.on; name: "day " + one.index }
					Label {
						x: 9; height: 20; width: 74
						text: one.d ? one.d.first ? "Today" : Sky.weekday(one.d.at) : ""
						font { pixelSize: Theme.type.small; weight: one.index === root.day ? Font.Medium : Font.Normal }
					}
					Symbol {
						x: 88; height: 20; width: 20
						size: 16
						text: one.l?.symbol ?? ""
						color: !one.l ? Theme.soft : one.l.rain || one.l.snow ? Theme.write("sapphire")
							: one.d.code < 3 ? Theme.write("yellow") : Theme.soft
					}
					Label {
						x: 112; height: 20; width: 34; visible: (one.d?.rain ?? 0) >= 5
						text: Math.round(one.d?.rain ?? 0) + "%"
						font.pixelSize: Theme.type.note
						color: Theme.write("sapphire")
					}
					Label {
						x: 146; height: 20; width: 32
						horizontalAlignment: Text.AlignRight
						text: root.degrees(one.d?.low)
						font.pixelSize: Theme.type.small
						color: Theme.soft
					}
					Rectangle {
						id: scale
						x: 188; y: 8; width: 176; height: 5; radius: 2.5; color: Theme.alpha(Theme.text, 0.07)
						readonly property real all: Math.max(1, week.most - week.least)
						Rectangle {
							Spring { id: a; to: one.d ? (one.d.low - week.least) / scale.all : 0; feel: Water.flow; epsilon: 0.002 }
							Spring { id: b; to: one.d ? (one.d.high - week.least) / scale.all : 0; feel: Water.flow; epsilon: 0.002 }
							x: a.value * 176; width: Math.max(6, (b.value - a.value) * 176); height: 5; radius: 2.5
							gradient: Gradient {
								orientation: Gradient.Horizontal
								GradientStop {
									position: 0
									color: Theme.mix(Theme.hue("sapphire"), Theme.hue("peach"), Math.max(0, Math.min(1, a.value)))
								}
								GradientStop {
									position: 1
									color: Theme.mix(Theme.hue("sapphire"), Theme.hue("peach"), Math.max(0, Math.min(1, b.value)))
								}
							}
						}
						Rectangle {
							visible: one.d?.first ?? false
							x: Math.max(0, Math.min(1, ((root.now?.temperature ?? 0) - week.least) / scale.all)) * 176 - 4.5
							y: -2; width: 9; height: 9; radius: 4.5
							color: Theme.text
							border { width: 2; color: Theme.raised }
						}
					}
					Label {
						x: 372; height: 20; width: 32
						horizontalAlignment: Text.AlignRight
						text: root.degrees(one.d?.high)
						font { pixelSize: Theme.type.small; weight: Font.Medium }
					}
					MouseArea {
						id: over_; anchors.fill: parent
						hoverEnabled: true
						cursorShape: Qt.PointingHandCursor
						onClicked: root.turn(one.index - root.day)
					}
				}
			}
		}

		// A number, what it means, and a ring that shows how much.
		component Tile: Card {
			id: tile
			property string name: ""
			property string value: ""
			property string means: ""
			property real share: 0
			property color colour: Theme.accent
			property bool ring: true
			width: 138; height: 71; wave: 2; pad: 0
			Label { x: 11; y: 7; height: 16; text: tile.name; font.pixelSize: Theme.type.small; color: Theme.soft }
			Figure { x: 11; y: 21; height: 28; text: tile.value; size: Theme.type.title }
			Label { x: 11; y: 48; height: 16; width: 120; text: tile.means; font.pixelSize: Theme.type.small; color: Theme.soft }
			Ring { visible: tile.ring && tile.value !== "–"; x: 95; y: 9; width: 34; height: 34; value: tile.share; colour: tile.colour }
		}
		Tile {
			x: 434; y: 140; name: "Wind"; value: root.shown ? WeatherState.speed(root.shown.wind) + "" : "–"; ring: false
			means: root.shown?.direction === null || root.shown?.direction === undefined ? WeatherState.pace
				: WeatherState.pace + ", " + Sky.compass(root.shown.direction)
			// An arrow for where the wind blows to.
			Item {
				x: 95; y: 9; width: 34; height: 34; visible: (root.shown?.direction ?? null) !== null
				Rectangle {
					anchors.fill: parent; radius: 17
					color: "transparent"
					border { width: 2; color: Theme.alpha(Theme.text, Theme.lightTheme ? 0.1 : 0.09) }
				}
				Symbol {
					id: arrow
					anchors.centerIn: parent; text: "navigation"; renderType: Text.QtRendering; size: 18; color: Theme.soft
					// It turns the short way round.
					property real goal: 0
					readonly property real to: (root.shown?.direction ?? 0) + 180
					onToChanged: goal += ((to - goal) % 360 + 540) % 360 - 180
					Spring { id: vane; to: arrow.goal; feel: Water.drop; epsilon: 0.2 }
					rotation: vane.value
				}
			}
		}
		Tile {
			readonly property var n: root.shown?.uv ?? null
			x: 582; y: 140
			name: "Sunlight, UV"
			value: n === null ? "–" : Math.round(n) + ""
			means: n === null ? "Not known" : Sky.ultraviolet(n)[0]
			share: (n ?? 0) / 11
			colour: Theme.hue(Sky.ultraviolet(n ?? 0)[1])
		}
		Tile {
			readonly property var n: root.shown?.humidity ?? null
			x: 434; y: 221
			name: "Humidity"
			value: n === null ? "–" : Math.round(n) + "%"
			means: n === null ? "Not known" : Sky.damp(n)
			share: (n ?? 0) / 100
			colour: Theme.hue("sapphire")
		}
		Tile {
			readonly property var n: root.shown?.air ?? null
			x: 582; y: 221
			name: "Air"
			value: n === null ? "–" : Math.round(n) + ""
			means: n === null ? "Not known" : Sky.air(n)[0]
			share: (n ?? 0) / 100
			colour: Theme.hue(Sky.air(n ?? 0)[1])
		}
	}

	// --- The places.
	Card {
		y: 188; width: 720; height: 292; pad: 14
		visible: over.value > 0.01
		opacity: Math.max(0, Math.min(1, over.value * 1.6 - 0.6))
		transform: Translate { y: (1 - over.value) * 24 }
		enabled: root.sheet
		Field {
			id: field
			width: parent.width - (ways.width ? ways.width + 8 : 0); symbol: "search"; hint: "A town or a postcode"
			wrong: WeatherState.lost
			input.maximumLength: 100
			input.onTextEdited: { WeatherState.forget(); root.asked = ""; }
			onDone: root.submit()
			// Keys the field would otherwise take for itself.
			Component.onCompleted: input.Keys.forwardTo = [early]
		}
		Row {
			id: ways
			anchors.right: parent.right; y: 3; spacing: 6
			Button {
				visible: field.text.trim().length > 1
				text: "Search"
				key: "Enter"
				primary: field.text.trim() !== root.asked
				enabled: !WeatherState.finding
				onPressed: { root.asked = ""; root.submit(); }
			}
			Button {
				visible: !!root.place || field.text !== ""
				text: field.text ? "Clear" : "Back"
				key: field.text ? "" : "Esc"
				onPressed: {
					if (!field.text) { root.done(); return; }
					field.text = "";
					WeatherState.forget();
					root.asked = "";
					field.input.forceActiveFocus();
				}
			}
		}
		Item {
			id: early
			Keys.onEscapePressed: root.back()
			Keys.onDeletePressed: e => { e.accepted = !field.text; if (!field.text && !e.isAutoRepeat) root.remove(); }
		}
		ListView {
			id: rows
			y: 48; width: parent.width; height: 192; clip: true
			// Search results appear at once; saved places close up when one is removed.
			Stays {
				id: stays
				items: root.list
				key: p => Sky.key(p)
				of: [!!WeatherState.found, field.text !== ""].join()
				live: root.live
			}
			model: ScriptModel { values: stays.all }
			currentIndex: -1
			readonly property int now: stays.place(root.choice)
			function see() { if (now >= 0) positionViewAtIndex(now, ListView.Contain); }
			onNowChanged: Qt.callLater(see)
			boundsBehavior: Flickable.StopAtBounds
			Honey { id: near; z: -1; anchors.fill: parent }
			Honey { id: placeLit; z: -1; anchors.fill: parent }
			delegate: Stay { id: stay; tall: 38; Press {
				id: line
				aloud: modelData.label
				readonly property var modelData: stay.item
				readonly property int index: stay.at
				readonly property var known: Sky.present(WeatherState.kept[Sky.key(modelData)]?.weather ?? null, root.time)
				readonly property var words: modelData.label.split(", ")
				readonly property bool on: index === root.choice
				width: rows.width; height: stay.room; radius: Theme.round.inner
				honey: near; lit: on ? "transparent" : Theme.hover
				Lies { of: placeLit; on: line.on; name: String(line.index) }
				onPressed: { root.choice = index; root.asked = field.text.trim(); root.submit(); }
				HoverHandler { id: beside }
				readonly property bool parts: !WeatherState.found && (on || beside.hovered)
				Label {
					x: 14; height: parent.height; width: 14; visible: !WeatherState.found
					text: line.index + 1
					font.pixelSize: Theme.type.small
					color: Theme.soft
				}
				Label {
					id: town; x: WeatherState.found ? 14 : 36; height: parent.height
					width: Math.min(implicitWidth, 300)
					text: line.modelData.name ?? line.words[0]
					font { pixelSize: Theme.type.lead; weight: Font.Medium }
				}
				Label {
					x: town.x + town.width + 10; height: parent.height
					width: (sure.visible ? sure.x - 12 : 560) - x
					text: line.words.slice(1).join(", ")
					color: Theme.soft
				}
				Row {
					anchors { right: parent.right; rightMargin: 44 }
					height: parent.height; spacing: 8
					visible: !!line.known && !WeatherState.found && !(line.on && root.armed)
					Symbol { height: parent.height; text: line.known?.symbol ?? ""; color: Theme.soft }
					Figure { height: parent.height; text: root.degrees(line.known?.temperature); size: Theme.type.head }
				}
				Button {
					id: sure
					anchors { right: parent.right; rightMargin: 5; verticalCenter: parent.verticalCenter }
					implicitHeight: 28
					visible: line.on && root.armed
					armed: true
					text: "Again to remove"
					key: "Del"
					onPressed: root.removeAt(line.index)
				}
				Press {
					anchors { right: parent.right; rightMargin: 5; verticalCenter: parent.verticalCenter }
					width: 30; height: 30; visible: line.parts && !(line.on && root.armed); lit: Theme.alpha(Theme.text, 0.1)
					aloud: "Remove it"
					onPressed: root.removeAt(line.index)
					Symbol { anchors.centerIn: parent; text: "close"; size: 16; color: Theme.soft }
				}
			} }
		}
		Nothing {
			anchors.horizontalCenter: parent.horizontalCenter; y: 62; room: 460
			there: !root.list.length
			symbol: WeatherState.lost ? "cloud_off" : WeatherState.found ? "wrong_location" : "travel_explore"
			title: WeatherState.finding ? "Looking for it…" : WeatherState.lost ? "No answer"
				: WeatherState.found ? "No place by that name" : "Any place on earth"
			text: WeatherState.finding ? root.asked : WeatherState.lost ? WeatherState.lostBy + "\nPress Enter to try again."
				: WeatherState.found ? "Try a town nearby, or leave out the country." : field.text ? "Press Enter to search."
				: "Type its name and press Enter."
		}
		Label {
			anchors.horizontalCenter: parent.horizontalCenter; y: 248; height: 16
			text: "Weather by Open-Meteo.com   ·   Places by GeoNames   ·   Your location is never looked up"
			font.pixelSize: Theme.type.note
			color: Theme.faint
		}
	}
	// After a failed search, Enter tries the same name again.
	Connections { target: WeatherState; function onLostChanged() { if (WeatherState.lost) root.asked = ""; } }
}
