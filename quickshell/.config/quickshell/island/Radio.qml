pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Bluetooth
import Quickshell.Networking
import "radio.mjs" as Said
import "names.mjs" as Names

// Wi-Fi, the cable, VPNs and Bluetooth, for stream/Links.qml and for whatever only needs a
// switch and a word:
//
//   Radio.wifiThere  .wifiOn  .toggleWifi()  .wifiSaid   "Harbour", "Off", "Connected by cable", "Not connected"
//   Radio.blueThere  .blueOn  .toggleBlue()  .blueSaid   .blueBrief ("Headphones and 1 more")
//
// nmcli runs and networks are scanned for only while a widget watches: Radio.watch(true).
// A password goes from the field to NetworkManager over the bus, and nowhere else.
Singleton {
	id: root
	property int watchers: 0
	function watch(on: bool) { watchers = Math.max(0, watchers + (on ? 1 : -1)); }
	readonly property bool wanted: watchers > 0
	property bool watched: false
	onWantedChanged: if (!wanted) { if (answering && !calling?.paired && !calling?.bonded) hangUp(); watched = false; looked = false; look(false); trouble = null; }
	// Starts only after 450 ms, not for a widget that is just scrolled past.
	Timer { interval: 450; running: root.wanted && !root.watched; onTriggered: root.watched = true }
	onWatchedChanged: if (watched) ask()
	// Once, for a widget that may soon be seen. Networks are not scanned for then.
	function foresee() { if (!watched) ask(); }

	// What went wrong last: { name, why }. The next action clears it.
	property var trouble: null
	function wrong(name: string, why: string) { trouble = { name: name, why: why }; }

	// --- Wi-Fi and the cable.
	readonly property var card: Networking.devices.values.find(d => d.type === DeviceType.Wifi) ?? null
	readonly property var cable: Networking.devices.values.find(d => d.type === DeviceType.Wired && d.connected) ?? null
	// There is a socket for a cable, plugged in or not.
	readonly property bool cableThere: Networking.devices.values.some(d => d.type === DeviceType.Wired)
	readonly property bool wifiThere: card !== null
	// Online without NetworkManager, which knows only its own connections: systemd-networkd, iwd or a script made this
	// one. { name, wifi } from the kernel, or null. Read as the island starts, after each change, with the minute while
	// NetworkManager has nothing (Activities.qml), and as a widget looks.
	readonly property bool theirs: Networking.devices.values.some(d => d.connected)
	readonly property var other: theirs ? null : way
	property var way: null
	onTheirsChanged: { way = null; if (!theirs) ways.restart(); }
	function seekWay() { if (!theirs) { four.reload(); six.reload(); } }
	Timer { id: ways; interval: 1000; running: true; onTriggered: root.seekWay() }
	// ISLAND_ROUTES is another folder, for tests.
	readonly property string routes: Quickshell.env("ISLAND_ROUTES") || "/proc/net"
	function routed() {
		const now = Said.route(four.text(), six.text());
		if (JSON.stringify(now) !== JSON.stringify(way)) way = now;
	}
	FileView { id: four; path: root.routes + "/route"; printErrors: false; onLoaded: root.routed() }
	FileView { id: six; path: root.routes + "/ipv6_route"; printErrors: false; onLoaded: root.routed() }
	readonly property bool wifiOn: wifiThere && Networking.wifiEnabled
	// Switched off by a key or a switch on the machine itself.
	readonly property bool wifiBlocked: wifiThere && !Networking.wifiHardwareEnabled
	// What was asked for last, "on" or "off", until Wi-Fi has switched. If that changes in the
	// meantime, the new wish is sent once the first one is done.
	property string wifiWish: ""
	readonly property bool wifiGoing: wifiWish !== ""
	property string wifiFailed: ""
	function toggleWifi() {
		trouble = null; wifiFailed = "";
		if (!wifiThere || wifiBlocked) return;
		wifiWish = (wifiGoing ? wifiWish === "on" : wifiOn) ? "off" : "on";
		// Before the next line, which may take effect at once.
		wifiLate.restart();
		Networking.wifiEnabled = wifiWish === "on";
	}
	onWifiOnChanged: {
		looked = false;
		// It may have come late, after the message that it did not.
		wifiFailed = "";
		if (!wifiGoing) return;
		if (wifiOn === (wifiWish === "on")) { wifiWish = ""; wifiLate.stop(); }
		else Networking.wifiEnabled = wifiWish === "on";
	}
	Timer {
		id: wifiLate
		interval: 8000
		onTriggered: { root.wifiFailed = root.wifiWish === "on" ? "It did not turn on" : "It did not turn off"; root.wifiWish = ""; }
	}
	readonly property var network: card?.networks.values.find(n => n.connected) ?? null
	readonly property string wifiSaid: wifiFailed ? wifiFailed : !wifiThere ? Names.say.absent : wifiBlocked ? Names.say.blocked
		: !wifiOn ? Names.say.off
		: network?.name ?? (trying ? "Connecting to " + trying.name : cable ? "Connected by cable" : other ? other.wifi ? "Online" : "Online by cable" : "Not connected")
	readonly property var all: wifiOn ? card.networks.values : []
	// The one in use, then the known ones, then the rest, each by signal. By bars and not by
	// the exact strength, or they would change places all the time.
	readonly property var networks: all.filter(n => n.connected || n.signalStrength > 0)
		.map(n => ({ n: n, rank: (n.connected ? 100 : n.known ? 10 : 0) + Said.bars(n.signalStrength), name: n.name }))
		.sort((a, b) => b.rank - a.rank || a.name.localeCompare(b.name)).map(o => o.n)
	// Saved networks, as { uuid, name, known }, which only nmcli knows. `away` are those out of reach.
	property var saved: []
	readonly property var away: !wifiOn || !heard ? [] : Said.away(saved, ssids, networks.map(n => n.name))
	// The network's own name for each of them, by uuid. Asked for all at once, and only when the list has changed.
	property var ssids: ({})
	// Without the scanner there is at most the network in use. Until the others have come, or have had their time to,
	// nobody can say that there are none, or that a saved one is out of reach.
	property bool looked: false
	readonly property bool heard: looked || networks.some(n => !n.connected)
	Timer { interval: 3000; running: root.watched && root.wifiOn && !root.looked; onTriggered: root.looked = true }
	Binding {
		target: root.card
		property: "scannerEnabled"
		value: root.watched && root.wifiOn
		when: root.card !== null
		restoreMode: Binding.RestoreNone
	}
	// NetworkManager scans every ten seconds by itself. This scans now.
	property bool seeking: false
	function seek() { if (!wifiOn || seeking) return; seeking = true; seeker.running = true; sought.restart(); }
	Process { id: seeker; command: ["nmcli", "device", "wifi", "rescan"] }
	Timer { id: sought; interval: 2500; onTriggered: root.seeking = false }

	function isOpen(n: var): bool { return n.security === WifiSecurityType.Open || n.security === WifiSecurityType.Owe; }
	function byPassword(n: var): bool {
		return n.security === WifiSecurityType.WpaPsk || n.security === WifiSecurityType.Wpa2Psk || n.security === WifiSecurityType.Sae;
	}
	// Company and school networks, with a user name and a certificate: those are for nmtui.
	function special(n: var): bool { return !n.known && !isOpen(n) && !byPassword(n); }
	property var trying: null
	property bool fresh: false
	signal refused(var network)
	// `password` is empty for an open or a known network.
	function join(n: var, password: string) {
		trouble = null;
		if (!n || n.connected || special(n)) return;
		if (trying && trying !== n) giveUp(false);
		if (network) former = network;
		fresh = !n.known; trying = n;
		if (password) n.connectWithPsk(password); else n.connect();
		patience.restart();
	}
	// Stops connecting, and goes back to the network before, if it is still there.
	property var former: null
	function giveUp(back: bool) {
		const n = trying, was = fresh, to = back && former !== n && networks.includes(former) ? former : null;
		if (!n) return;
		trying = null; patience.stop();
		if (to) to.connect(); else if (back) card?.disconnect();
		if (was) n.forget();
	}
	function failed(why: string, password: bool) {
		const n = trying, was = fresh;
		if (!n) return;
		trying = null; patience.stop();
		wrong(n.name, why);
		// NetworkManager would keep it, though it never worked.
		if (was) n.forget();
		if (password) refused(n);
	}
	Connections {
		target: root.trying
		function onConnectedChanged() { if (root.trying?.connected) { root.trying = null; patience.stop(); } }
		function onConnectionFailed(reason) {
			if (reason === ConnectionFailReason.WifiNetworkLost) root.failed("It went out of reach", false);
			else if (root.byPassword(root.trying)) root.failed("That password did not work", true);
			else root.failed("It refused the connection", false);
		}
	}
	Timer { id: patience; interval: 45000; onTriggered: root.failed("It did not answer", false) }
	function leave(n: var) { trouble = null; if (n?.connected) n.disconnect(); }
	function forget(n: var) {
		trouble = null;
		if (trying === n) { trying = null; patience.stop(); }
		if (n?.uuid) { remover.command = ["nmcli", "connection", "delete", "uuid", n.uuid]; remover.running = true; } else n?.forget();
		soon.restart();
	}
	Process { id: remover; onExited: root.ask() }

	// --- What only nmcli knows: speed, address, VPNs. Asked while a widget watches, after each
	// change and every ten seconds.
	property var details: ({})
	readonly property var detail: details[(network ? card : cable)?.name ?? ""] ?? null
	property var vpns: []
	property string turning: ""
	readonly property string link: (network?.name ?? "") + "|" + (cable?.name ?? "") + "|" + wifiOn
	onLinkChanged: if (watched) soon.restart()
	Timer { id: soon; interval: 350; onTriggered: root.ask() }
	Timer { interval: 10000; repeat: true; running: root.watched; onTriggered: root.ask() }
	function ask() { seekWay(); if (Networking.backend !== NetworkBackendType.NetworkManager) return; devices.running = true; list.running = true; }
	Process {
		id: devices
		environment: ({ LC_ALL: "C.UTF-8" })
		command: ["nmcli", "-t", "-f", "GENERAL.DEVICE,GENERAL.TYPE,CAPABILITIES.SPEED,IP4.ADDRESS,IP4.GATEWAY", "device", "show"]
		stdout: StdioCollector { onStreamFinished: if (text) root.details = Said.devices(text) }
	}
	Process {
		id: list
		environment: ({ LC_ALL: "C.UTF-8" })
		command: ["nmcli", "-t", "-f", "UUID,TYPE,ACTIVE,NAME", "connection", "show"]
		stdout: StdioCollector { onStreamFinished: { root.heed(Said.saved(text)); if (!turner.running) root.vpns = Said.vpns(text); } }
	}
	function heed(now: var) {
		if (JSON.stringify(now) === JSON.stringify(saved)) return;
		if (naming.running) { naming.stale = true; return; }
		if (!now.length) { saved = now; return; }
		naming.those = now;
		naming.command = ["nmcli", "-t", "-f", "connection.uuid,802-11-wireless.ssid", "connection", "show", ...[].concat(...now.map(s => ["uuid", s.uuid]))];
		naming.running = true;
	}
	Process {
		id: naming
		property bool stale: false
		property var those: []
		environment: ({ LC_ALL: "C.UTF-8" })
		stdout: StdioCollector { onStreamFinished: { root.ssids = Said.ssids(text); root.saved = naming.those; } }
		onExited: if (stale) { stale = false; root.ask(); }
	}
	function toggleVpn(v: var) {
		if (!v || turner.running) return;
		trouble = null; turning = v.uuid;
		turner.name = v.name; turner.on = !v.on;
		turner.command = ["nmcli", "--wait", "30", "connection", v.on ? "down" : "up", "uuid", v.uuid];
		turner.running = true;
	}
	Process {
		id: turner
		property string name: ""
		property bool on: false
		environment: ({ LC_ALL: "C.UTF-8" })
		stderr: StdioCollector { id: complaint }
		onExited: code => {
			if (code)
				root.wrong(
					name,
					!on ? "It could not be turned off"
						: /secret|password/i.test(complaint.text) ? "Its password is not saved: E opens the settings"
						: "It could not be turned on"
				);
			root.turning = ""; root.ask();
		}
	}

	// --- Bluetooth.
	// Quickshell looks for BlueZ only once, when `Bluetooth` is first read. Read too early, there
	// is no Bluetooth until the island restarts. So nothing reads it before BlueZ is on the bus,
	// and everything else asks here. We look for BlueZ in the first minute, as both start
	// together, and after that while a widget looks: an adapter plugged in later starts it.
	property bool bluez: false
	property int early: 20
	property bool glanced: false
	function glance(on: bool) { glanced = on; }
	Timer {
		interval: 3000
		repeat: true
		triggeredOnStart: true
		running: !root.bluez && (root.early > 0 || root.wanted || root.glanced)
		onTriggered: { if (root.early > 0) root.early--; finder.running = true; }
	}
	Process {
		id: finder
		command: [
			"busctl", "--system", "call", "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner", "s",
			"org.bluez"
		]
		stdout: StdioCollector { onStreamFinished: if (text.trim() === "b true") root.bluez = true }
	}
	readonly property var blues: bluez ? Bluetooth.devices.values : []
	// A Bluetooth device is connected.
	readonly property bool blueUsed: blues.some(d => d.connected)
	readonly property var radio: bluez ? Bluetooth.defaultAdapter : null
	readonly property bool blueThere: radio !== null
	readonly property bool blueOn: radio?.enabled ?? false
	readonly property bool blueBlocked: radio?.state === BluetoothAdapterState.Blocked
	// Turning on or off. It takes no other order until it is done.
	readonly property bool blueBusy: radio?.state === BluetoothAdapterState.Enabling || radio?.state === BluetoothAdapterState.Disabling
	// As with Wi-Fi: what was asked for last, until it is done.
	property string blueWish: ""
	property string blueSent: ""
	property string blueFailed: ""
	readonly property bool blueGoing: blueBusy || blueWish !== ""
	function toggleBlue() {
		trouble = null; blueFailed = "";
		if (!blueThere || blueBlocked) return;
		const on = blueWish ? blueWish === "on" : blueBusy ? radio.state === BluetoothAdapterState.Enabling : blueOn;
		look(false);
		blueWish = on ? "off" : "on"; blueSent = "";
		turnBlue();
	}
	function turnBlue() {
		blueRest.stop();
		if (!blueWish || blueBusy) return;
		if (blueOn === (blueWish === "on")) { blueWish = ""; return; }
		blueSent = blueWish;
		blueLate.restart();
		radio.enabled = blueWish === "on";
	}
	onBlueOnChanged: { blueFailed = ""; blueRest.restart(); }
	onBlueBusyChanged: blueRest.restart()
	// State and switch change one after the other, so wait for both.
	Timer {
		id: blueRest
		interval: 200
		onTriggered: {
			if (root.blueSent && root.blueSent === root.blueWish && !root.blueBusy && root.blueOn !== (root.blueWish === "on"))
				root.blueStuck();
			else root.turnBlue();
		}
	}
	Timer { id: blueLate; interval: 10000; onTriggered: if (root.blueWish) root.blueStuck() }
	function blueStuck() { blueFailed = blueWish === "on" ? "It did not turn on" : "It did not turn off"; blueWish = ""; }
	// By name, or by kind for one without a name: names.mjs.
	readonly property var names: Names.devices(blues.map(d => ({ name: d.name, icon: d.icon, address: d.address })))
	function called(d: var): string { return d ? names[d.address] ?? d.name ?? "" : ""; }
	// One that is being paired is connected before it is paired, and stays where it is until then.
	readonly property var paired: !blueOn ? [] : blues.filter(d => d.paired || d.bonded || d.connected && !(answering && d === calling))
		.map(d => ({ d: d, on: d.connected, name: called(d) })).sort((a, b) => b.on - a.on || a.name.localeCompare(b.name)).map(o => o.d)
	readonly property var found: !blueOn || !looking ? []
		: blues.filter(d => !d.paired && !d.bonded && (!d.connected || answering && d === calling) && (!Names.nameless(d.name, d.address) || Names.kind(d.icon)))
		.map(d => ({ d: d, name: called(d) })).sort((a, b) => a.name.localeCompare(b.name)).map(o => o.d)
	readonly property string blueSaid: blueFailed ? blueFailed : !blueThere ? Names.say.absent : blueBlocked ? Names.say.blocked
		: !blueOn ? Names.say.off : paired.filter(d => d.connected).map(called).join(", ") || "Nothing connected"
	// The short form.
	readonly property string blueBrief: blueThere && blueOn && !blueFailed && !blueBlocked
		? Names.brief(paired.filter(d => d.connected).map(d => ({ name: called(d), icon: d.icon }))) || blueSaid
		: blueSaid
	// New devices are searched for only on request, and for a minute and a half: it slows down
	// the ones that are connected.
	property bool looking: false
	function look(on: bool) {
		on = on && blueOn;
		if (looking === on) return;
		looking = on;
		if (radio) radio.discovering = on;
		if (on) enough.restart(); else enough.stop();
	}
	Timer { id: enough; interval: 90000; onTriggered: root.look(false) }

	// The device being connected or paired, until that is done or has failed. `callee` is its name, which is still there
	// when the device is not.
	property var calling: null
	property string callee: ""
	property bool pairing: false
	function call(d: var) {
		trouble = null;
		if (!d || calling) return;
		if (d.connected) { d.disconnect(); return; }
		callee = called(d); address = d.address; pairing = !(d.paired || d.bonded); wantsCode = false; sent = false;
		newly.stop(); lately = null; calling = d;
		if (pairing) { meeting.restart(); overdue.restart(); } else d.connect();
	}
	function done() { callee = ""; calling = null; pairing = false; settle.stop(); meeting.stop(); overdue.stop(); }
	// The widget has room for a few words, and only beside a device that is still there. The rest is for a notice.
	function lost(why: string, more: string) {
		const name = callee, how = pairing ? "pair" : "connect";
		done(); wrong(name, why);
		if (more) tell.createObject(root, { app: "Connections", title: name + " did not " + how, body: more });
	}
	Component { id: tell; Tell { } }
	// BlueZ accepts "Disconnect" while it is still connecting. Quickshell does not send it then,
	// so busctl does.
	function hangUp() {
		const d = calling, was = pairing, began = sent;
		if (!callee) return;
		done();
		if (!d) return;
		if (!was) Quickshell.execDetached(["busctl", "--system", "call", "org.bluez", d.dbusPath, "org.bluez.Device1", "Disconnect"]);
		else if (began) { if (d.paired || d.bonded) d.forget(); else d.cancelPair(); }
	}
	function drop(d: var) { trouble = null; if (d && lately === d) newly.stop(); if (calling === d) done(); d?.forget(); }

	// BlueZ pairs only while a program answers its questions, and without one it drops the device again. So bluetoothctl
	// answers, from before the pairing until its end. BlueZ takes the device that was chosen here without a question. For
	// any other bluetoothctl would ask on its stdin, where nobody ever says yes. That is a pipe: when the island ends, however
	// that happens, bluetoothctl reads its end and leaves too.
	readonly property bool answering: callee !== "" && pairing
	property string address: ""
	property bool sent: false
	property bool wantsCode: false
	Process {
		id: agent
		running: root.answering
		command: ["bluetoothctl", "--agent", "NoInputNoOutput"]
		environment: ({ LC_ALL: "C.UTF-8" })
		stdinEnabled: true
		stdout: SplitParser {
			splitMarker: ""
			onRead: said => {
				const what = Said.agent(said);
				if (what === "ready") root.meet();
				else if (what === "code" && root.answering && !root.wantsCode) { root.wantsCode = true; root.calling?.cancelPair(); stuck.restart(); }
			}
		}
	}
	function meet() {
		if (!answering || sent || !calling) return;
		sent = true; meeting.stop();
		calling.pair();
	}
	// Another program may answer already, as blueman does, so it is tried without bluetoothctl's word too.
	Timer { id: meeting; interval: 2000; onTriggered: root.meet() }
	Timer { id: stuck; interval: 1500; onTriggered: if (root.answering) root.unpaired() }
	Timer { id: overdue; interval: 40000; onTriggered: if (root.answering) { const d = root.calling; root.unanswered(); d?.cancelPair(); } }
	function unpaired() {
		const hand = Said.byHand(address);
		if (wantsCode) lost("It needs a code: see the notice", "It needs a code: " + hand);
		else lost("It did not pair. Is it in pairing mode?", "If it has a code, " + hand);
	}
	function unanswered() {
		const why = "It did not answer. Is it on, and near?";
		lost(why, pairing ? why : "");
	}

	// A device can go away altogether, and then there is nothing left that would say so.
	onBluesChanged: Qt.callLater(missed)
	onCallingChanged: Qt.callLater(missed)
	function missed() {
		if (newly.running && !blues.includes(lately)) root.slipped();
		if (callee && !(calling && blues.includes(calling))) lost("It went away", "It went away before that was done. Is it on, and near?");
	}
	Connections {
		target: root.calling
		function onConnectedChanged() {
			if (root.pairing) { if (!root.calling?.pairing) settle.restart(); }
			else if (root.calling?.connected) root.done();
		}
		function onPairingChanged() { if (root.pairing && !root.calling?.pairing) settle.restart(); }
		function onStateChanged() { if (!root.pairing && root.calling?.state === BluetoothDeviceState.Disconnected) settle.restart(); }
	}
	// The end of pairing and the new state arrive one after the other, in either order.
	Timer {
		id: settle; interval: 250
		onTriggered: {
			const d = root.calling;
			if (!d || root.pairing && (!root.sent || d.pairing)) return;
			if (!root.pairing) { if (d.connected) root.done(); else root.unanswered(); return; }
			if (!d.paired && !d.bonded) { root.unpaired(); return; }
			root.lately = d; root.latelyName = root.callee; newly.restart();
			root.pairing = false; d.trusted = true;
			if (d.connected) root.done(); else d.connect();
		}
	}
	// One that was only just paired and is not any more. A minute later that is no news of the pairing.
	property var lately: null
	property string latelyName: ""
	Timer { id: newly; interval: 15000; onTriggered: root.lately = null }
	Connections { target: root.lately; function onPairedChanged() { if (!root.lately?.paired && !root.lately?.bonded) root.slipped(); } }
	function slipped() {
		if (!newly.running) return;
		newly.stop(); lately = null;
		if (callee === latelyName) done();
		const why = "It paired, and then let go again. Try it once more.";
		wrong(latelyName, why);
		tell.createObject(root, { app: "Connections", title: latelyName + " is not paired any more", body: why });
	}

	// The other settings, in a terminal.
	function more(what: string) {
		Desk.start([Desk.home + "/scripts/terminal.sh", "--gtk-single-instance=false", "-e", what === "blue" ? "bluetoothctl" : "nmtui"]);
	}

	// What Links.qml has chosen, and what it asks. Only for state() below.
	property string picked: ""

	// For the check: qs ipc -c island call radio state
	IpcHandler {
		target: "radio"
		function state(): string {
			return JSON.stringify({
				watched: root.watched, picked: root.picked, wifiOn: root.wifiOn, wifi: root.wifiSaid,
				other: root.other?.name ?? "", networks: root.networks.map(n => n.name), away: root.away.map(n => n.name), trying: root.trying?.name ?? "",
				trouble: root.trouble,
				detail: root.detail, vpns: root.vpns.map(v => v.name + (v.on ? ":on" : "")), scanning: root.card?.scannerEnabled ?? false,
				blueThere: root.blueThere, blueOn: root.blueOn, blueBusy: root.blueBusy, blue: root.blueSaid,
				paired: root.paired.map(root.called), found: root.found.map(root.called), looking: root.looking,
				calling: root.called(root.calling), wifiGoing: root.wifiGoing, blueGoing: root.blueGoing, seeking: root.seeking });
		}
	}
}
