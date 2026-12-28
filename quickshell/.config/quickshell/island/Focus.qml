pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// The settings of deep focus: how much of the screen the window takes, and the blur and
// grain of the wallpaper behind it. `watari focus` writes them to
// ~/.local/state/xw/focus, which the desktop reads too.
Singleton {
	id: root
	property real size: 0.8
	property real blur: 0.6
	property real grain: 0.3

	// Whether a workspace is in deep focus: its layout is then called "Focus 80", on every
	// desktop (Custom/MyFocus.hs, watari/src/focus.rs).
	function on(layout: string): bool { return layout.startsWith("Focus"); }

	// The sliders move at once; the values are written one command at a time, and only the
	// latest of each slider. Two commands at once could overwrite each other's change.
	property string error: ""
	property var pending: ({})
	property bool writing: false
	function adjust(name, percent) {
		if (Math.round(root[name] * 100) === percent) return;
		error = "";
		root[name] = percent / 100;
		pending[name] = percent;
		if (!send.running && !writing) send.start();
	}
	Timer {
		id: send
		interval: 32
		onTriggered: {
			const name = Object.keys(root.pending)[0];
			writer.command = ["watari", "focus", name, String(root.pending[name])];
			delete root.pending[name];
			root.writing = true;
			writer.running = true;
		}
	}
	Process {
		id: writer
		onExited: code => {
			root.writing = false;
			if (code !== 0) root.error = "This could not be saved. Run watari doctor in a terminal to see why.";
			if (Object.keys(root.pending).length) send.start();
			else settings.reload();
		}
	}

	Watched {
		id: settings
		path: Memory.state + "/xw/focus"
		onLoaded: {
			if (root.writing || send.running) return;
			const said = {};
			for (const line of text().split("\n")) {
				const w = line.trim().split(/\s+/);
				if (w.length === 2 && !isNaN(Number(w[1]))) said[w[0]] = Number(w[1]);
			}
			const part = (n, low, usual) => n === undefined ? usual : Math.max(low, Math.min(100, n)) / 100;
			root.size = part(said.size, 40, 0.8);
			root.blur = part(said.blur, 0, 0.6);
			root.grain = part(said.grain, 0, 0.3);
		}
	}
}
