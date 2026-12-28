pragma Singleton

import Quickshell
import Quickshell.Io
import Quickshell.Services.Polkit
import QtQuick

// Two guards. The first is the password prompt when a program wants to do something as the
// administrator: polkit asks, the island opens the panel "ask", and closing it in any way
// means no.
//
// The second is for a lock that cannot lock: lock.sh writes lock-failed when it gives up. The
// island then warns you, and the computer refuses to sleep until a lock works again, so it
// never wakes up unlocked.
Singleton {
	id: root

	readonly property AuthFlow flow: maker.item?.flow ?? null
	property bool lockFailed: false

	// Its folder is there before the island starts (shell.sh), so it is noticed when the file appears and when it goes.
	Watched {
		path: Quickshell.env("XDG_RUNTIME_DIR") + "/island/lock-failed"
		onLoaded: root.lockFailed = true
		onLoadFailed: error => root.lockFailed = error !== FileViewError.FileNotFound
	}
	// logind lets the user at the seat block sleep. If it refuses, the reason goes
	// to the log, and this tries again in half a minute.
	Process {
		id: holdSleep
		running: root.lockFailed && !Desk.live
		command: ["systemd-inhibit", "--what=sleep", "--mode=block", "--who=island", "--why=The screen could not lock", "sleep", "infinity"]
		stderr: StdioCollector { id: refused }
		onExited: code => {
			if (!root.lockFailed) return;
			console.warn("could not hold sleep off while the lock fails:", refused.text.trim() || code);
			again.start();
		}
	}
	Timer { id: again; interval: 30000; onTriggered: holdSleep.running = root.lockFailed && !Desk.live }

	// A desktop shown live inside another leaves polkit to the outer one.
	LazyLoader {
		id: maker
		active: !Desk.live
		PolkitAgent { }
	}

	onFlowChanged: {
		if (flow) Desk.panel = "ask";
		else if (Desk.panel === "ask") Desk.close();
	}
	Connections {
		target: Desk
		function onPanelChanged() { if (root.flow && Desk.panel !== "ask") root.flow.cancelAuthenticationRequest(); }
	}
}
