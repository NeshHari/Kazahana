pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Keeps the pictures Glimpse took while a preview is open. A window that changes its title is a
// new item in the preview, and would otherwise start with its icon again.
Singleton {
	id: root
	property var pictures: ({})
	function keep(shot: string, image: string, fine: real) { pictures[shot] = { image: image, fine: fine }; rest.restart(); }
	function of(shot: string): var { return pictures[shot] ?? null; }
	// Each picture is taken again every second while it is seen, so this fires soon after the last.
	Timer { id: rest; interval: 2500; onTriggered: root.pictures = ({}) }
	// For the check: qs ipc -c island call glimpses count
	IpcHandler { target: "glimpses"; function count(): int { return Object.keys(root.pictures).length; } }
}
