pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick
import qs

// Night light: the whole screen in a warmer white. Off, on, or by itself from sunset
// to sunrise. The times are those of the chosen weather place if it is in this machine's
// time zone, else seven to seven, as for the light theme by day.
//
//   Night.warm    whether the screen is warm now
//   Night.when    "off", "on" or "evening"; Night.set("evening") changes it
//   Night.used    it is switched on and works; Night.flip() turns it off, and on as it was
//   Night.turn()  the next way of being on: three warmths, and from sunset
//   Night.step(1) warmer, -1 cooler
//
// gammastep does it. It runs only while the screen is warm, and puts it back when it
// ends. Its location is 0:0, as the sunset is worked out here.
Singleton {
	id: root
	readonly property var kept: Memory.data.night ?? ({})
	readonly property string when: ["on", "evening"].includes(kept.when) ? kept.when : "off"
	readonly property var steps: [
		{ word: "A little warm", kelvin: 4800 }, { word: "Warm", kelvin: 3900 }, { word: "Very warm", kelvin: 3000 }
	]
	readonly property int level: Math.max(0, Math.min(steps.length - 1, kept.level ?? 1))
	readonly property int kelvin: steps[level].kelvin
	readonly property bool used: when !== "off" && !trouble
	function keep(to: string, warmth: int) {
		trouble = "";
		Memory.put("night", { when: to, level: warmth, last: to === "off" ? when === "off" ? kept.last : when : to });
	}
	function set(to: string) { keep(to, level); }
	function step(by: int) { keep(when, Math.max(0, Math.min(steps.length - 1, level + by))); }
	function flip() { set(used ? "off" : when !== "off" ? when : kept.last === "evening" ? "evening" : "on"); }
	function turn() {
		if (when === "off") keep("on", level);
		else if (when === "evening") keep("on", 0);
		else if (level < steps.length - 1) keep("on", level + 1);
		else keep("evening", level);
	}
	// Off, on, from sunset: one key goes through them.
	function next() { set({ off: "on", on: "evening", evening: "off" }[when]); }

	// In minutes from midnight.
	function minutes(text: string): int { const m = /T(\d\d):(\d\d)/.exec(text ?? ""); return m ? m[1] * 60 + Number(m[2]) : -1; }
	function clock(m: int): string { return String(Math.floor(m / 60)).padStart(2, "0") + ":" + String(m % 60).padStart(2, "0"); }
	readonly property var sun: {
		const w = WeatherState.weather, d = w?.days?.[0], here = -new Date().getTimezoneOffset() * 60;
		const up = minutes(d?.sunrise ?? ""), down = minutes(d?.sunset ?? "");
		return w?.offset === here && up >= 0 && down > up ? { up: up, down: down } : { up: 420, down: 1140 };
	}
	SystemClock { id: now; precision: SystemClock.Minutes; enabled: root.when === "evening" }
	readonly property bool night: { const m = now.hours * 60 + now.minutes; return m >= sun.down || m < sun.up; }
	readonly property bool warm: when === "on" || when === "evening" && night
	readonly property string said: trouble ? trouble : when === "off" ? "Off" : when === "on" ? steps[level].word
		: warm ? "Warm until " + clock(sun.up) : "From " + clock(sun.down)

	// Why it does not work, in words, until the next try.
	property string trouble: ""
	onWarmChanged: follow()
	onKelvinChanged: follow()
	Component.onCompleted: follow()
	function follow() {
		if (lamp.running) { if (!warm || lamp.kelvin !== kelvin) { lamp.ended = true; lamp.running = false; } return; }
		if (!warm || trouble) return;
		lamp.kelvin = kelvin; lamp.ended = false;
		lamp.running = true;
	}
	onTroubleChanged: if (!trouble) follow()
	Process {
		id: lamp
		property int kelvin: 0
		// We told it to end. By the time it does, it may be wanted again.
		property bool ended: false
		command: [
			"sh", "-c", "command -v gammastep >/dev/null || exit 127; exec gammastep -m wayland -l 0:0 -t \"$1:$1\"", "sh", String(kelvin)
		]
		onExited: code => {
			// It ended by itself: not installed, or this screen has no gamma control.
			if (!ended && root.warm && kelvin === root.kelvin) root.trouble = code === 127 ? "Needs gammastep" : "Not on this screen";
			else root.follow();
		}
	}
	IpcHandler {
		target: "night"
		function set(word: string): string {
			if (["off", "on", "evening"].includes(word)) root.set(word);
			else root.next();
			return root.when;
		}
		function state(): string {
			return JSON.stringify({ when: root.when, warm: root.warm, kelvin: root.kelvin, running: lamp.running, said: root.said });
		}
	}
}
