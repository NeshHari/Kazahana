pragma Singleton

import QtQuick
import Quickshell

// Finds a program by the name a window, a notice or a player gives itself. Quickshell reads the
// .desktop files in the background, so none is known right after a start, and its lookups do not
// update when the list arrives or changes. These do: a binding that uses them runs again.
Singleton {
	id: root
	// Counts how often the list has arrived. The functions read it so that bindings depend on it.
	property int read: 0
	Connections { target: DesktopEntries; function onApplicationsChanged() { root.read++; } }
	function of(app: string): var { return read < 0 || !app ? null : DesktopEntries.heuristicLookup(app); }
	// The programs the desktop starts in a terminal, such as the editor, have the terminal's icon.
	function iconOf(app: string): string {
		const it = app.startsWith("desk.") || app === "quick.commands" ? "com.mitchellh.ghostty" : app;
		return it ? (of(it)?.icon || it.toLowerCase()) : "";
	}
	// By the exact name of its .desktop file.
	function byId(id: string): var { return read < 0 || !id ? null : DesktopEntries.byId(id); }
}
