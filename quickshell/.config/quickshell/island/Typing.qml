pragma Singleton

import Quickshell
import QtQuick
import qs.seseragi

// The fluid behind the cursor while you type: a shader on Ghostty's cursor
// (ghostty/shaders/fluid.glsl), and its strength. While it is on, a focused terminal
// redraws without a pause, so it is off by default, and waits while there is less
// motion or no charger. "watari typing" tells the terminals.
Singleton {
	id: root

	readonly property list<string> strengths: ["quiet", "clear", "strong"]
	// island.json calls this "water", and the strength "fluid".
	readonly property bool chosen: Memory.data.water ?? false
	readonly property string strength: strengths.includes(Memory.data.fluid) ? Memory.data.fluid : "clear"
	readonly property int step: strengths.indexOf(strength)
	readonly property string waits: !chosen ? "" : Water.reduced ? "waits, less motion is on"
		: Charge.unplugged ? "waits for the charger" : ""
	readonly property bool on: chosen && !waits

	function toggle() { choose(!chosen); }
	function choose(yes: bool) {
		Memory.put("water", yes);
		tell.restart();
		Desk.shout("Fluid " + (waits || (on ? "on" : "off")));
	}
	function setStrength(to: string) {
		if (!strengths.includes(to)) return;
		Memory.put("fluid", to);
		tell.restart();
		Desk.shout("Fluid " + to + (on ? "" : waits ? ", " + waits : ", but off"));
	}
	// One step stronger or quieter. Whoever asks for that wants to see it, so it turns on.
	function change(by: int) {
		if (!chosen) Memory.put("water", true);
		setStrength(strengths[Math.max(0, Math.min(2, step + by))]);
	}
	// What "watari typing" passes on.
	function heard(words: list<string>) {
		if (words[0] === "strength") setStrength(words[1] ?? "");
		else if (words[0] === "on" || words[0] === "off") choose(words[0] === "on");
	}
	onOnChanged: tell.restart()
	// Also once at the start, late enough for UPower to know whether there is a charger.
	Timer {
		id: tell
		interval: 400
		running: true
		onTriggered: Quickshell.execDetached(["watari", "typing", root.on ? "on" : "off", root.strength])
	}
}
