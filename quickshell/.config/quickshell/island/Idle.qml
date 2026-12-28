pragma Singleton

import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.UPower
import QtQuick
import qs.control

// What happens when nobody touches the machine: the screens go dark, then it
// locks, sooner on battery than on the charger. Once it is locked the screens go
// dark after a minute. A video or a game can hold this off, and so can the
// "awake" switch, until it is turned off again.
//
//   Idle.awake             whether the switch is on
//   Idle.keep("on")        or "off"; "" toggles it
//   qs ipc -c island call idle awake toggle        the same for a script
//
// In minutes, in ~/.local/state/island.json, for example:
//   "idle": { "charger": { "dark": 10, "lock": 15 }, "battery": { "dark": 3, "lock": 5 } }
// 0 is never. How long the screens stay lit once it is locked is in seconds, and is set with
// the lock's own times (DoorTalk.qml): "lock": { "off": 60 }
Singleton {
	id: root

	readonly property var plan: {
		const mine = Memory.data.idle?.[UPower.onBattery ? "battery" : "charger"] ?? {};
		const usual = UPower.onBattery ? { dark: 3, lock: 5 } : { dark: 10, lock: 15 };
		return { dark: mine.dark ?? usual.dark, lock: mine.lock ?? usual.lock };
	}
	readonly property int off: {
		const s = Number(Memory.data.lock?.off ?? 60);
		return Number.isFinite(s) && s > 0 ? Math.max(1, Math.round(s)) : 0;
	}
	// The lock writes "locked" here once the screens really are.
	property bool locked: false
	// The windows are fading out before the lock (set by Opening.qml).
	property bool dusk: false
	readonly property bool away: dusk || locked
	// True while the screens have been powered off by the idle timer.
	property bool dark: false
	readonly property string run: Quickshell.env("XDG_RUNTIME_DIR") + "/island"

	// Keep awake. Saved for this session only: it survives a restart of the island and a
	// change of desktop, but a machine that never locks because of a switch from last week
	// would be an open door. When you lock by hand, the screens still go dark.
	property bool awake: false
	function keep(word: string) {
		const on = word === "on" || word !== "off" && !awake;
		if (on === awake) return;
		awake = on;
		if (on && dark && !locked) power(true);
		kept.setText(on ? "on\n" : "");
	}
	FileView {
		id: kept
		path: root.run + "/awake"
		blockLoading: true
		printErrors: false
		Component.onCompleted: root.awake = text().trim() === "on"
	}
	IpcHandler {
		target: "idle"
		function awake(word: string): string { root.keep(word); return root.awake ? "on" : "off"; }
		function state(): string {
			return JSON.stringify({ awake: root.awake, dark: root.dark, locked: root.locked, plan: root.plan, off: root.off });
		}
	}

	// Starts Night with the island: the night light must work before the control centre is opened.
	readonly property bool warm: Night.warm

	function power(on: bool) {
		dark = !on;
		was.setText(on ? "" : "dark\n");
		Quickshell.execDetached(["wlopm", on ? "--on" : "--off", "*"]);
	}

	// If the island ended while the screens were off, no key or mouse would turn them on again.
	FileView {
		id: was
		path: root.run + "/dark"
		blockLoading: true
		printErrors: false
		Component.onCompleted: if (text().trim() === "dark") root.power(true)
	}

	Watched {
		path: root.run + "/locked"
		onLoaded: root.locked = text().trim() === "locked"
		onLoadFailed: root.locked = false
	}

	// One monitor for each case, of which only "enabled" changes on locking: if a monitor's timeout
	// and inhibitors change at the same moment, it never reports idle.
	// "rests" keeps screens that are already dark so while it locks, until the user is back.
	property bool rests: false
	IdleMonitor {
		enabled: root.rests || !root.locked && !root.awake && root.plan.dark > 0
		timeout: root.plan.dark * 60
		respectInhibitors: true
		onIsIdleChanged: { root.rests = isIdle; root.power(!isIdle); }
	}
	// While locked. The lock has dimmed its picture to black before this (DoorTalk.qml).
	IdleMonitor {
		enabled: root.locked && root.off > 0
		timeout: root.off
		respectInhibitors: false
		onIsIdleChanged: if (isIdle || !root.rests) root.power(!isIdle)
	}

	IdleMonitor {
		enabled: !root.locked && !root.awake && root.plan.lock > 0
		timeout: root.plan.lock * 60
		respectInhibitors: true
		onIsIdleChanged: if (isIdle) Desk.start([Desk.home + "/scripts/lock.sh"])
	}
}
