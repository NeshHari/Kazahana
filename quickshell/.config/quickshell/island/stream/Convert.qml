import QtQuick
import Quickshell
import qs
import qs.parts
import qs.seseragi
import "../sums.mjs" as Sums

// One line to write in, and its answer at once: sums, units, money and the time
// elsewhere (sums.mjs reads them, Rates.qml has the rates). Below it the last
// answers, and the conversions used most.
Widget {
	id: root
	insideWidth: 690; insideHeight: 408
	wants: entry

	readonly property var past: Memory.data.sums ?? []
	readonly property var got: Sums.solve(entry.text, Object.assign({ last: past[0]?.value }, Rates.context))
	readonly property var answer: got && !got.wants ? got : null
	// A line that is still being typed often has no answer: the one before stays,
	// pale, so that nothing blinks.
	property var seen: null
	// Uses only `got`: what is bound to it, like `answer`, may not be up to date yet.
	onGotChanged: {
		if (got && !got.wants) seen = got; else if (!entry.text || got) seen = null;
		if (got?.wants === "rates" || got?.kind === "money") Rates.need(); else if (got?.wants === "zone") Rates.needZone(got.zone);
	}

	// The row chosen below, -1 for the line itself.
	property int choice: -1
	property bool armed: false
	Timer { id: disarm; interval: 3000; onTriggered: root.armed = false }
	onChoiceChanged: armed = false
	onLiveChanged: if (!live) armed = false
	property double asks: 0
	onArmedChanged: if (armed) asks = Date.now()
	// With the pointer: a double click asks, but does not confirm by itself.
	function removeAt(i: int) { choice = i; if (!armed || Date.now() - asks > 350) remove(); }

	// The conversion in the line, or null: { n, from, to }.
	readonly property var turns: answer ? Sums.turned(entry.text, answer.pair) : null
	// Which of its units is being chosen: "", "from" or "to".
	property string choosing: ""
	onTurnsChanged: if (!turns) choosing = ""
	readonly property var others: choosing && turns ? Sums.alike(turns[choosing]).filter(u => !u.code || Rates.rates?.[u.code]) : []
	function say(from: string, to: string) { write(turns.n + " " + Sums.word(from, turns.n) + " in " + Sums.word(to, 2)); }
	function swap() { if (turns) say(turns.to, turns.from); }
	function take(name: string) {
		const from = choosing === "from" ? name : turns.from, to = choosing === "to" ? name : turns.to;
		// Choosing the unit on the other side swaps the two.
		if (from === to) swap(); else say(from, to);
		choosing = "";
	}
	readonly property bool lacks: got?.wants === "rates" && Rates.failed
	property bool copied: false
	Timer { id: settle; interval: 1800; onTriggered: root.copied = false }
	function copy(text: string) { Quickshell.execDetached(["wl-copy", "--", text]); copied = true; settle.restart(); }
	function enter(whole: bool) {
		if (choice >= 0) {
			const p = past[choice];
			if (!p) return;
			if (whole) { write(p.line); return; }
			copy(p.plain);
			return;
		}
		if (!answer) { if (lacks) Rates.again(); return; }
		copy(answer.plain + (whole && answer.unit && answer.kind !== "time" ? " " + answer.unit : ""));
		const line = entry.text.trim();
		Memory.put(
			"sums",
			[
				{
					line: line, plain: answer.plain, shown: answer.shown, unit: answer.unit,
					value: answer.kind === "sum" && answer.unit !== "%" ? answer.value : null
				},
				...past.filter(p => p.line !== line)
			].slice(0, 20)
		);
		if (answer.pair) {
			const k = answer.pair.join(">"), all = Memory.data.pairs ?? {};
			Memory.put("pairs", Object.assign({}, all, { [k]: (all[k] ?? 0) + 1 }));
		}
		// Selected, so that typing replaces it.
		entry.selectAll();
	}
	function write(line: string) { choice = -1; entry.text = line; entry.forceActiveFocus(); entry.cursorPosition = line.length; }
	function remove() {
		if (choice < 0) return;
		if (!armed) { armed = true; disarm.restart(); return; }
		armed = false;
		Memory.put("sums", past.filter((p, i) => i !== choice));
		choice = Math.min(choice, past.length - 1);
	}

	// The conversions used most, filled up with common ones. The tiles show them
	// for the number in the line.
	readonly property var pairs: {
		const used = Object.entries(Memory.data.pairs ?? {}).filter(
			([k]) => k.split(">").every(n => Sums.unitNamed(n))
		).sort((a, b) => b[1] - a[1]).map(([k]) => k),
			out = [];
		const other = Money.code === "USD" ? "EUR" : "USD";
		for (const k of [...used, "km>mile", "°C>°F", Money.code ? other + ">" + Money.code : "EUR>USD", "kg>pound", "cup>ml", "inch>cm"])
			if (out.length < 6 && !out.includes(k) && !out.includes(k.split(">").reverse().join(">"))) out.push(k);
		return out.map(k => k.split(">"));
	}
	readonly property string number: /^\s*-?\d+(?:[.,]\d+)?\s*$/.test(entry.text) ? entry.text.trim() : ""
	function pair(i: int) {
		const p = pairs[i];
		if (!p) return;
		// The same pair again swaps it.
		const m = /^(-?[\d.,]+) (.+) in (.+)$/.exec(entry.text), same = m && m[2] === p[0] && m[3] === p[1];
		write((number || (m ? m[1] : "1")) + " " + (same ? p[1] + " in " + p[0] : p[0] + " in " + p[1]));
	}

	says: ({
		chosen: choice, rows: past.length, line: entry.text, picked: entry.selectedText, caret: entry.cursorPosition, copied, armed,
		choosing, shown: seen?.shown ?? "", unit: seen?.unit ?? "",
		// Where things are on the screen, for the checks with a pointer.
		at: Water.moving === 0
			? {
				entry: spot(entry, 4, 20), swap: spot(swaps), from: spot(fromChip), to: spot(toChip), copy: spot(copies),
				first: spot(list, list.width / 3, 17), again: spot(list, list.width - 46, 17), away: spot(list, list.width - 18, 17),
				other: spot(offers, 30, 60)
			}
			: null,
		light: rowLit.under?.name ?? "", still: !rowLit.moving })
	function spot(what: Item, x: var, y: var): var {
		const p = what.mapToItem(null, x ?? what.width / 2, y ?? what.height / 2);
		return [Math.round(p.x), Math.round(p.y)];
	}
	keys: choosing ? [["Esc", "Back"]]
		: choice >= 0
			? [
				["↑ ↓", "Choose"], ["Enter", "Copy"], ["Shift Enter", "Write it again"], ["Del", armed ? "Again to remove" : "Remove"],
				["Esc", "Back"]
			]
		: [
			...(
				lacks ? [["Enter", "Try again"]]
				: seen ? [["Enter", "Copy"], ...(seen.unit && seen.kind !== "time" ? [["Shift Enter", "With its unit"]] : [])] : []
			),
			...(turns ? [["Ctrl S", "Swap"]] : []), ...(past.length ? [["↑ ↓", "Last answers"]] : []),
			...(entry.text ? [["Esc", "Clear"]] : [])
		]

	Card {
		width: root.insideWidth; height: 148; pad: 0
		Symbol { x: 18; y: 12; height: 40; text: "calculate"; size: 22; color: Theme.soft }
		Label {
			x: 56; y: 12; height: 40; width: 600; visible: !entry.text
			text: "18% of 64,  5 km in miles,  30 usd in eur,  15:00 in tokyo"
			color: Theme.faint
			font.pixelSize: Theme.type.head
		}
		TextInput {
			id: entry
			x: 52; y: 12; width: root.insideWidth - 104; height: 40
			focus: true; clip: true; maximumLength: 200
			verticalAlignment: TextInput.AlignVCenter
			color: Theme.text; selectionColor: Theme.accent; selectedTextColor: Theme.overAccent
			font {
				family: Theme.font
				pixelSize: Theme.type.title
				features: ({ tnum: 1 })
				weight: Theme.fontWeight
				variableAxes: Theme.fontAxes
				letterSpacing: Theme.fontSpacing
			}
			onTextEdited: { root.choice = -1; root.copied = false; }
			Keys.priority: Keys.BeforeItem
			Keys.onPressed: e => {
				e.accepted = true;
				if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) {
					if (!e.isAutoRepeat) root.enter(!!(e.modifiers & Qt.ShiftModifier));
				}
				else if (e.key === Qt.Key_Up) root.choice = root.choice < 0 ? (root.past.length ? 0 : -1) : root.choice - 1;
				else if (e.key === Qt.Key_Down) root.choice = Math.min(root.past.length - 1, root.choice + 1);
				else if (e.key === Qt.Key_Delete && root.choice >= 0) { if (!e.isAutoRepeat) root.remove(); }
				else if (e.key === Qt.Key_Escape && root.choosing) root.choosing = "";
				else if (e.key === Qt.Key_S && (e.modifiers & Qt.ControlModifier) && root.turns) root.swap();
				else if (e.key === Qt.Key_Escape && root.choice >= 0) root.choice = -1;
				else if (e.key === Qt.Key_Escape && text) clear();
				else if ((e.modifiers & Qt.ControlModifier) && e.key >= Qt.Key_1 && e.key <= Qt.Key_6) root.pair(e.key - Qt.Key_1);
				else e.accepted = false;
			}
		}
		Press {
			anchors { right: parent.right; rightMargin: 14 }
			y: 17; width: 30; height: 30; visible: entry.text !== ""
			aloud: "Empty the line"
			onPressed: { root.choice = -1; root.copied = false; entry.clear(); entry.forceActiveFocus(); }
			Symbol { anchors.centerIn: parent; text: "close"; size: 18; color: Theme.soft }
		}
		Rectangle { x: 18; y: 56; width: parent.width - 36; height: 1; color: Theme.alpha(Theme.text, 0.09) }

		Item {
			x: 18; y: 62; width: parent.width - 170; height: 80
			opacity: pale.value
			Spring { id: pale; to: root.answer || !entry.text ? 1 : 0.4; feel: Water.still; epsilon: 0.004 }
			visible: !!root.seen
			Figure {
				id: figure; height: 52
				text: root.seen?.shown ?? ""
				size: text.length > 22 ? Theme.type.title : text.length > 13 ? Theme.type.figure : Theme.type.large
				color: Theme.text
			}
			Title {
				anchors { baseline: figure.baseline; left: figure.right; leftMargin: 10 }
				text: root.seen?.unit ?? ""
				size: Theme.type.title
				color: Theme.mark
				width: Math.min(implicitWidth, parent.width - figure.width - 10)
			}
			Label {
				y: 54; height: 18; width: chips.visible ? root.insideWidth - 48 - chips.width : parent.width; color: Theme.soft
				text: [
					root.seen?.note, root.seen?.date ? "European Central Bank, " + Sums.spoken(root.seen.date) : ""
				].filter(s => s).join("   ·   ")
			}
		}
		Column {
			x: 18; y: 72; spacing: 2
			visible: !root.seen
			readonly property bool waits: !!root.got?.wants
			Title {
				height: 32
				text: !parent.waits ? "Sums, units, money, time elsewhere" : root.got.wants === "zone" ? "Looking at the clock there…"
					: Rates.failed ? "No rates yet" : "Asking what it is worth…"
				size: Theme.type.title
				color: Theme.soft
			}
			Label {
				height: 20
				text: !parent.waits ? "The answer appears as you type" : Rates.failed ? "The European Central Bank cannot be reached"
					: "The European Central Bank’s rates, once a day"
				color: Theme.soft
			}
		}
		Button {
			visible: root.lacks
			anchors { right: parent.right; rightMargin: 18 }
			y: 72; primary: true; symbol: "refresh"; text: "Try again"; key: "Enter"
			onPressed: Rates.again()
		}
		// The two units: a click on one offers others.
		Row {
			id: chips
			anchors { right: parent.right; rightMargin: 18 }
			y: 110; height: 30; spacing: 4; visible: root.turns !== null
			component Chip: Button {
				property string which
				implicitHeight: 28
				text: root.turns ? Sums.word(root.turns[which], which === "from" ? root.turns.n : 2) : ""
				chosen: root.choosing === which
				onPressed: root.choosing = root.choosing === which ? "" : which
			}
			Chip { id: fromChip; which: "from" }
			Button { id: swaps; implicitHeight: 28; symbol: "swap_horiz"; aloud: "Swap them"; onPressed: root.swap() }
			Chip { id: toChip; which: "to" }
		}
		Button {
			id: copies
			visible: !root.lacks
			anchors { right: parent.right; rightMargin: 18 }
			// The main button, but quiet until there is something to copy.
			y: 66; primary: root.seen !== null; enabled: !!root.answer
			symbol: root.copied && root.choice < 0 ? "check" : "content_copy"
			text: root.copied && root.choice < 0 ? "Copied" : "Copy"
			key: root.copied ? "" : "Enter"
			onPressed: { root.choice = -1; root.enter(false); }
		}
	}

	Card {
		y: 158; width: 340; height: 250; wave: 1; title: "Last answers"; symbol: "history"; pad: 14
		// There are more than are in sight.
		about: root.past.length > 6 ? root.past.length : ""
		ListView {
			id: list
			x: -8; width: parent.width + 16; height: 204; clip: true
			Stays { id: stays; items: root.past; key: p => p.line; live: root.live }
			model: ScriptModel { values: stays.all }
			currentIndex: -1; boundsBehavior: Flickable.StopAtBounds
			readonly property int now: root.choice < 0 ? -1 : stays.place(root.choice)
			function see() { if (now >= 0) positionViewAtIndex(now, ListView.Contain); }
			onNowChanged: Qt.callLater(see)
			// A new answer comes in at the top, so the list scrolls there.
			onContentHeightChanged: if (stays.moving && root.choice < 0) Qt.callLater(positionViewAtBeginning)
			Honey { id: near; z: -1; anchors.fill: parent }
			Honey { id: rowLit; z: -1; anchors.fill: parent }
			delegate: Stay { id: stay; tall: 34; Press {
				id: line
				aloud: modelData.line + ", " + modelData.shown
				readonly property var modelData: stay.item
				readonly property int index: stay.at
				readonly property bool on: index >= 0 && index === root.choice
				width: list.width; height: stay.room; radius: Theme.round.inner
				honey: near; lit: on ? "transparent" : Theme.hover
				Lies { of: rowLit; on: line.on; name: String(line.index) }
				readonly property bool asks: on && root.armed
				Danger {
					anchors.fill: parent; opacity: red.value; visible: opacity > 0
					Spring { id: red; to: line.asks ? 1 : 0; feel: Water.snap; epsilon: 0.005 }
				}
				// A click copies the answer, a right click writes the line again.
				onPressed: { root.choice = index; root.enter(false); }
				onOther: e => { if (e.button === Qt.RightButton) { root.choice = index; root.enter(true); } }
				HoverHandler { id: beside }
				Spring { id: aside; to: beside.hovered || line.on ? 58 : 0; feel: Water.still; epsilon: 0.3 }
				Row {
					anchors { right: parent.right; rightMargin: 3; verticalCenter: parent.verticalCenter }
					visible: aside.value > 40; z: 1
					component Way: Press {
						property string symbol
						width: 28; height: 28
						lit: Theme.mix(Theme.hover, Theme.text, 0.1)
						Symbol { anchors.centerIn: parent; text: parent.symbol; size: 16; color: line.asks ? Theme.base : Theme.soft }
					}
					Way { symbol: "edit"; aloud: "Write it again"; onPressed: root.write(line.modelData.line) }
					Way { symbol: "close"; aloud: "Remove it"; onPressed: root.removeAt(line.index) }
				}
				Label {
					x: 10; height: parent.height
					width: parent.width - result.width - 34 - aside.value
					text: line.modelData.line
					color: line.asks ? Theme.base : Theme.soft
				}
				Row {
					id: result
					anchors { right: parent.right; rightMargin: 10 + aside.value }
					height: parent.height; spacing: 6
					Symbol {
						visible: line.asks || line.on && root.copied; height: parent.height
						text: line.asks ? "warning" : "check"
						size: 16
						color: line.asks ? Theme.base : Theme.mark
					}
					Title {
						id: much
						height: parent.height
						text: line.asks ? "Again to remove" : line.modelData.shown
						color: line.asks ? Theme.base : Theme.text
						width: Math.min(implicitWidth, 200)
					}
					// The line beside it names the unit too: where there is no room for both, the number is worth more.
					Title {
						height: parent.height
						visible: !line.asks && text !== "" && much.implicitWidth + implicitWidth + 6 <= 200
						text: line.modelData.unit ?? ""
					}
				}
			} }
		}
		Nothing {
			anchors.horizontalCenter: parent.horizontalCenter; y: 18
			there: !root.past.length
			room: 270
			symbol: "history"
			title: "Nothing yet"
			text: "Enter copies an answer and keeps it here. Begin with “ans” or a sign to go on from it."
		}
	}

	// They come in one after the other as cards do, and the highlight with them.
	Item {
		x: 350; y: 158; width: 340; height: 250
		transform: Translate { x: root.drift * 52 }
		// The units to choose from, in place of the tiles.
		Spring { id: chooses; to: root.choosing === "" ? 0 : 1; feel: Water.still; epsilon: 0.004 }
		Card {
			// Which of the two it is for, kept while it fades out.
			property string which: ""
			Connections { target: root; function onChoosingChanged() { if (root.choosing) offered.which = root.choosing; } }
			id: offered
			anchors.fill: parent; pad: 14; visible: opacity > 0; opacity: Math.max(0, chooses.value * 2 - 1)
			title: which === "from" ? "From" : "Into"; symbol: "straighten"
			Flickable {
				id: offers
				width: parent.width; height: 204; contentHeight: many.height; clip: true; boundsBehavior: Flickable.StopAtBounds
				Flow {
					id: many
					width: parent.width; spacing: 6
					Repeater {
						model: root.others
						Button {
							required property var modelData
							implicitHeight: 30
							text: modelData.many
							chosen: root.turns?.[root.choosing] === modelData.one
							onPressed: root.take(modelData.one)
						}
					}
				}
			}
		}
		Honey { id: tiles; anchors.fill: parent; visible: chooses.value < 0.5 }
		Repeater {
			model: root.pairs
			Press {
				id: both
				aloud: (root.number || "1") + " " + modelData[0] + " in " + modelData[1]
				required property var modelData
				required property int index
				readonly property var got: Sums.solve((root.number || "1") + " " + modelData[0] + " in " + modelData[1], Rates.context)
				readonly property var u: Sums.unitNamed(modelData[0])
				visible: opacity > 0; opacity: Math.max(0, 1 - chooses.value * 2)
				x: (index % 2) * 175; y: Math.floor(index / 2) * 86; width: 165; height: 78; radius: Theme.round.card
				honey: tiles; rest: Theme.raised; lit: Theme.alpha(Theme.text, 0.06)
				border { width: 1; color: Theme.mix(Theme.raised, Theme.text, Theme.lightTheme ? 0.06 : 0.045) }
				onPressed: root.pair(index)
				// Money without rates: why, and what a click does.
				readonly property bool unrated: !got?.shown && !!Sums.unitNamed(modelData[1]).code
				Label {
					x: 13; y: 9; height: 18; width: 100
					text: (root.number || "1") + " " + ((root.number || "1") === "1" ? both.u.one : both.u.many)
						+ (both.unrated ? " in " + both.modelData[1] : "")
					color: Theme.soft
				}
				Title { visible: both.unrated; x: 13; y: 31; height: 22; text: Rates.busy ? "Asking…" : "No rates yet"; color: Theme.soft }
				Label {
					visible: both.unrated && !Rates.busy; x: 13; y: 53; height: 16
					width: parent.width - 26
					text: Rates.failed ? "The bank does not answer" : "Click to ask for them"
					color: Theme.soft
					font.pixelSize: Theme.type.note
				}
				Label {
					anchors { right: parent.right; rightMargin: 12 }
					y: 9; height: 18
					text: "Ctrl " + (both.index + 1)
					font.pixelSize: Theme.type.note
					color: Theme.faint
				}
				Figure {
					id: worth; visible: !both.unrated; x: 13; y: 32; height: 34
					text: both.got?.shown ?? "–"
					size: text.length > 8 ? Theme.type.head : Theme.type.title
				}
				Label {
					visible: worth.visible
					anchors { baseline: worth.baseline; left: worth.right; leftMargin: 6 }
					width: both.width - worth.width - 30
					text: both.got?.unit || Sums.unitNamed(both.modelData[1]).many
					color: Theme.soft
					font.weight: Font.Medium
				}
			}
		}
	}
}
