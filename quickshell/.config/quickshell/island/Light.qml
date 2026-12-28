pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// The brightness of a laptop's screen, through brightnessctl. It is read at the start and
// when the slider is shown, since another program may have changed it.
Singleton {
	id: root

	property real level: -1
	readonly property bool ready: level >= 0

	function set(v: real) {
		if (!ready) return;
		level = Math.max(0.01, Math.min(1, v));
		want = Math.round(level * 100);
		if (!setter.running) send();
	}
	function change(by: real) { set(level + by); }
	function look() { if (!setter.running) reader.running = true; }

	// Dragging the slider asks for a hundred values. One brightnessctl runs at a time, and
	// then the latest value is sent. -n: never quite off, where a screen has so few steps that 1 % is none.
	property int want: -1
	function send() {
		setter.sent = want;
		setter.command = ["brightnessctl", "-q", "-n", "-c", "backlight", "set", want + "%"];
		setter.running = true;
	}
	Process { id: setter; property int sent: -1; onExited: if (sent !== root.want) root.send() }

	Process {
		id: reader
		running: true
		command: ["sh", "-c", "brightnessctl -m -c backlight 2>/dev/null"]
		stdout: StdioCollector {
			onStreamFinished: {
				const percent = parseInt(text.split(",")[3]);
				if (!isNaN(percent) && !setter.running) root.level = percent / 100;
			}
		}
	}
}
