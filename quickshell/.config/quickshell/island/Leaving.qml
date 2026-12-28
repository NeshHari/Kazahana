pragma Singleton

import QtQuick
import Quickshell

// The five ways to leave, for the panel on Super+Escape (panels/Power.qml) and the foot of
// the control centre (control/Leave.qml). An entry with `twice` ends something: it asks with
// those words first, and only a second press does it.
Singleton {
	readonly property string cost: "Open programs close"
	readonly property var ways: [
		{ name: "lock", called: "Lock", symbol: "lock", words: [Desk.home + "/scripts/lock.sh"] },
		{ name: "sleep", called: "Sleep", symbol: "bedtime", words: [Desk.home + "/scripts/sleep.sh"] },
		{
			name: "logout", called: "Log out", symbol: "logout", twice: "Again to log out",
			words: ["sh", "-c", "watari quit || exec xmonad --stop"]
		},
		{ name: "restart", called: "Restart", symbol: "restart_alt", twice: "Again to restart", words: ["systemctl", "reboot"] },
		{ name: "off", called: "Shut down", symbol: "power_settings_new", twice: "Again to shut down", words: ["systemctl", "poweroff"] }
	]
	function way(name: string): var { return ways.find(w => w.name === name) ?? null; }
	function go(way: var) { Desk.start(way.words); }
}
