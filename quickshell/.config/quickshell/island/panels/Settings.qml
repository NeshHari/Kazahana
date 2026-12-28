import Quickshell
import Quickshell.Io
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "../find.mjs" as Find
import "../sums.mjs" as Sums

// All settings in one place. Nothing is stored here: each line shows the current value, and
// changes it the same way as the control centre, the launcher and Watari do. A line has its
// choices beside it; where there are too many for that, Enter opens a list of them.
Item {
	id: root
	readonly property Item wants: list === "currency" ? field.input : root
	// The selected line, or the selected row of its list.
	readonly property Item chosen: paged ? paged.chosen : list ? lines.currentItem : lineOf(at)
	// The lists that are a page with a row for each thing, or null.
	readonly property Item paged: list === "parts" ? partPage.item : list === "version" ? versions : null
	function lineOf(name: string): Item { return Array.from(lined.children).find(l => l.name === name) ?? null; }
	readonly property var every: [
		"theme", "accent", "size", "pointer", "font", "code", "motion", "enaga", "fluid", "hyper", "sounds", "loud", "currency", "parts", "version",
		"more"
	]
	readonly property var names: every.filter(n => (n !== "currency" || spends) && (n !== "version" || versions.it))
	// Utakata keeps the currency: without it, by choice, there is none to choose.
	readonly property bool spends: Money.all.length > 0 || !Without.out("utakata")
	property string at: "theme"
	// The line whose list is open, or "".
	property string list: ""
	Component.onCompleted: { Click.panel = root; missing.running = true; Sizes.wrong = ""; Sizes.look(); Hyper.look(); Without.look(); Without.wrong = ""; }
	// Closing the panel applies what was still waiting.
	Component.onDestruction: { if (Click.panel === root) Click.panel = null; if (dress.running) Theme.wear(worn); if (hear.running) Sounds.loud(loud); }

	// --- The lines with their choices beside them.
	// The theme is chosen in two halves: its family, and dark or light. A step to another family keeps
	// the light, and T or a click beside it changes that.
	readonly property bool byDay: !!Theme.about(is("theme")).light
	readonly property var themes: Theme.families.map(f => [byDay ? f.light : f.dark, f.label])
	readonly property var families: Theme.families.map(f => [f.dark, f.label])
	readonly property string family: byDay ? Theme.pairOf(is("theme")) : is("theme")
	function shade(day: bool) { take("theme", day === byDay ? is("theme") : Theme.pairOf(is("theme"))); }
	readonly property var accents: ["theme", "wallpaper", ...Theme.names].map(n => [n])
	readonly property var sizes: Sizes.steps.map(s => [String(s), Sizes.called(s), s === Sizes.fit && Sizes.steps.length > 1 ? "star" : ""])
	readonly property var yesNo: [["off", "Off"], ["on", "On"]]
	readonly property var fluids: [["off", "Off"], ...Typing.strengths.map(s => [s, Theme.label(s)])]
	readonly property var sounds: ["off", ...Sounds.sets.filter(s => s !== "off")].map(s => [s, Theme.label(s)])
	readonly property var others: [
		["private", "What is never kept", "content_paste_off"], ["keys", "Keys", "keyboard"], ["wallpapers", "Wallpapers", "wallpaper"]
	].filter(o => Panels.has(o[0]))
	property string other: others[0][0]
	function choices(name: string): var {
		return ({
			theme: themes, accent: accents, size: sizes, pointer: Pointers.styles, motion: yesNo, enaga: yesNo, fluid: fluids, hyper: Hyper.choices,
			sounds: sounds, more: others
		})[name] ?? [];
	}
	function is(name: string): string {
		switch (name) {
		case "theme": return worn || Theme.name;
		case "accent": return Theme.wears;
		case "size": return String(aims || Sizes.now);
		case "pointer": return Pointers.choice;
		case "motion": return Water.reduced ? "on" : "off";
		case "enaga": return Enaga.on ? "on" : "off";
		case "fluid": return Typing.chosen ? Typing.strength : "off";
		case "hyper": return Hyper.is;
		case "sounds": return Sounds.set;
		case "more": return at === "more" ? other : "";
		}
		return "";
	}
	function take(name: string, to: string) {
		at = name;
		if (name === "more") { other = to; return; }
		if (to === is(name)) return;
		switch (name) {
		case "theme": worn = to; dress.restart(); break;
		case "accent": Theme.chooseAccent(to); break;
		case "size": aims = Number(to); fits.interval = 60; fits.restart(); break;
		case "pointer": Pointers.choose(to); break;
		case "motion": Memory.put("calm", to === "on"); break;
		case "enaga": Enaga.choose(to === "on"); break;
		case "fluid": if (Typing.chosen !== (to !== "off")) Typing.choose(to !== "off"); if (to !== "off") Typing.setStrength(to); break;
		case "hyper": Hyper.choose(to); break;
		case "sounds": Sounds.choose(to); break;
		}
	}
	// A theme changes every program, so stepping past one does not apply it.
	property string worn: ""
	Timer { id: dress; interval: 250; onTriggered: Theme.wear(root.worn) }
	Connections { target: Theme; function onNameChanged() { if (!dress.running) root.worn = ""; } }
	// Neither does stepping past a size, and that waits longer: it asks a question (Sizes.qml).
	property real aims: 0
	Timer { id: fits; onTriggered: { Sizes.choose(root.aims); root.aims = 0; } }
	// Closed before the wait is over, it asks at once. Not over another panel, which may be typed into.
	Connections {
		target: Desk
		function onPanelChanged() {
			if (!fits.running || ["settings", "size"].includes(Desk.panel)) return;
			fits.stop();
			if (Desk.panel === "") Sizes.choose(root.aims);
			root.aims = 0;
		}
	}
	// Played once the slider rests, not at every step.
	property real loud: -1
	Timer { id: hear; interval: 120; onTriggered: { Sounds.loud(root.loud); root.loud = -1; } }
	function setLoud(v: real) { at = "loud"; loud = Math.max(0, Math.min(1, Math.round(v * 100) / 100)); hear.restart(); }

	function step(by: int, round: bool) {
		if (at === "loud") { setLoud((loud < 0 ? Sounds.volume : loud) + by * 0.05); return; }
		const all = choices(at), i = all.findIndex(c => c[0] === is(at)) + by;
		if (all[i] || round) take(at, all[(i + all.length) % all.length][0]);
		if (at === "size" && fits.running) { fits.interval = 900; fits.restart(); }
	}
	function go(by: int) {
		if (list) (paged ?? lines).go(by);
		else at = names[(names.indexOf(at) + by + names.length) % names.length];
	}
	function enter() {
		if (paged) paged.enter();
		else if (list) pick(items[lines.currentIndex]);
		else if (["font", "code", "currency", "parts", "version"].includes(at)) open(at);
		else if (at === "more") lead(other);
		else if (at === "loud") Sounds.loud(Sounds.volume);
		// What was stepped to, without the wait.
		else if (at === "size") { if (fits.running) { fits.interval = 1; fits.restart(); } }
		else step(1, true);
	}
	function lead(to: string) { if (to === "private") Copies.open(""); else Panels.grow(chosen, to); }
	function leave() {
		if (field.text) field.text = "";
		else if (list) { list = ""; wants.forceActiveFocus(); }
		else Desk.close();
	}

	// --- The lines with a list of their own: { value, name, about, face, end, gone }.
	property var faces: []
	property var gone: ({})
	readonly property var items: list === "currency" ? monies : list === "font" ? sets : list === "code" ? codes : []
	readonly property string typed: field.text.trim()
	readonly property var monies: {
		const all = [
			...Money.all.filter(m => m.value !== "none"),
			...Money.all.filter(m => m.value === "none").map(m => ({ value: "none", name: "None", example: "What stands first in a sum" }))
		]
			// Utakata's note after the example amount is left out: in a list of all currencies it is noise.
			.map(
				m => ({
					value: m.value, name: m.name,
					end: m.example.split(". ")[0]
						+ (Rates.rates && m.value !== "none" && m.value !== "EUR" && !Rates.rates[m.value] ? ", no rate" : ""),
					code: m.value === "none" ? "" : m.value
				})
			);
		if (!typed) return all;
		const sign = Sums.unitNamed(typed)?.code;
		return Find.best(
			all.map(
				m => Object.assign({ score: sign && sign === m.code ? 100 : Math.max(Find.fit(m.name, typed), Find.fit(m.code, typed)) }, m)
			)
		);
	}
	readonly property var sets: Theme.fontSets.map(
		s => ({ value: s.name, name: s.label, about: s.about, face: s.display, gone: gone[s.name] ?? "" })
	)
	readonly property var codes: faces.map(
		c => ({ value: c.name, name: c.label, about: "", face: c.family, gone: gone["code " + c.name] ?? "" })
	)
	readonly property string now: list === "currency" ? Money.code || "none" : list === "font" ? Theme.fonts.name ?? ""
		: faces.find(c => c.family === Theme.mono)?.name ?? ""
	function open(name: string) {
		at = name;
		if (name === "currency" && !Money.all.length) { Sounds.play("no"); return; }
		if (name === "parts") partPage.active = true;
		list = name;
		if (paged) { sheet.of = name; paged.begin(); }
		wants.forceActiveFocus();
		lines.find();
	}
	function pick(item) {
		if (!item) return;
		if (item.gone) { Sounds.play("no"); return; }
		if (list === "currency") Money.choose(item.value);
		else if (item.value !== now) {
			fonts.command = ["watari", "fonts", ...(list === "code" ? ["code"] : []), item.value];
			fonts.running = true;
		}
		field.text = "";
		leave();
	}
	FileView {
		path: Quickshell.shellDir + "/themes/faces.json"
		blockLoading: true
		onLoaded: root.faces = JSON.parse(text()).code
	}
	Process {
		id: fonts
		stderr: StdioCollector { id: told; waitForEnd: true }
		onExited: code => root.wrong = code ? told.text.trim().split("\n")[0] : ""
	}
	// Which choices need a font that is not installed.
	Process {
		id: missing
		command: ["watari", "fonts", "json"]
		stdout: StdioCollector { id: heard; waitForEnd: true }
		onExited: code => {
			if (code) return;
			const said = JSON.parse(heard.text), to = {};
			for (const s of said.sets) to[s.name] = s.missing.map(m => m.family).join(", ");
			for (const c of said.codes) if (c.missing) to["code " + c.name] = c.family;
			root.gone = to;
		}
	}
	// Each theme has its own font sets.
	Connections { target: Theme; function onFontSetsChanged() { missing.running = true; } }
	property string wrong: ""
	readonly property string trouble: wrong || Sizes.wrong || Money.wrong || Without.wrong || versions.wrong

	Keys.onPressed: e => {
		e.accepted = true;
		switch (e.key) {
		case Qt.Key_Escape: leave(); break;
		case Qt.Key_Up: case Qt.Key_K: case Qt.Key_Backtab: go(-1); break;
		case Qt.Key_Down: case Qt.Key_J: case Qt.Key_Tab: go(1); break;
		case Qt.Key_Home: if (list) e.accepted = false; else at = names[0]; break;
		case Qt.Key_End: if (list) e.accepted = false; else at = names[names.length - 1]; break;
		case Qt.Key_PageUp: if (list) go(-7); break;
		case Qt.Key_PageDown: if (list) go(7); break;
		case Qt.Key_Left: case Qt.Key_H: if (paged) paged.set(false); else if (!list) step(-1, false); break;
		case Qt.Key_Right: case Qt.Key_L: if (paged) paged.set(true); else if (!list) step(1, false); break;
		case Qt.Key_T: if (list) e.accepted = false; else if (!e.isAutoRepeat) shade(!byDay); break;
		case Qt.Key_R: if (list || at !== "size") e.accepted = false; else if (Sizes.fit) take("size", String(Sizes.fit)); break;
		case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Space: if (!e.isAutoRepeat) enter(); break;
		default: e.accepted = false;
		}
	}

	// --- How it looks. The list grows out of its line over the others, and goes back into it.
	readonly property int edge: Theme.room.edge
	readonly property int each: 42
	readonly property int head: 56
	implicitWidth: 700
	// The whole page where there is room for it. On a small screen the lines scroll.
	readonly property real room: Dots.tallest(root) - head - 12 - hints.height - 16
	readonly property bool scrolls: lined.height > room
	implicitHeight: head + view.height + 12 + hints.height + 16
	// The chosen line comes into sight, and half of the next one, which says that it goes on.
	function reveal() {
		const line = lineOf(at);
		if (!line || !scrolls) return;
		const y = slide.moving ? slide.to : view.contentY, end = lined.height - view.height,
			to = Math.max(0, Math.min(end, Math.max(line.y + line.height * 1.5 - view.height, Math.min(line.y - line.height / 2, y))));
		if (to === y) return;
		if (!slide.moving) slide.jump(y);
		slide.to = to;
	}
	onAtChanged: Qt.callLater(reveal)
	function inSight(line: Item): bool { return line.y >= view.contentY - 1 && line.y + line.height <= view.contentY + view.height + 1; }
	Row {
		x: root.edge + 6; y: 16; height: 28; spacing: 10
		Symbol {
			height: 28
			size: 21
			text: ({
				currency: "payments", font: "match_case", code: "terminal", parts: "extension", version: "deployed_code"
			})[root.list] ?? "settings"
			color: Theme.soft
		}
		Title {
			height: 28
			size: Theme.type.title
			text: ({
				currency: "Your currency", font: "Font", code: "Font for code", parts: "What is here", version: "Version"
			})[root.list] ?? "Settings"
		}
	}
	Label {
		id: said
		x: 220; y: 16; width: root.implicitWidth - x - root.edge - 6; height: 28; horizontalAlignment: Text.AlignRight
		color: Theme.red; opacity: seen.value; visible: opacity > 0
		Spring { id: seen; to: root.trouble ? 1 : 0; feel: Water.still; epsilon: 0.004 }
		// Keeps its text while it fades out.
		Binding { target: said; property: "text"; value: root.trouble; when: root.trouble !== ""; restoreMode: Binding.RestoreNone }
	}

	// One of a few, side by side in one groove.
	component Few: Rectangle {
		id: few
		required property string name
		property var all: root.choices(name)
		property string is: root.is(name)
		property var takes: v => { root.take(name, v); if (name === "more") root.lead(v); }
		width: side.width + 4; height: 32; radius: Theme.round.inner
		color: Theme.surface
		Honey { id: near; anchors.fill: parent }
		Honey { id: picked; anchors.fill: parent }
		Row {
			id: side
			x: 2; y: 2
			Repeater {
				model: few.all
				Button {
					required property var modelData
					objectName: few.name + " " + modelData[0]
					honey: near; choice: picked; rest: "transparent"
					implicitHeight: 28; radius: Theme.round.inner - 2
					text: modelData[1]; symbol: modelData[2] ?? ""
					chosen: few.is === modelData[0]
					onPressed: few.takes(modelData[0])
				}
			}
		}
	}
	Turns { id: turns; of: root }
	component Line: Item {
		id: line
		required property string name
		property string symbol: ""
		property string called: ""
		// A note in small text under its name.
		property string note: ""
		// Its choices, made once the panel has set out: with all of them it would wait for two pictures.
		default property Component content
		width: lined.width; height: root.each
		Lies { of: lit; on: root.at === line.name; radius: Theme.round.card }
		MouseArea { anchors.fill: parent; onPressed: root.at = line.name }
		Symbol { x: 12; height: parent.height; text: line.symbol; size: 19; color: root.at === line.name ? Theme.mark : Theme.soft }
		Label {
			x: 42; y: line.note ? 3 : 0; height: line.note ? 20 : parent.height
			text: line.called
			font { pixelSize: Theme.type.lead; weight: Font.Medium }
		}
		Label { x: 42; y: 22; height: 16; width: beside.x - x - 10; text: line.note; color: Theme.soft; font.pixelSize: Theme.type.small }
		Loader {
			id: beside
			active: false; sourceComponent: line.content
			anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
			Component.onCompleted: turns.wait(() => beside.active = true, 1 + Math.min(6, root.choices(line.name).length), root.every.indexOf(line.name))
		}
	}
	component Opens: Button {
		required property string name
		implicitHeight: 32; symbol: "unfold_more"
		onPressed: root.open(name)
	}
	component Part: Item {
		width: lined.width; height: 13
		Hairline { x: 12; y: 6; width: parent.width - 24; color: Theme.alpha(Theme.text, 0.08) }
	}

	Item {
		width: root.implicitWidth; height: root.implicitHeight
		// The lines stay below the list until it has covered them.
		visible: !root.list || pond.moving
		Flickable {
			id: view
			x: root.edge - 6; y: root.head
			width: root.implicitWidth - 2 * x; height: Math.min(lined.height, root.room)
			contentHeight: lined.height
			interactive: root.scrolls; clip: root.scrolls
			boundsBehavior: Flickable.StopAtBounds
			// The keys scroll by a spring; a hand takes over at any moment.
			onMovementStarted: slide.jump(contentY)
			Spring { id: slide; feel: Water.flow; epsilon: 0.5; onValueChanged: view.contentY = value }
			Honey { id: lit; anchors.fill: lined }
			Column {
				id: lined
				width: view.width
				Line { name: "theme"; symbol: "contrast"; called: "Theme"
					Row {
						spacing: 8
						Few {
							name: "theme"; all: root.families; is: root.family
							takes: v => root.take("theme", root.byDay ? Theme.pairOf(v) : v)
						}
						Few {
							name: "shade"; all: [["dark", "Dark"], ["light", "Light"]]; is: root.byDay ? "light" : "dark"
							takes: v => root.shade(v === "light")
						}
					}
				}
				Line {
					name: "accent"; symbol: "palette"; called: "Accent"
					note: Theme.choice === "theme" ? "The theme’s own" : Theme.choice === "wallpaper" ? "Nearest the wallpaper"
						: Theme.called(Theme.choice)
					Row {
						id: hues
						Honey { id: hueNear; parent: hues.parent; z: -1; anchors.fill: parent }
						Repeater {
							model: root.accents
							Press {
								id: hue
								required property var modelData
								required property int index
								readonly property string what: modelData[0]
								readonly property color colour: index === 0 ? Theme.own : index === 1 ? Theme.found : Theme.accents[index - 2]
								objectName: "accent " + what
								aloud: Theme.told(what) + (Theme.wears === what ? ", in use" : "")
								width: 28; height: 32; radius: Theme.round.inner; honey: hueNear
								onPressed: root.take("accent", what)
								Spring { id: held; to: Theme.wears === hue.what ? 1 : 0; feel: Water.drop; epsilon: 0.005 }
								Rectangle {
									anchors.centerIn: parent; width: 22; height: 22; radius: 11
									color: "transparent"
									border { width: 2; color: hue.colour }
									opacity: held.value; visible: opacity > 0
									scale: 0.6 + 0.4 * held.value
								}
								Rectangle {
									visible: hue.index > 1; anchors.centerIn: parent
									width: 16 - 3 * held.value; height: width; radius: width / 2
									color: hue.colour
								}
								Symbol {
									visible: hue.index < 2; anchors.centerIn: parent
									text: hue.index ? "wallpaper" : "format_paint"
									size: 17 - 4 * held.value
									color: held.to ? Theme.mark : Theme.soft
								}
							}
						}
					}
				}
				Line {
					name: "size"
					symbol: "format_size"
					called: "Size of everything"
					// With several screens it says which. The star is at the size that is recommended.
					note: !Sizes.it ? "" : Quickshell.screens.length > 1 ? "This screen, " + Sizes.here
						: Sizes.steps.length < 2 ? "No room for another" : Sizes.now === Sizes.fit ? "As recommended"
						: Sizes.called(Sizes.fit) + " is recommended"
					Few { name: "size" }
				}
				Line { name: "pointer"; symbol: "arrow_selector_tool"; called: "Pointer"; Few { name: "pointer" } }
				Line {
					name: "font"
					symbol: "match_case"
					called: "Font"
					note: root.sets.length === 1 ? "The only one for this theme" : ""
					Opens { name: "font"; text: Theme.fonts.label ?? "" }
				}
				Line {
					name: "code"
					symbol: "terminal"
					called: "Font for code"
					note: "Terminal and editor"
					Opens { name: "code"; text: root.faces.find(c => c.family === Theme.mono)?.label ?? Theme.mono }
				}
				Part { }
				Line { name: "motion"; symbol: "animation"; called: "Less motion"; Few { name: "motion" } }
				Line {
					name: "enaga"
					symbol: "raven"
					called: "Enaga on the desktop"
					note: "The small bird, where there is nothing to do"
					Few { name: "enaga" }
				}
				Line {
					name: "fluid"; symbol: "water_drop"; called: "Fluid while typing"
					note: Typing.waits ? Theme.label(Typing.waits) : "In the terminal"
					Few { name: "fluid" }
				}
				Line { name: "hyper"; symbol: "keyboard_capslock_badge"; called: "Hyper key"; note: Hyper.note; Few { name: "hyper" } }
				Line {
					name: "sounds"
					symbol: "music_note"
					called: "Sounds of the buttons"
					note: Sounds.waits ? "They " + Sounds.waits : ""
					Few { name: "sounds" }
				}
				Line {
					name: "loud"; symbol: "volume_up"; called: "How loud they are"
					Slide {
						objectName: "how loud"
						aloud: "How loud the sounds are"
						width: 240; height: 32
						value: root.loud < 0 ? Sounds.volume : root.loud; said: Math.round(value * 100) + "%"; dull: Sounds.set === "off"
						onMoved: v => root.setLoud(v)
					}
				}
				Part { }
				Line {
					name: "currency"; visible: root.spends; symbol: "payments"; called: "Your currency"; note: "In the scratchpad and Convert"
					Opens {
						name: "currency"
						enabled: Money.all.length > 0
						text: !Money.all.length && !Utakata.there ? "Needs Utakata, the scratchpad"
							: Money.now ? Money.code ? Money.now.name + ", " + Money.code : "None" : ""
					}
				}
				Line {
					name: "parts"
					symbol: "extension"
					called: "What is here"
					note: "Leave out a desktop, a widget or a program"
					Opens {
						name: "parts"
						readonly property int out: Without.parts.length ? Without.parts.filter(p => p.out).length
							: Without.names.filter(Without.out).length
						text: out ? out + " left out" : "Everything"
					}
				}
				Line {
					name: "version"
					visible: !!versions.it
					symbol: "deployed_code"
					called: "Version"
					note: versions.fresh ? versions.fresh + " is there"
						: versions.it?.ready ? versions.it.ready + " is on after the next login" : versions.it?.stayed ?? ""
					Opens { name: "version"; text: versions.it?.version ?? "" }
				}
				Part { }
				Line { name: "more"; symbol: "arrow_outward"; called: "More"; Few { name: "more" } }
			}
		}
		More { of: view }
	}

	Resting { id: pointer }
	// Keeps the pointer from the lines below. Disabled instead, they would turn pale at once.
	MouseArea {
		x: view.x; y: root.head; width: view.width; height: view.height
		visible: root.list !== ""
		hoverEnabled: true
		acceptedButtons: Qt.AllButtons
		onWheel: e => { e.accepted = true; }
	}
	Pond {
		id: pond
		readonly property Item from: root.lineOf(root.list || sheet.of)
		x: view.x; y: root.head
		open: root.list !== ""
		seed: from ? Qt.rect(from.x, from.y - view.contentY, from.width, from.height) : Qt.rect(0, 0, 0, 0)
		radius: Theme.round.card
		// It begins in the colour of the highlight on its line, and fades into the ground.
		drawn: moving
		color: Theme.mix(Theme.base, Theme.accent, Theme.tint * Math.max(0, 1 - shown)); Item {
		id: sheet
		implicitWidth: view.width; implicitHeight: view.height
		// Keeps its rows while it closes.
		property var held: []
		property string of: ""
		Connections { target: root; function onItemsChanged() { if (root.list) { sheet.held = root.items; sheet.of = root.list; } } }
		Field {
			id: field
			visible: sheet.of === "currency"
			x: 6; width: lined.width - 2 * x
			symbol: "search"; hint: "A name, a code or a sign"
			onDone: root.enter()
			onLeave: root.leave()
		}
		ListView {
			id: lines
			readonly property real from: field.visible ? 48 : 0
			y: from; width: lined.width; height: view.height - from
			visible: sheet.of !== "parts" && sheet.of !== "version"
			clip: true; boundsBehavior: Flickable.StopAtBounds
			model: sheet.held
			Honey { z: -1; under: lines.currentItem; colour: Theme.picked; radius: Theme.round.card }
			function go(by: int) {
				if (count)
					currentIndex = Math.abs(by) === 1 ? (currentIndex + by + count) % count
						: Math.max(0, Math.min(count - 1, currentIndex + by));
			}
			// At the current choice, or at the best match while something is typed.
			function find() {
				currentIndex = Math.max(0, root.typed ? 0 : sheet.held.findIndex(i => i.value === root.now));
				positionViewAtIndex(currentIndex, ListView.Contain);
			}
			onModelChanged: find()
			onCurrentIndexChanged: positionViewAtIndex(currentIndex, ListView.Contain)
			delegate: MouseArea {
				id: item
				required property var modelData
				required property int index
				readonly property bool worn: modelData.value === root.now
				readonly property bool two: !!modelData.about || !!modelData.gone
				width: lines.width; height: sheet.of === "currency" ? root.each : 58
				hoverEnabled: true; cursorShape: Qt.PointingHandCursor
				onPositionChanged: e => { if (pointer.moved(item, e)) lines.currentIndex = index; }
				onClicked: root.pick(modelData)
				Label {
					visible: text !== ""; x: 14; width: 48; height: parent.height
					text: item.modelData.code ?? ""
					color: Theme.soft
					font { pixelSize: Theme.type.lead; weight: Font.Medium }
				}
				Text {
					x: sheet.of === "currency" ? 66 : 14; y: item.two ? 7 : 0
					height: item.two ? 26 : parent.height
					width: tick.x - x - (end.text ? end.width + 20 : 10)
					verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; elide: Text.ElideRight
					text: item.modelData.name; color: item.modelData.gone ? Theme.soft : Theme.text
					// Each in its own font.
					font {
						family: item.modelData.face && !item.modelData.gone ? item.modelData.face : Theme.font
						pixelSize: item.modelData.face ? Theme.type.head : Theme.type.lead
						weight: item.modelData.face ? Font.Normal : Font.Medium
					}
				}
				Label {
					visible: item.two
					x: 14; y: 32; height: 18; width: tick.x - x - 10; font.pixelSize: Theme.type.small; color: Theme.soft
					text: item.modelData.gone ? "Not installed: " + item.modelData.gone + ". Run ./setup.sh fonts in your Kazahana folder."
						: item.modelData.about ?? ""
				}
				Label {
					id: end
					anchors { right: tick.left; rightMargin: 10 }
					width: Math.min(implicitWidth, 300); height: parent.height
					text: item.modelData.end ?? ""
					color: Theme.soft
				}
				Symbol {
					id: tick; x: parent.width - 34; width: 20; height: parent.height
					text: item.worn ? "check" : ""
					size: 19
					color: Theme.mark
				}
			}
		}
		More { of: lines }
		Loader {
			id: partPage
			active: false; visible: sheet.of === "parts"
			width: view.width; height: view.height
			sourceComponent: PartList { rests: pointer }
		}
		VersionList { id: versions; awake: sheet.of === "version"; visible: awake; width: view.width; height: view.height; rests: pointer }
		Nothing {
			// Fades in, and goes at once when a currency fits.
			there: sheet.of === "currency" && !sheet.held.length; visible: there
			x: (lined.width - width) / 2; y: 120
			symbol: "search_off"; title: "No currency is called that"; text: "Try its code, as in GBP."
		}
	} }

	Hints {
		id: hints
		anchors.horizontalCenter: parent.horizontalCenter
		y: root.implicitHeight - height - 16
		room: root.implicitWidth - 2 * root.edge
		keys: root.paged
			? [
				["↑ ↓", "Choose"],
				...(
					root.paged.turns
						? [[
							"Space",
							root.list === "version" ? (root.paged.row.on ? "Turn it off" : "Turn it on")
								: root.paged.row.on ? "Leave it out" : "Bring it back",
							root.enter
						]]
					: root.paged.row?.does ? [["Enter", root.paged.row.does, root.enter]] : []
				),
				["Esc", "Back", root.leave]
			]
			: root.list ? [
				...(root.items.length ? [["↑ ↓", "Choose"], ["Enter", "Use it", root.enter]] : []),
				["Esc", root.typed ? "All of them" : "Back", root.leave]
			]
			: [["↑ ↓", "Choose"], ...(
				root.at === "font" || root.at === "code" || root.at === "parts" || root.at === "version"
					|| root.at === "currency" && Money.all.length
					? [["Enter", "Show the choices", root.enter]]
				: root.at === "currency" ? []
				: root.at === "more" ? [["← →", "Which"], ["Enter", "Open", root.enter]]
				: root.at === "loud" && Sounds.set !== "off" ? [["← →", "Change"], ["Enter", "Hear it", root.enter]]
				: root.at === "theme" ? [["← →", "Change"], ["T", root.byDay ? "Dark" : "Light", () => root.shade(!root.byDay)]]
				: root.at === "size"
					? [
						...(root.sizes.length > 1 ? [["← →", "Change"]] : []),
						...(root.is("size") !== String(Sizes.fit) ? [["R", "As recommended", () => root.take("size", String(Sizes.fit))]] : [])
					]
				: [["← →", "Change"]]), ["Esc", "Close", root.leave]]
	}

	// For the check: qs ipc -c island call settings state
	IpcHandler {
		target: "settings"
		function state(): string {
			return JSON.stringify({
				at: root.at, seen: root.inSight(root.lineOf(root.at)), list: root.list, typed: field.text, is: root.is(root.at), loud: Sounds.volume, now: root.now,
				chosen: root.items[lines.currentIndex]?.value ?? "", many: root.items.length, part: root.paged?.row?.name ?? "",
				version: versions.it, out: Without.names, trouble: root.trouble,
				money: Money.code, font: Theme.fonts.name, mono: Theme.mono, gone: root.gone });
		}
	}
}
