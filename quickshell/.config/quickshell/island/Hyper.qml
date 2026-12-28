pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// What Caps Lock does: held it is Hyper, tapped it is Caps Lock or Escape, or it is as it always was.
// Watari makes the key (watari/src/hyper.rs) from the file that is written here.
Singleton {
	id: root
	property bool on: true
	property bool byTap: false
	// Why there is no Hyper although it is wanted.
	property string why: ""
	readonly property string is: !on ? "off" : byTap && Desk.kind !== "niri" ? "escape" : "caps"
	// niri can bind no tap.
	readonly property var choices: [["caps", "Caps Lock"], ...(Desk.kind === "niri" ? [] : [["escape", "Escape"]]), ["off", "Off"]]
	readonly property string note: !on ? "Caps Lock as it always was"
		: why || (is === "escape" ? "Hold Caps Lock. A tap alone is Escape"
			: Desk.kind === "xmonad" ? "Hold Caps Lock. A tap alone is still Caps Lock" : "Hold Caps Lock. With Shift it is still Caps Lock")

	function choose(to: string) {
		on = to !== "off";
		if (on) byTap = to === "escape";
		file.setText("hyper " + (on ? "on" : "off") + "\ntap " + (byTap ? "escape" : "caps") + "\n");
	}
	function look() { if (!asks.running) asks.running = true; }
	Watched {
		id: file
		path: Desk.home + "/.config/keys/hyper"
		onLoaded: {
			// As in hyper.rs: the last line about something counts.
			const last = what => text().split("\n").map(l => l.trim()).filter(l => l.startsWith(what + " ")).pop()?.slice(what.length).trim();
			root.on = last("hyper") !== "off";
			root.byTap = last("tap") === "escape";
		}
		onSaved: makes.running = true
	}
	Process { id: makes; command: ["watari", "hyper", "now"]; onExited: root.look() }
	Process {
		id: asks
		command: ["watari", "hyper"]
		stdout: StdioCollector { onStreamFinished: root.why = text.startsWith("off: ") ? text.slice(5).trim() : "" }
	}
}
