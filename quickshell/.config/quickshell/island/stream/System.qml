import Quickshell
import Quickshell.Services.UPower
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "../machine.mjs" as Words
import "../names.mjs" as Names

// How the machine is doing: the processor, with every core and the last two minutes;
// the network, down and up mirrored; memory, battery, disks and heat; and the five
// programs that use the most, which can be closed from here. A battery or sensor
// that this machine does not have is left out.
Widget {
	id: root
	insideWidth: 744; insideHeight: 456
	// Off until the stream turns it on: a neighbour that is only preloaded must not start the readings.
	live: false
	property bool watching: false
	function look() {
		if (live !== watching) { watching = live; Machine.watch(live); }
		if (!live) { at = ""; armed = ""; began = false; } else begin();
	}
	onLiveChanged: look()
	onFreshens: Machine.foresee()
	// Its rows are made with the widget, and not when it is first looked at.
	Component.onCompleted: Machine.foresee()
	Component.onDestruction: if (watching) Machine.watch(false)
	says: ({ chosen: at, light: lit.under?.name ?? "", still: !lit.moving })
	Binding { target: Desk; property: "interfaceName"; value: Machine.link?.name ?? "" }

	Binding { target: Machine; property: "picked"; value: root.at; when: root.live }
	Binding { target: Machine; property: "armed"; value: root.armed !== ""; when: root.live }

	readonly property var now: Machine.now
	readonly property color downward: Theme.mark
	readonly property color upward: Theme.companionMark

	// The programs, sorted by processor or memory. The choice is a name, so it stays
	// on the same program when the order changes.
	property bool byMemory: false
	// Without readings the list is empty and an error takes its place.
	readonly property var ordered: Machine.failed ? [] : byMemory ? Machine.programs.memory : Machine.programs.cpu
	// The order is frozen while a program waits for the second press, so that press cannot hit another.
	property var held: null
	readonly property var list: held ?? ordered
	onArmedChanged: held = armed ? ordered : null
	// The first is chosen from the start, to show what the arrows and Enter do.
	property bool began: false
	function begin() { if (live && !began && list.length) { began = true; at = list[0].name; } }
	onListChanged: begin()
	property string at: ""
	property string armed: ""
	readonly property var program: list.find(p => p.name === at) ?? null
	Timer { id: disarm; interval: 3000; onTriggered: root.armed = "" }
	onAtChanged: armed = ""
	function called(name: string): string { return Names.program(name) || Programs.of(name)?.name || name; }
	function go(by: int) {
		const n = list.length, i = list.findIndex(p => p.name === at);
		// The chosen one may have ended: then it begins at the end one comes from.
		if (n) at = list[Math.max(0, Math.min(n - 1, (i >= 0 ? i : by > 0 ? -1 : n) + by))].name;
	}
	function close() {
		if (!program || !program.mine) return;
		if (armed !== program.name) { armed = program.name; disarm.restart(); return; }
		armed = "";
		Machine.end(program.name);
	}
	// By the pointer: a click on the row chooses it, its cross asks to close it, and a click
	// on the red row confirms. The second half of a double click does not count.
	function click(name: string, cross: bool) {
		const asks = armed === name;
		if (Click.again("program " + name + (cross || asks ? " close" : ""), asks ? Click.sure : Click.twice)) return;
		at = name;
		if (cross || asks) close();
	}
	function sort() { byMemory = !byMemory; armed = ""; }
	// How the closing went, shown for ten seconds.
	readonly property string became: {
		const e = Machine.ended;
		if (!e || (now?.at ?? 0) - e.at > 10000) return "";
		if (e.why) return e.why;
		const there = Machine.programs.cpu.some(p => p.name === e.name) || Machine.programs.memory.some(p => p.name === e.name);
		return (now?.at ?? 0) - e.at > 5000 && there ? called(e.name) + " has not closed yet" : "Asked " + called(e.name) + " to close";
	}

	keys: Machine.failed ? [] : [
		["↑ ↓", "Choose"], ...(program?.mine ? [["Enter", armed ? "Again to close it" : "Close it"]] : []),
		["S", byMemory ? "By processor" : "By memory"],
		...(Machine.links.length > 1 ? [["← →", "Network"]] : []), ["Space", Machine.paused ? "Go on" : "Pause"],
		...(armed ? [["Esc", "Back"]] : [])]
	Keys.onPressed: e => {
		if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return;
		e.accepted = true;
		if (along(e.key)) { go(along(e.key)); return; }
		switch (e.key) {
		case Qt.Key_Left: case Qt.Key_H: Machine.turn(-1); break;
		case Qt.Key_Right: case Qt.Key_L: Machine.turn(1); break;
		case Qt.Key_S: if (!e.isAutoRepeat) sort(); break;
		case Qt.Key_Space: if (!e.isAutoRepeat) Machine.paused = !Machine.paused; break;
		case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Delete: if (!e.isAutoRepeat) close(); break;
		default: e.accepted = false;
		}
	}
	Keys.onEscapePressed: e => { if (armed) armed = ""; else e.accepted = false; }

	readonly property real west: 440
	readonly property real east: insideWidth - west - Theme.room.gap
	readonly property real upper: 206
	component Note: Label { color: Theme.soft; font { pixelSize: Theme.type.note; features: ({ tnum: 1, cv05: 1, cv08: 1 }) } }

	Card {
		id: processor
		width: root.west; height: root.upper
		title: "Processor"; symbol: "memory"; about: root.now?.chip ?? ""
		readonly property real level: root.now?.cpu ?? 0
		Press {
			objectName: "hold still"
			aloud: Machine.paused ? "Go on measuring" : "Hold it still"
			parent: processor
			x: processor.width - width - 10; y: 7; width: 28; height: 26; radius: Theme.round.inner
			rest: Machine.paused ? Theme.surface : "transparent"
			visible: !Machine.failed
			onPressed: if (!Click.again("hold still")) Machine.paused = !Machine.paused
			area.onDoubleClicked: { }
			Symbol {
				anchors.centerIn: parent
				text: Machine.paused ? "play_arrow" : "pause"
				size: 17
				color: Machine.paused ? Theme.mark : Theme.soft
			}
		}
		Figure { y: -4; height: 50; size: Theme.type.large; text: Words.percent(processor.level) }
		Label {
			y: 43; height: 18; width: 170
			color: Theme.soft
			text: Machine.paused ? "Paused"
				: Words.busy(processor.level, Machine.programs.cpu[0], root.called(Machine.programs.cpu[0]?.name ?? ""))
		}
		Row {
			id: cores
			readonly property var all: root.now?.cores ?? []
			readonly property int count: all.length
			readonly property real gap: count > 24 ? 2 : 4
			readonly property real wide: Math.min(16, (220 - gap * (count - 1)) / Math.max(1, count))
			readonly property bool liquid: wide >= 6
			anchors.right: parent.right; y: 2; height: 56; spacing: gap
			Repeater {
				model: cores.count
				Rectangle {
					id: core
					required property int index
					readonly property real to: cores.all[index] ?? 0
					property real was: 0
					property real is: 0
					onToChanged: { was = is; is = to; }
					width: cores.wide; height: 56; radius: Math.min(4, width / 2); color: Theme.alpha(Theme.text, 0.07)
					// The busier it is, the choppier. On many cores it would be too narrow to be seen.
					Loader {
						active: cores.liquid; anchors.fill: parent; opacity: 0.55 + 0.45 * core.is
						sourceComponent: Fill {
							id: inside
							upright: true
							radius: core.radius
							least: 3
							value: core.to
							stuff: "choppy"
							tone: core.is > 0.9 ? Theme.hue("red") : Theme.accent
							ground: Theme.raised
							Connections {
								target: Machine
								enabled: root.live
								function onNowChanged() {
									if (core.to > 0.05) inside.stir(core.to, Math.sin(core.index * 2.4 + Machine.past.length) < 0 ? -1 : 1);
								}
							}
						}
					}
					Rectangle {
						visible: !cores.liquid
						anchors.bottom: parent.bottom; width: parent.width; radius: parent.radius
						height: Math.max(3, 56 * (core.was + (core.is - core.was) * Machine.beat))
						color: core.is > 0.9 ? Theme.hue("red") : Theme.accent
						opacity: 0.55 + 0.45 * core.is
					}
				}
			}
		}
		Hairline { y: 72; width: parent.width; color: Theme.alpha(Theme.text, 0.06) }
		// The 50% line. 100% stays a little below the hairline above, so that full load does not merge with it.
		Rectangle { y: 112; width: parent.width; height: 1; color: Theme.alpha(Theme.text, 0.05) }
		Past {
			id: work
			y: 82; width: parent.width; height: 60
			values: Words.laid(Machine.past, Machine.span, r => r.cpu); beat: Machine.beat
		}
		// Before the first reading: the kernel's load average, as a share of the cores.
		Rectangle {
			// A single reading, as a glimpse leaves it, is no line yet.
			readonly property int first: work.values.findIndex((v, i, all) => v !== null && (i === all.length - 1 || all[i + 1] !== null))
			readonly property real level: Math.min(1, (root.now?.load?.[0] ?? 0) / Math.max(1, cores.count))
			visible: first > 0
			y: 142 - height; width: Math.max(0, first * work.step); height: Math.max(2, 58.5 * level)
			// Faded out towards the past.
			component Fade: Gradient {
				id: fade
				property real most: 0.1
				orientation: Gradient.Horizontal
				GradientStop { position: 0; color: Theme.alpha(Theme.accent, 0) }
				GradientStop { position: 1; color: Theme.alpha(Theme.accent, fade.most) }
			}
			gradient: Fade { most: 0.16 }
			Hairline { width: parent.width; thick: 1.5; gradient: Fade { most: 0.6 } }
			Note {
				visible: parent.width > 150; x: 6; y: parent.height > 24 ? 5 : -19
				readonly property real level: parent.level
				text: (level < 0.1 ? "Hardly busy" : level < 0.6 ? "A little busy"
					: level < 1 ? "Busy" : "Very busy") + " in the last minute"
			}
		}
	}

	Card {
		id: network
		x: root.west + Theme.room.gap; width: root.east; height: root.upper; wave: 1
		readonly property var link: Machine.link
		Press {
			objectName: "next network"
			aloud: "The next network"
			parent: network
			x: network.width - width - 10; y: 7; width: 28; height: 26; radius: Theme.round.inner
			visible: Machine.links.length > 1
			onPressed: Machine.turn(1)
			Symbol { anchors.centerIn: parent; text: "chevron_right"; size: 19; color: Theme.soft }
		}
		title: "Network"; symbol: "swap_vert"
		about: !link ? ""
			: ({ wifi: "Wi-Fi", wired: Names.say.wired, tunnel: "VPN", virtual: "Virtual", loopback: "This computer" })[link.kind] + "  "
				+ link.name
		readonly property var down: Words.laid(Machine.past, Machine.span, r => link ? r.links[link.name]?.[0] : null)
		readonly property var up: Words.laid(Machine.past, Machine.span, r => link ? r.links[link.name]?.[1] : null)
		readonly property real peak: {
			let p = 0;
			for (let i = 0; i < down.length; i++) p = Math.max(p, down[i] ?? 0, up[i] ?? 0);
			return p;
		}
		readonly property real high: Words.roof(peak)
		component Way: Item {
			id: way
			property string sign: ""
			property real value: 0
			property color ink: root.downward
			width: 130; height: 28
			Symbol { height: parent.height; text: way.sign; size: 18; color: way.ink }
			Figure { x: 23; height: parent.height; size: Theme.type.title; text: Words.rate(way.value) }
		}
		Way { sign: "arrow_downward"; value: network.link?.down ?? 0 }
		Way { x: 136; sign: "arrow_upward"; value: network.link?.up ?? 0; ink: root.upward }
		Past { y: 39; width: parent.width; height: 46; values: network.down; high: network.high; colour: root.downward; beat: Machine.beat }
		Past {
			y: 86; width: parent.width; height: 46
			values: network.up
			high: network.high
			colour: root.upward
			beat: Machine.beat
			down: true
		}
		Hairline { y: 85; width: parent.width; color: Theme.alpha(Theme.text, 0.18) }
		Note {
			y: 137; height: 16
			text: network.peak >= 1000 ? "Peak " + Words.rate(network.peak)
				: network.down.every(v => v !== null) ? "Quiet for two minutes" : "Quiet"
		}
		Note {
			anchors.right: parent.right; y: 137; height: 16
			text: network.link ? Words.size(network.link.rx) + " in, " + Words.size(network.link.tx) + " out" : ""
		}
	}

	Card {
		id: programs
		y: root.upper + Theme.room.gap; width: root.west; height: root.insideHeight - y; wave: 1
		title: "Programs"; symbol: "apps"; about: root.became || (Machine.programs.count ? Machine.programs.count + " running" : "")
		Press {
			parent: programs
			x: programs.width - width - 10; y: 8; width: order.implicitWidth + 22; height: 26
			radius: Theme.round.inner
			rest: Theme.surface
			objectName: "sort"
			aloud: root.byMemory ? "By memory" : "By processor"
			onPressed: root.sort()
			Label {
				id: order; anchors.centerIn: parent
				text: root.byMemory ? "By memory" : "By processor"
				font.pixelSize: Theme.type.small
				color: Theme.soft
			}
		}
		Honey { id: near; anchors.fill: parent }
		Honey { id: lit; anchors.fill: parent }
		// Each program keeps its row: when the order changes, the row moves to its new place.
		Stays { id: stays; items: root.list.slice(0, 5); key: p => p.name; live: root.live }
		Repeater {
			model: ScriptModel { values: stays.all }
			Item {
				id: row
				required property var modelData
				readonly property int index: modelData?.at ?? -1
				readonly property var it: modelData?.item ?? null
				// Kept while a row that has left the list fades out.
				property int lane: 0
				onIndexChanged: if (index >= 0) lane = index
				Component.onCompleted: lane = Math.max(0, index)
				Spring { id: place; to: row.lane * 38; enabled: row.modelData?.runs ?? false; feel: Water.calm }
				opacity: modelData?.seen ?? 0; enabled: index >= 0
				readonly property bool on: it !== null && it.name === root.at
				readonly property bool armed: it !== null && it.name === root.armed
				readonly property string name: it ? root.called(it.name) : ""
				readonly property bool aimed: hover.hovered
				readonly property bool closes: (aimed || on) && !armed && it !== null && it.mine
				readonly property real most: root.byMemory ? Math.max(1, root.list[0]?.memory ?? 1)
					: Math.max(0.1, root.list[0]?.cpu ?? 0.1)
				visible: it !== null
				x: -6; y: place.value; width: parent.width + 12; height: 36
				Lies { of: near; on: row.aimed && !row.on; colour: Theme.hover }
				Lies { of: lit; on: row.on; name: row.it?.name ?? "" }
				Danger {
					anchors.fill: parent; opacity: red.value; visible: opacity > 0
					Spring { id: red; to: row.armed ? 1 : 0; feel: Water.snap; epsilon: 0.005 }
				}
				HoverHandler { id: hover }
				MouseArea {
					anchors.fill: parent
					cursorShape: Qt.PointingHandCursor
					onClicked: root.click(row.it.name, false)
					onDoubleClicked: { }
				}
				Press {
					id: cross
					objectName: row.armed ? "keep " + row.it.name : "close " + (row.it?.name ?? "")
					aloud: (row.armed ? "Keep " : "Close ") + row.name
					visible: row.closes || row.armed
					x: row.armed ? row.width - 34 : 198; y: 4; width: 28; height: 28
					lit: row.armed ? Theme.alpha(Theme.base, 0.2) : Theme.alpha(Theme.text, 0.1)
					onPressed: { if (row.armed) root.armed = ""; else root.click(row.it.name, true); }
					area.onDoubleClicked: { }
					Symbol { anchors.centerIn: parent; text: "close"; size: 17; color: row.armed ? Theme.base : Theme.soft }
				}
				AppIcon { x: 8; y: 6; width: 24; height: 24; app: row.it?.name ?? ""; name: row.name; visible: !row.armed }
				Symbol { visible: row.armed; x: 8; width: 24; height: parent.height; text: "warning"; size: 20; color: Theme.base }
				Label {
					visible: row.armed; x: 42; width: parent.width - 82; height: parent.height; color: Theme.base; font.weight: Font.Medium
					text: "Again to close " + row.name + (row.it?.count > 1 ? " and its " + row.it.count + " parts" : "")
				}
				Row {
					visible: !row.armed
					x: 42; height: parent.height; spacing: 8
					Label {
						id: name; height: parent.height
						width: Math.min(implicitWidth, times.room - (times.implicitWidth ? times.implicitWidth + 8 : 0))
						text: row.name
						font.weight: Font.Medium
					}
					Label {
						id: times
						readonly property real room: row.closes ? 154 : 182
						height: parent.height; width: implicitWidth
						color: Theme.soft
						font.pixelSize: Theme.type.small
						text: row.on && !row.it.mine ? "Needed" : row.it?.count > 1 ? row.it.count + "×" : ""
					}
				}
				Meter {
					visible: !row.armed; x: 230; y: 16; width: 78
					value: row.it ? (root.byMemory ? row.it.memory : row.it.cpu) / row.most : 0
					colour: Theme.alpha(Theme.text, 0.42)
				}
				component Amount: Label {
					visible: !row.armed; height: row.height
					horizontalAlignment: Text.AlignRight
					font { features: ({ tnum: 1, cv05: 1, cv08: 1 }); weight: strong ? Font.Medium : Font.Normal }
					property bool strong: false
					color: strong ? Theme.text : Theme.soft
				}
				Amount {
					x: 312; width: 44
					strong: !root.byMemory
					text: row.it ? (row.it.cpu > 0 && row.it.cpu < 0.005 ? "< 1%" : Words.percent(row.it.cpu)) : ""
				}
				Amount { x: parent.width - 70; width: 60; strong: root.byMemory; text: row.it ? Words.size(row.it.memory, 1024) : "" }
			}
		}
		Nothing {
			anchors.centerIn: parent
			there: Machine.failed
			symbol: "heart_broken"
			title: "No readings are coming in"
			text: "Run watari monitor in a terminal to see why."
		}
	}

	Card {
		id: vitals
		x: root.west + Theme.room.gap; y: root.upper + Theme.room.gap; width: root.east; height: root.insideHeight - y; wave: 2; pad: 14
		readonly property var battery: UPower.displayDevice
		readonly property bool powered: Charge.now.there
		readonly property var health: powered ? UPower.devices.values.find(d => d.isLaptopBattery && d.healthSupported) ?? null : null
		readonly property bool charging: Charge.now.charging
		// All from the one reading: from two places it would be made twice, and with it every row.
		readonly property string names: [
			root.now?.memory ? "memory" : "", ...(powered ? ["battery"] : []), ...(root.now?.disks ?? []).slice(0, 2).map((d, i) => "disk" + i),
			...(root.now?.heat ? ["heat"] : []), root.now ? "up" : ""
		].filter(n => n).join(" ")
		readonly property var rows: names ? names.split(" ") : []
		// With few rows there is room for a note under each.
		readonly property bool roomy: rows.length <= 5
		readonly property real each: (height - 2 * pad + 6) / Math.max(1, rows.length)
		function tell(name: string): var {
			const n = root.now, m = n?.memory;
			if (!n) return {};
			switch (name) {
			case "memory": return {
				symbol: "memory_alt", name: "Memory", value: Words.part(m.used, m.all, 1024), part: m.used / m.all,
				more: (m.used + m.cache) / m.all,
				note: m.swap && m.swap.used > 1e8 ? Words.size(m.swap.used, 1024) + " moved to the disk"
					: Words.size(m.cache, 1024) + " of recent files" };
			case "battery": {
				const b = battery;
				return {
					symbol: charging ? "battery_charging_full" : "battery_5_bar", name: "Battery",
					ink: Charge.now.low ? "red" : charging ? "green" : "", part: Charge.now.part,
					value: Charge.words,
					note: [
						health ? "Health " + Math.round(health.healthPercentage) + "%" : "",
						Math.abs(b.changeRate) > 0.05 ? Math.abs(b.changeRate).toFixed(1) + " W " + (Charge.now.how === "falling" ? "out" : "in") : ""
					].filter(t => t).join(", ") };
			}
			case "heat": return {
				symbol: "thermostat", name: "Heat", ink: n.heat.now >= 85 ? "red" : "", value: Math.round(n.heat.now) + "°C",
				part: Math.max(0, (n.heat.now - 20) / 80),
				note: n.fan ? "Fan at " + n.fan + " rpm" : n.fan === 0 ? "Fan is off" : n.heat.now >= 85 ? "Hot" : ""
			};
			case "up": return { symbol: "schedule", name: "Running for", value: Words.lasting(n.uptime), part: -1, note: "" };
			default: {
				const d = Machine.disks[Number(name.slice(4))];
				if (!d) return {};
				return {
					symbol: "hard_drive", name: d.name === "System" || d.name === "Home" ? d.name + " disk" : d.name,
					ink: Machine.full(d) > 0.92 ? "red" : "", value: Words.size(d.free) + " free", part: Machine.full(d),
					note: name === "disk0" && n.io && n.io.read + n.io.write > 1000
						? "Reads " + Words.rate(n.io.read) + ", writes " + Words.rate(n.io.write)
						: Words.part(d.used, d.used + d.free) + " used" };
			}
			}
		}
		Repeater {
			model: vitals.rows
			Item {
				id: vital
				required property string modelData
				required property int index
				readonly property var it: vitals.tell(modelData)
				readonly property bool talks: vitals.roomy && !!it.note && vitals.each > 44
				y: index * vitals.each; width: parent.width; height: vitals.each - 6
				Symbol { height: 18; text: vital.it.symbol ?? ""; size: 17; color: vital.it.ink ? Theme.write(vital.it.ink) : Theme.soft }
				Label { x: 25; width: parent.width - x - much.width - 10; height: 18; text: vital.it.name ?? ""; color: Theme.soft }
				Label {
					id: much; anchors.right: parent.right; height: 18
					text: vital.it.value ?? ""
					font { weight: Font.Medium; features: ({ tnum: 1, cv05: 1, cv08: 1 }) }
				}
				Meter {
					visible: !!vital.it.more; y: 22; width: parent.width
					value: vital.it.more ?? 0
					colour: Theme.alpha(Theme.accent, 0.38)
				}
				// Memory creeps, a battery is heavy. A disk hardly ever moves, and heat is nothing that fills.
				Meter {
					stuff: ({ memory: "thick", battery: "heavy" })[vital.modelData] ?? ""
					visible: vital.it.part >= 0; y: 22; width: parent.width
					value: Math.max(0, vital.it.part ?? 0)
					colour: vital.it.ink ? Theme.hue(vital.it.ink) : Theme.accent
					color: vital.it.more ? "transparent" : Theme.alpha(Theme.text, 0.09)
				}
				Note { visible: vital.talks; y: 29; height: 15; width: parent.width; text: vital.it.note ?? "" }
			}
		}
	}
}
