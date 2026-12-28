pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// The keyboard's state for the lock and the login: Caps Lock, and which layout is
// in use where there are several. Wayland tells a window neither, so Caps Lock is
// worked out from the letters that arrive, and the desktop is asked for the layouts.
Singleton {
	id: root
	property bool capitals: false
	// A letter has shown whether Caps Lock is on, so from here on the key itself can be followed.
	property bool sure: false
	// When Hyper, which is Caps Lock too (Hyper.qml), went down, as long as no other key did.
	property double since: 0
	// Where the key is, as XKB counts.
	readonly property int caps: 66
	// Empty if the desktop does not report them.
	property var layouts: []
	property int at: 0
	readonly property string layout: layouts.length > 1 ? layouts[at] ?? "" : ""

	// Called for every key press, before the field gets it.
	function pressed(event) {
		if (event.nativeScanCode === caps && event.key !== Qt.Key_CapsLock) { if (!event.isAutoRepeat) since = Date.now(); return; }
		since = 0;
		if (event.key === Qt.Key_CapsLock) { if (sure) capitals = !capitals; return; }
		const c = event.text;
		if (
			c.length !== 1 || c.toLowerCase() === c.toUpperCase()
			|| event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)
		) return;
		capitals = (c === c.toUpperCase()) !== !!(event.modifiers & Qt.ShiftModifier);
		sure = true;
	}
	// Alone it always ends Caps Lock. Only Minato turns that on by a tap. It goes down as Super and, since it
	// holds Shift by then, comes up as Caps Lock; a key that somebody made Super comes up as that.
	function released(event) {
		if (event.nativeScanCode !== caps || event.key !== Qt.Key_CapsLock || event.isAutoRepeat || !since) return;
		if (sure) capitals = !capitals && !desk && !Hyper.byTap && Date.now() - since < 400;
		since = 0;
	}

	// Whether PAM asks for a code and not for the password. It looks for words that mean a
	// code, because the question for the password may be in any language.
	function code(question: string): bool { return /code|token|\botp\b|\bpin\b|one.?time|verif/i.test(question); }

	readonly property string desk: Quickshell.env("NIRI_SOCKET") ? "niri" : Quickshell.env("HYPRLAND_INSTANCE_SIGNATURE") ? "hyprland" : ""
	function look() { if (desk && !asking.running) asking.running = true; }
	function next() { if (layouts.length > 1 && !changing.running) changing.running = true; }
	Component.onCompleted: look()
	Process {
		id: asking
		command: root.desk === "niri" ? ["niri", "msg", "-j", "keyboard-layouts"] : ["hyprctl", "devices", "-j"]
		stdout: StdioCollector {
			onStreamFinished: try {
				const d = JSON.parse(text);
				if (root.desk === "niri") { root.layouts = d.names; root.at = d.current_idx; return; }
				// Hyprland gives short names ("us") for all and the long name for the active one only.
				const k = d.keyboards.find(k => k.main) ?? d.keyboards[0], all = k.layout.split(",").map(l => l.trim().toUpperCase());
				const i = k.active_layout_index ?? 0;
				root.layouts = all.map((l, n) => n === i ? k.active_keymap : l); root.at = i;
			} catch (e) {}
		}
	}
	Process {
		id: changing
		command: root.desk === "niri" ? ["niri", "msg", "action", "switch-layout", "next"] : ["hyprctl", "switchxkblayout", "all", "next"]
		onExited: root.look()
	}
}
