import Quickshell
import QtQuick
import QtQuick.Shapes as Draw
import qs
import qs.parts
import qs.seseragi
import "../radio.mjs" as Said
import "../names.mjs" as Names

// What this machine is connected to: the network in use large on the left with
// all others below it, Bluetooth and the VPNs on the right. W, B and V go to each.
// A network's password is asked for in its own row.
Widget {
	id: root
	insideWidth: 740; insideHeight: 446
	property bool watching: false
	function look() { if (live !== watching) { watching = live; Radio.watch(live); } if (!live) { put(); armed = ""; } }
	onLiveChanged: look()
	onFreshens: Radio.foresee()
	Component.onDestruction: if (watching) Radio.watch(false)

	// --- What can be chosen. Each side remembers its own choice, by an id that stays
	// the same when others come and go.
	readonly property string home: Radio.wifiThere || !Radio.blueThere ? "wifi" : "blue"
	property string side: home
	property var at: ({ wifi: "", blue: "", vpn: "" })
	// Name and sign are kept in the row, which still shows them as it closes when the thing is gone.
	function net(n: var, kind: string): var {
		return {
			id: "net:" + n.name, kind, it: n, name: n.name,
			sign: kind === "away" ? "wifi_off"
				: [
					"wifi_off", "network_wifi_1_bar", "network_wifi_2_bar", "network_wifi_3_bar", "signal_wifi_4_bar"
				][Said.bars(n.signalStrength ?? 0)]
		};
	}
	function device(d: var, kind: string): var {
		return { id: d.dbusPath, kind, it: d, name: Radio.called(d), sign: Said.sign(d.icon, d.name) };
	}
	readonly property var wifiNow: [
		...Radio.networks.map(n => net(n, n.connected ? "here" : "net")), ...Radio.away.map(n => net(n, "away"))
	]
	readonly property var blueNow: [...Radio.paired.map(d => device(d, "paired")), ...Radio.found.map(d => device(d, "found"))]
	// The rows as they are shown. While the pointer is over a list its rows keep their places,
	// or a click would hit the wrong one, and new ones go to the end.
	property var wifiRows: []
	property var blueRows: []
	function kept(were: var, are: var, over: bool): var {
		return !over ? are
			: [...were.map(w => are.find(r => r.id === w.id)).filter(r => r), ...are.filter(r => !were.some(w => w.id === r.id))];
	}
	function orderWifi() { wifiRows = kept(wifiRows, wifiNow, netList.over); }
	function orderBlue() { blueRows = kept(blueRows, blueNow, blueList.over); }
	onWifiNowChanged: orderWifi()
	onBlueNowChanged: orderBlue()
	Component.onCompleted: { orderWifi(); orderBlue(); }
	readonly property var vpnRows: Radio.vpns.map(v => ({ id: v.uuid, kind: "vpn", it: v, name: v.name }))
	readonly property var rows: side === "wifi" ? wifiRows : side === "blue" ? blueRows : vpnRows
	readonly property var row: rows.find(r => r.id === at[side]) ?? rows[0] ?? null
	readonly property string chosen: row?.id ?? ""
	onVpnRowsChanged: if (side === "vpn" && !vpnRows.length) side = home
	function pick(where: string, id: string) {
		if (writing && id !== writing) put();
		side = where;
		at = Object.assign({}, at, { [where]: id });
		armed = "";
	}
	function go(by: int) {
		const i = rows.findIndex(r => r.id === chosen);
		if (rows.length) pick(side, rows[Math.max(0, Math.min(rows.length - 1, i + by))].id);
	}
	// Only to a side that is there.
	function to(where: string) {
		if (where === "vpn" ? vpnRows.length : where === "blue" ? Radio.blueThere : Radio.wifiThere || wifiRows.length) {
			side = where;
			armed = "";
		}
	}

	// --- What the keys do.
	property string armed: ""
	Timer { id: disarm; interval: 3000; onTriggered: root.armed = "" }
	function enter() {
		if (!row) return;
		// One VPN at a time.
		if (row.kind === "vpn" && Radio.turning) Sounds.play("no");
		else if (row.kind === "vpn") Radio.toggleVpn(row.it);
		else if (side === "blue") Radio.call(row.it);
		else if (row.kind === "here") Radio.leave(row.it);
		else if (row.kind === "away" || Radio.trying === row.it || writing === row.id) return;
		else if (Radio.special(row.it)) more();
		else if (!row.it.known && Radio.byPassword(row.it)) write(row.id);
		else Radio.join(row.it, "");
	}
	readonly property bool forgets: forgettable(row)
	function forgettable(r: var): bool {
		return !!r && (r.kind === "paired" || r.kind === "away" || (r.kind === "here" || r.kind === "net") && r.it.known);
	}
	// A click on a row does what Enter does, a second one undoes it. A row that asks for the
	// second press takes it, but not from a double click. In the row with the password field
	// a click goes back to the field.
	signal resume()
	function click(where: string, id: string, only: bool) {
		if (writing === id) { resume(); return; }
		const asks = armed === id, again = Click.again("row " + id, asks ? Click.sure : Click.twice);
		if (again) return;
		if (asks) { forget(); return; }
		pick(where, id);
		if (!only) enter();
	}
	function giveUp() { if (side === "blue") Radio.hangUp(); else Radio.giveUp(true); }
	function forget() {
		if (!forgets) return;
		if (armed !== chosen) { armed = chosen; disarm.restart(); return; }
		armed = "";
		if (side === "blue") Radio.drop(row.it); else Radio.forget(row.it);
	}
	function flip() {
		if (side === "wifi") Radio.toggleWifi();
		else if (side === "blue") Radio.toggleBlue();
		else Radio.toggleVpn(row?.it);
	}
	function more() { Desk.close(); Radio.more(side); }
	function seek() { to("wifi"); Radio.seek(); }
	property bool copied: false
	Timer { id: settle; interval: 2000; onTriggered: root.copied = false }
	function copy() {
		const a = Radio.detail?.address;
		if (a) { Quickshell.execDetached(["wl-copy", "--", a]); copied = true; settle.restart(); }
	}

	// --- The password. It is only here and in the field, and cleared with it.
	property string writing: ""
	property bool shown: false
	property string word: ""
	signal clear()
	function write(id: string) { word = ""; shown = false; clear(); writing = id; }
	function put() { if (!writing) return; writing = ""; word = ""; shown = false; clear(); root.forceActiveFocus(); }
	function send() {
		const r = wifiRows.find(r => r.id === writing), pass = word;
		if (!r || pass.length < 8) return;
		put();
		Radio.join(r.it, pass);
	}
	Connections {
		target: Radio
		function onRefused(network) {
			if (root.live && !root.writing) { root.pick("wifi", "net:" + network.name); root.write("net:" + network.name); }
		}
	}

	keys: writing ? [["Enter", "Connect"], ["Ctrl S", shown ? "Hide it" : "Show it"], ["Esc", "Back"]] : [
		...(rows.length > 1 ? [["↑ ↓", "Choose"]] : []),
		...(
			!row || row.kind === "away" || row.kind === "vpn" && Radio.turning ? []
			: row.it === Radio.trying || row.it === Radio.calling ? [["Q", "Give up"]]
			: [[
				"Enter",
				row.kind === "vpn" ? (row.it.on ? "Turn off" : "Turn on") : row.kind === "found" ? "Pair"
					: row.it.connected ? "Disconnect" : side === "wifi" && Radio.special(row.it) ? "Open settings" : "Connect"
			]]
		),
		...(forgets ? [["Del", armed ? "Again to forget" : "Forget"]] : []),
		...(side !== "blue" && Radio.blueThere ? [["B", "Bluetooth"]] : []), ...(vpnRows.length && side !== "vpn" ? [["V", "VPN"]] : []),
		...(side !== "wifi" && Radio.wifiThere ? [["W", "Wi-Fi"]] : []),
		...(
			side === "wifi" && Radio.wifiThere ? [["O", Radio.wifiOn ? "Off" : "On"]]
			: side === "blue" && Radio.blueThere ? [["O", Radio.blueOn ? "Off" : "On"]] : []
		),
		...(side === "wifi" && Radio.detail?.address ? [["C", "Copy address"]] : [])]
	Keys.onPressed: e => {
		e.accepted = true;
		if (writing) {
			if (e.key === Qt.Key_S && e.modifiers & Qt.ControlModifier) shown = !shown;
			else if (e.key !== Qt.Key_Down && e.key !== Qt.Key_Up) e.accepted = false;
			return;
		}
		if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) { e.accepted = false; return; }
		if (along(e.key)) { go(along(e.key)); return; }
		if (e.isAutoRepeat) return;
		switch (e.key) {
		case Qt.Key_Left: case Qt.Key_H: case Qt.Key_W: to("wifi"); break;
		case Qt.Key_Right: case Qt.Key_L: case Qt.Key_B: to("blue"); break;
		case Qt.Key_V: if (side === "vpn" || vpnRows.length === 1) Radio.toggleVpn(vpnRows.length === 1 ? vpnRows[0].it : row?.it);
		to("vpn");
		break;
		case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Space: enter(); break;
		case Qt.Key_Delete: case Qt.Key_X: forget(); break;
		case Qt.Key_O: flip(); break;
		case Qt.Key_N: if (side !== "blue") to("blue"); Radio.look(!Radio.looking); break;
		case Qt.Key_C: copy(); break;
		case Qt.Key_R: seek(); break;
		case Qt.Key_Q: giveUp(); break;
		case Qt.Key_E: more(); break;
		default: e.accepted = false;
		}
	}
	Keys.onEscapePressed: e => { if (writing) put(); else if (armed) armed = ""; else e.accepted = false; }

	readonly property Rows list: side === "wifi" ? netList : side === "blue" ? blueList : vpnList
	says: ({ chosen, light: list.lit.under?.name ?? "", still: !list.lit.moving, none: noNet.there })
	Binding {
		target: Radio
		property: "picked"
		value: root.side + " " + (root.side === "blue" ? Radio.called(root.row?.it) : root.row?.it?.name ?? "")
			+ (root.writing ? " password" : root.armed ? " forget" : "")
		when: root.live
	}

	// --- The parts.
	// The Wi-Fi sign, large, its arcs lit by the strength of the signal.
	component Fan: Item {
		id: fan
		property int bars: 0
		property color colour: Theme.accent
		width: 84; height: 66
		Repeater {
			model: 3
			Draw.Shape {
				id: arc
				required property int index
				readonly property bool lit: fan.bars > index + 1
				Tint { id: glow; to: arc.lit ? fan.colour : Theme.alpha(Theme.text, 0.13) }
				anchors.fill: parent
				preferredRendererType: Draw.Shape.CurveRenderer
				Draw.ShapePath {
					fillColor: "transparent"; strokeWidth: 7; capStyle: Draw.ShapePath.RoundCap
					strokeColor: glow.value
					PathAngleArc {
						centerX: 42
						centerY: 56
						radiusX: 17 + arc.index * 15
						radiusY: 17 + arc.index * 15
						startAngle: -132
						sweepAngle: 84
					}
				}
			}
		}
		Tint { id: core; to: fan.bars > 0 ? fan.colour : Theme.alpha(Theme.text, 0.13) }
		Rectangle { x: 36; y: 50; width: 12; height: 12; radius: 6; color: core.value }
	}
	// An on/off switch.
	// A small button at the end of a row, a shade above the row's own light. `deep` is for one on red.
	component Small: Press {
		property alias symbol: sign.text
		property bool deep: false
		y: 4; width: 28; height: 28; lit: deep ? Theme.alpha(Theme.base, 0.2) : Theme.alpha(Theme.text, 0.1)
		Symbol { id: sign; anchors.centerIn: parent; size: 17; color: parent.deep ? Theme.base : Theme.soft }
	}
	component Line: Stay {
		id: line
		// The network or device itself, null once it is gone.
		readonly property var it: at < 0 ? null : item.it
		property string where: ""
		// The list it is in, which holds the highlights.
		property Rows among: null
		property string sign: item?.sign ?? ""
		readonly property string name: item?.name ?? ""
		property string note: ""
		property bool used: false
		property bool wrong: false
		property bool asks: false
		// Under way: it can be given up.
		property bool busy: false
		readonly property bool near: hover.hovered
		default property alias more: end.data
		readonly property string id_: item?.id ?? ""
		readonly property bool on: at >= 0 && root.side === where && root.chosen === id_
		readonly property bool danger: at >= 0 && root.armed === id_
		readonly property alias bed: bed
		tall: 38 + 50 * asking.value
		Spring { id: asking; to: line.asks ? 1 : 0; feel: Water.calm; epsilon: 0.004 }
		HoverHandler { id: hover }
		// It slides to its new place when the order changes.
		Item {
		id: bed
		y: line.slip; width: line.width; height: line.room
		Lies { anchors.bottomMargin: 2; of: line.among.near; on: line.near && !line.on; colour: Theme.hover }
		Lies { anchors.bottomMargin: 2; of: line.among.lit; on: line.on; name: line.id_ }
		// Red while it asks for the second press. Unlike the highlights, it does not flow between rows.
		Danger {
			anchors { fill: parent; bottomMargin: 2 }
			opacity: red.value; visible: opacity > 0
			Spring { id: red; to: line.danger ? 1 : 0; feel: Water.snap; epsilon: 0.005 }
		}
		MouseArea {
			anchors.fill: parent
			cursorShape: Qt.PointingHandCursor
			acceptedButtons: Qt.LeftButton | Qt.RightButton
			onClicked: e => root.click(line.where, line.id_, e.button === Qt.RightButton)
			onDoubleClicked: { }
		}
		Symbol {
			x: 9; height: 36
			text: line.danger ? "warning" : line.sign
			size: 20
			color: line.danger ? Theme.base : line.used ? Theme.mark : Theme.soft
		}
		Label {
			visible: line.danger; x: 40; width: parent.width - 80; height: 36; color: Theme.base; font.weight: Font.Medium
			text: "Again to forget " + line.name
		}
		Small {
			objectName: "keep " + line.name
			aloud: "Keep " + line.name
			visible: line.danger
			anchors { right: parent.right; rightMargin: 6 }
			symbol: "close"
			deep: true
			onPressed: root.armed = ""
		}
		Label {
			id: called; visible: !line.danger; x: 40; height: 36
			width: Math.min(implicitWidth, parent.width - 50 - end.width - (line.note ? Math.min(said.implicitWidth, 130) + 8 : 0))
			text: line.name
			font.weight: line.used ? Font.Medium : Font.Normal
		}
		Label {
			id: said; visible: !line.danger; x: called.x + called.width + 8; height: 36
			width: Math.max(0, Math.min(implicitWidth, parent.width - x - end.width - 14))
			text: line.note
			color: line.wrong ? Theme.red : Theme.soft
			font.pixelSize: Theme.type.small
		}
		Row {
			id: end
			visible: !line.danger; anchors { right: parent.right; rightMargin: 10 } height: 36; spacing: 6
			Small {
				objectName: "forget " + line.name
				aloud: "Forget " + line.name
				visible: (line.near || line.on) && !line.busy && !line.asks && line.at >= 0 && root.forgettable(line.item)
				symbol: "delete"
				onPressed: { root.pick(line.where, line.id_); Click.again("row " + line.id_); root.forget(); }
				area.onDoubleClicked: { }
			}
			Small {
				id: stop
				objectName: "stop " + line.name
				aloud: "Stop"
				visible: line.busy || line.asks
				symbol: "close"
				onPressed: { if (line.asks) root.put(); else { root.pick(line.where, line.id_); root.giveUp(); } }
			}
		}
		}
	}
	// A list that keeps the chosen row in sight.
	component Rows: Flickable {
		id: rows
		default property alias content: column.data
		contentHeight: column.height; clip: true; boundsBehavior: Flickable.StopAtBounds; interactive: contentHeight > height
		readonly property alias column: column
		readonly property alias over: within.hovered
		HoverHandler { id: within }
		readonly property alias near: near
		readonly property alias lit: lit
		onMovementEnded: slip.jump(contentY)
		function show(y: real, h: real) {
			slip.to = Math.max(0, Math.min(Math.max(0, column.height - height), Math.max(y + h - height, Math.min(y - 28, slip.to))));
		}
		onContentHeightChanged: if (slip.to > Math.max(0, contentHeight - height)) slip.to = Math.max(0, contentHeight - height)
		Spring { id: slip; to: 0; onValueChanged: rows.contentY = value }
		Honey { id: near; anchors.fill: parent }
		Honey { id: lit; anchors.fill: parent }
		Column { id: column; width: rows.width }
	}
	component Heading: Label {
		height: 28; x: 9
		verticalAlignment: Text.AlignBottom
		bottomPadding: 4
		color: Theme.soft
		font { pixelSize: Theme.type.small; weight: Font.Medium }
	}

	readonly property real west: 410
	readonly property real east: insideWidth - west - Theme.room.gap
	readonly property bool bare: !Radio.wifiThere && !Radio.cable && !Radio.other

	// --- The network in use.
	Card {
		id: hero
		width: root.west; height: 124; pad: 16
		readonly property bool other: Radio.other !== null && !Radio.trying
		readonly property bool wifi: other ? Radio.other.wifi : Radio.wifiThere && (Radio.network !== null || !Radio.cable)
		Fan { visible: hero.wifi; y: 12; bars: Radio.network ? Math.max(1, Said.bars(Radio.network.signalStrength)) : hero.other ? 4 : 0 }
		Item {
			visible: !hero.wifi; y: 6; width: 84; height: 78
			Rectangle {
				anchors.centerIn: parent; width: 72; height: 72; radius: 36
				color: Radio.cable || hero.other ? Theme.quiet : Theme.alpha(Theme.text, 0.08)
			}
			Symbol { anchors.centerIn: parent; text: "lan"; size: 36; color: Radio.cable || hero.other ? Theme.mark : Theme.soft }
		}
		Column {
			x: 102; anchors.verticalCenter: parent.verticalCenter; width: parent.width - x - (toggle.visible ? 56 : 0); spacing: 3
			Label { height: 16; width: parent.width; color: Theme.soft; font { pixelSize: Theme.type.small; weight: Font.Medium }
				text: Radio.network ? "Wi-Fi, " + Said.near(Radio.network.signalStrength).toLowerCase() : Radio.cable ? "Connected" : hero.other ? "Online"
					: hero.wifi ? "Wi-Fi" : "Network" }
			Title {
				width: parent.width
				size: Theme.type.title
				text: Radio.network?.name ?? (
					hero.other ? Radio.other.wifi ? "Wi-Fi" : Names.say.wired : Radio.cable && !Radio.trying ? Names.say.wired : Radio.trying ? "Connecting…" : !Radio.wifiThere ? "Not connected"
					: Radio.wifiBlocked ? "Switched off" : Radio.wifiOn ? "Not connected" : Names.say.off
				)
			}
			Label {
				width: parent.width; height: 18; color: Theme.soft
				text: root.copied ? "Address copied" : Radio.trying ? "to " + Radio.trying.name
					: hero.other ? Names.say.other
					: Radio.detail ? [Radio.detail.speed, Radio.detail.address].filter(t => t).join("   ")
					: !Radio.wifiThere ? Radio.cableThere ? "No cable is plugged in" : Names.lacks("network")
						: Radio.wifiBlocked ? "By a key or a switch on the computer itself" : Radio.wifiGoing ? Names.say.wait
						: Radio.wifiFailed ? Radio.wifiFailed
						: Radio.wifiOn ? (Radio.networks.length ? "Choose one below" : Names.say.looking) : "Use the switch, or O"
				// A click copies the address.
				Symbol {
					visible: address.enabled; x: parent.implicitWidth + 8; height: parent.height
					size: 14
					text: root.copied ? "check" : "content_copy"
					color: address.containsMouse ? Theme.text : Theme.faint
				}
				MouseArea {
					id: address
					objectName: "address"
					enabled: !!Radio.detail?.address && !Radio.trying
					visible: enabled; x: -4; y: -4
					width: Math.min(parent.width, parent.implicitWidth + 34); height: 26
					hoverEnabled: true
					cursorShape: Qt.PointingHandCursor
					onClicked: root.copy()
				}
			}
		}
		Toggle {
			id: toggle
			objectName: "Wi-Fi switch"
			aloud: "Wi-Fi"
			opacity: Radio.wifiGoing ? 0.5 : 1; visible: Radio.wifiThere
			anchors.right: parent.right; y: 0
			on: Radio.wifiOn
			onPressed: { root.to("wifi"); if (!Click.again("wifi")) Radio.toggleWifi(); }
			area.onDoubleClicked: { }
		}
	}

	// --- All the others.
	Card {
		id: nets
		y: hero.height + Theme.room.gap; width: root.west; height: root.insideHeight - y; wave: 1
		title: "Networks"; symbol: "wifi_find"; about: Radio.wifiOn && Radio.networks.length ? Radio.networks.length + " in reach" : ""
		readonly property bool on: root.side === "wifi" && (Radio.wifiThere || root.wifiRows.length > 0)
		border { width: on ? 1.5 : 1; color: on ? Theme.alpha(Theme.accent, 0.55) : edge }
		Row {
			parent: nets; anchors { right: parent.right; rightMargin: 10 } y: 7; spacing: 4
			Button {
				objectName: "look again"
				visible: Radio.wifiOn
				implicitHeight: 26
				symbol: "refresh"
				text: Radio.seeking ? Names.say.looking : ""
				key: Radio.seeking ? "" : "R"
				onPressed: root.seek()
			}
			Button {
				objectName: "all settings"
				aloud: "All settings"
				visible: Radio.wifiThere || Radio.cable !== null
				implicitHeight: 26
				symbol: "tune"
				key: "E"
				onPressed: { root.to("wifi"); root.more(); }
			}
		}
		Rows {
			id: netList
			onOverChanged: root.orderWifi()
			x: -6; width: parent.width + 12; height: parent.height + 6
			Stays { id: airs; items: root.wifiRows; live: root.live }
			Repeater {
				model: ScriptModel { values: airs.all }
				Line {
					id: net
					where: "wifi"; among: netList
					readonly property bool gone: item?.kind === "away"
					readonly property bool tried: Radio.trying !== null && Radio.trying === it
					readonly property var bad: Radio.trouble?.name === name ? Radio.trouble : null
					used: it?.connected ?? false
					note: tried ? "Connecting…" : bad ? bad.why : used ? "In use" : gone ? "Saved, not in reach" : it?.known ? "Saved"
						: it && Radio.special(it) ? "Set up in settings" : ""
					wrong: bad !== null; busy: tried
					asks: at >= 0 && root.writing === id_
					onOnChanged: if (on) netList.show(y, tall)
					onHeightChanged: if (on && asks) netList.show(y, tall)
					Symbol { visible: net.it !== null && !Radio.isOpen(net.it); height: 36; text: "lock"; size: 15; color: Theme.faint }
					Item {
						parent: net.bed; x: 40; y: 36; width: net.width - 50; height: 46; clip: true
						visible: net.asks || net.height > 40
						Field {
							id: field
							width: parent.width - go.width - eye.width - 12; height: 38
							secret: !root.shown; hint: "Password"; symbol: "key"; wrong: net.bad !== null && !text
							input.maximumLength: 63
							input.inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
							onTextChanged: if (net.asks) root.word = text
							onDone: root.send()
							Component.onCompleted: input.Keys.forwardTo = [root]
							Connections {
								target: root
								function onClear() { field.text = ""; }
								function onResume() { if (net.asks) field.input.forceActiveFocus(); }
							}
						}
						// After a press the typing goes on.
						Press {
							id: eye
							objectName: "show it"
							aloud: root.shown ? "Hide the password" : "Show the password"
							x: parent.width - go.width - width - 6; width: 34; height: 38
							radius: Theme.round.inner
							onPressed: { root.shown = !root.shown; field.input.forceActiveFocus(); }
							Symbol {
								anchors.centerIn: parent
								text: root.shown ? "visibility_off" : "visibility"
								size: 19
								color: Theme.soft
							}
						}
						Button {
							id: go; anchors.right: parent.right; height: 38
							text: root.word.length < 8 ? "8 or more" : "Connect"
							primary: root.word.length >= 8
							enabled: root.word.length >= 8
							onPressed: root.send()
						}
					}
					onAsksChanged: if (asks) field.input.forceActiveFocus()
				}
			}
		}
		Nothing {
			id: noNet
			anchors.centerIn: parent; there: !root.wifiRows.length && (!Radio.wifiOn || Radio.heard); room: root.west - 60
			absent: !Radio.wifiThere; symbol: Radio.wifiOn ? "wifi_find" : "wifi_off"
			title: !Radio.wifiThere ? Names.lacks("Wi-Fi") : Radio.wifiOn ? Names.say.none : "Wi-Fi is off"
			text: !Radio.wifiThere ? Radio.other ? "You are online: another program than NetworkManager looks after it."
				: Radio.cable ? "You are connected by cable."
				: Radio.cableThere ? "A cable needs nothing set up: plug it in and it works." : "A small USB adapter would add it."
				: Radio.wifiBlocked ? "A key or a switch on the computer itself turns it on."
				: Radio.wifiOn ? "Networks in reach appear here as they are found." : "Use the switch above, or O."
		}
	}

	// --- Bluetooth.
	readonly property real vpnRoom: vpnRows.length ? 38 + Math.min(3, vpnRows.length) * 38 + 10 : 0
	// The two cards share the height: what one gives up the other takes.
	Extent { id: share; to: root.vpnRoom; enabled: root.live }
	readonly property real vpnHigh: Math.max(0, share.value)
	readonly property real vpnSeen: Math.min(1, vpnHigh / 86)
	Card {
		id: blue
		x: root.west + Theme.room.gap; width: root.east; height: root.insideHeight - root.vpnHigh - root.vpnSeen * Theme.room.gap; wave: 1
		title: "Bluetooth"; symbol: "bluetooth"
		readonly property bool on: root.side === "blue" && Radio.blueThere
		border { width: on ? 1.5 : 1; color: on ? Theme.alpha(Theme.accent, 0.55) : edge }
		Toggle {
			objectName: "Bluetooth switch"
			aloud: "Bluetooth"
			parent: blue
			visible: Radio.blueThere; opacity: Radio.blueGoing ? 0.5 : 1; x: blue.width - width - 12
			y: 8
			on: Radio.blueOn
			onPressed: { root.to("blue"); if (!Click.again("blue")) Radio.toggleBlue(); }
			area.onDoubleClicked: { }
		}
		Rows {
			id: blueList
			onOverChanged: root.orderBlue()
			Spring { id: blueSeen; to: Radio.blueOn ? 1 : 0; feel: Water.still; epsilon: 0.004 }
			visible: opacity > 0; opacity: blueSeen.value; enabled: Radio.blueOn
			x: -6; width: parent.width + 12; height: parent.height - 38
			component Device: Line {
				id: device
				where: "blue"; among: blueList
				readonly property bool called: Radio.calling !== null && Radio.calling === it
				readonly property real battery: it?.batteryAvailable ? it.battery : -1
				used: it?.connected ?? false
				note: called ? (Radio.pairing ? "Pairing…" : "Connecting…") : ""; busy: called
				onOnChanged: if (on) blueList.show(y, tall)
				Label {
					visible: device.battery >= 0; height: 36
					text: Math.round(device.battery * 100) + "%"
					font { pixelSize: Theme.type.small; features: ({ tnum: 1 }) }
					color: device.battery <= 0.15 ? Theme.red : Theme.soft
				}
				Symbol {
					visible: device.battery >= 0; height: 36
					size: 16
					rotation: 90
					text: device.battery <= 0.15 ? "battery_1_bar" : device.battery < 0.5 ? "battery_3_bar"
						: device.battery < 0.85 ? "battery_5_bar" : "battery_full"
					color: device.battery <= 0.15 ? Theme.red : Theme.soft
				}
				Symbol { visible: device.used && device.battery < 0; height: 36; size: 17; text: "check"; color: Theme.mark }
			}
			Stays { id: pairs; items: root.blueRows.filter(r => r.kind === "paired"); live: root.live }
			Stays { id: finds; items: root.blueRows.filter(r => r.kind === "found"); live: root.live }
			Repeater { model: ScriptModel { values: pairs.all } Device { } }
			Heading {
				Spring { id: seeks; to: Radio.looking ? 1 : 0; feel: Water.calm; epsilon: 0.004 }
				height: 28 * Math.max(0, seeks.value); clip: height < 28; visible: height > 0; opacity: Math.max(0, seeks.value * 1.6 - 0.6)
				text: Radio.found.length ? "New, close by" : Names.say.looking
			}
			Repeater { model: ScriptModel { values: finds.all } Device { } }
		}
		Nothing {
			anchors { centerIn: parent; verticalCenterOffset: -14 }
			there: !Radio.blueOn || !root.blueRows.length && !Radio.looking; room: root.east - 40
			absent: !Radio.blueThere; symbol: Radio.blueOn ? "bluetooth_searching" : "bluetooth_disabled"
			title: !Radio.blueThere ? Names.lacks("Bluetooth") : Radio.blueOn ? Names.say.none : "Bluetooth is off"
			text: !Radio.blueThere ? "A small USB adapter would add it."
				: Radio.blueBlocked ? "A key or a switch on the computer itself turns it on."
				: Radio.blueOn ? "“Find new” looks for devices that are ready to pair." : Radio.blueGoing ? Names.say.wait
				: Radio.blueFailed ? Radio.blueFailed : "Use the switch above, or B and then O."
		}
		// What went wrong, or what to do while it looks for devices.
		Label {
			readonly property var bad: Radio.trouble && root.blueRows.some(r => Radio.called(r.it) === Radio.trouble.name) ? Radio.trouble
				: null
			visible: Radio.blueOn; anchors.bottom: parent.bottom
			width: parent.width - (seek.visible ? seek.width + 8 : 0); height: Math.max(30, implicitHeight)
			wrapMode: Text.Wrap
			maximumLineCount: 2
			font.pixelSize: Theme.type.small; color: bad ? Theme.red : Theme.soft
			text: bad ? bad.name + ": " + bad.why : Radio.looking ? "Make the other device ready to pair" : ""
		}
		Button {
			id: seek; visible: Radio.blueOn
			anchors { bottom: parent.bottom; right: parent.right }
			height: 30
			text: Radio.looking ? "Stop" : "Find new"
			key: "N"
			onPressed: { root.to("blue"); Radio.look(!Radio.looking); }
		}
	}

	// --- VPNs, where there are any.
	Card {
		id: vpn
		visible: root.vpnHigh > 0; opacity: root.vpnSeen; clip: share.moving
		x: blue.x; y: root.insideHeight - height; width: root.east; height: root.vpnHigh; wave: 2
		title: "VPN"; symbol: "vpn_key"
		border { width: root.side === "vpn" ? 1.5 : 1; color: root.side === "vpn" ? Theme.alpha(Theme.accent, 0.55) : edge }
		Rows {
			id: vpnList
			x: -6; width: parent.width + 12; height: parent.height + 4
			Stays { id: tunnels; items: root.vpnRows; live: root.live }
			Repeater {
				model: ScriptModel { values: tunnels.all }
				Line {
					id: tunnel
					where: "vpn"; among: vpnList
					readonly property var bad: Radio.trouble?.name === name ? Radio.trouble : null
					sign: used ? "shield_lock" : "shield"; used: it?.on ?? false
					note: Radio.turning === id_ ? Names.say.wait : bad ? bad.why : ""; wrong: bad !== null
					onOnChanged: if (on) vpnList.show(y, tall)
					Label {
						height: 36
						text: tunnel.used ? "On" : Names.say.off
						font.pixelSize: Theme.type.small
						color: tunnel.used ? Theme.text : Theme.soft
					}
				}
			}
		}
	}
}
