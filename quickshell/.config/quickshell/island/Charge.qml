pragma Singleton

import Quickshell
import Quickshell.Io
import Quickshell.Services.UPower
import QtQuick
import "charge.mjs" as Sums

// The battery of a laptop, as UPower tells it: what is in it, what it does, and a notice at 10, 5 and 3 % (charge.mjs).
Singleton {
	id: root
	readonly property var device: UPower.displayDevice
	readonly property var now: Sums.read(device?.isLaptopBattery, device?.percentage, device?.state, UPower.onBattery)
	// In seconds, 0 when it is not known.
	readonly property real left: now.how === "falling" ? device?.timeToEmpty ?? 0 : now.how === "charging" ? device?.timeToFull ?? 0 : 0
	readonly property string words: Sums.words(now, left)

	// Whether it runs on battery, for what is costly to change over: said only once the plug has been still for a moment.
	property bool unplugged: UPower.onBattery
	Component.onCompleted: { unplugged = UPower.onBattery; begun.start(); }
	Connections { target: UPower; function onOnBatteryChanged() { still.restart(); } }
	Timer { id: still; interval: root.ready ? 3000 : 0; onTriggered: root.unplugged = UPower.onBattery }

	// --- The notices. The first look waits until UPower has told everything.
	property bool ready: false
	Timer { id: begun; interval: 3000; onTriggered: { root.ready = true; root.look(); } }
	onNowChanged: if (ready) Qt.callLater(look)
	// The step warned of last, for as long as this session lasts: a new island does not say it again.
	property int told: 0
	FileView {
		id: kept
		path: Quickshell.env("XDG_RUNTIME_DIR") + "/island/battery"
		blockLoading: true
		printErrors: false
		Component.onCompleted: root.told = Number(text()) || 0
	}
	Component { id: tell; Tell { } }
	// For tests/check/w-machine.
	property int warned: 0
	IpcHandler {
		target: "battery"
		function state(): string {
			const there = Notices.kept.filter(n => n.appName === "Battery").map(n => n.summary).join(", ");
			return JSON.stringify({ words: root.words, warned: root.warned, there: there, unplugged: root.unplugged, told: root.told });
		}
	}
	function look() {
		// A desktop shown live inside another leaves this to the outer one.
		if (Desk.live) return;
		const next = Sums.warn(told, now);
		// Plugged in, or a later one comes: what the last one said is no longer so.
		if (next.now || now.charging) for (const n of Notices.kept.filter(n => n.appName === "Battery")) n.dismiss();
		if (next.told !== told) { told = next.told; kept.setText(told + "\n"); }
		if (next.now) warned++;
		if (next.now) tell.createObject(root, Object.assign({ app: "Battery", urgent: true }, Sums.notice(told, now, left)));
	}
}
