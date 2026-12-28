pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick
import "shelf.mjs" as Said

// The mouse pointers: our four, and as a fifth the one you had before Kazahana. Watari draws them
// in the colours of the theme and tells every program (watari/src/pointer); its state file says
// which one is on and whether there is a fifth. This remembers the choice and shows them all.
Singleton {
	id: root
	// The pointer theme you had before, or "".
	property string mine: ""
	readonly property var styles: [
		["arrow", "Round arrow"], ["drop", "Drop"], ["feather", "Feather"], ["glass", "Glass"], ...(mine ? [["yours", "Yours"]] : [])
	]
	readonly property var names: styles.map(s => s[0])
	function label(style: string): string { return styles.find(s => s[0] === style)?.[1] ?? ""; }
	// The pointer that is on, and the one asked for while Watari is still changing it.
	property string on: "arrow"
	property string wished: ""
	readonly property string choice: wished || on
	// The icon theme with a preview of each in the current colours. It is drawn a moment after the pointer itself.
	property string pictures: ""
	readonly property string icons: (Quickshell.env("XDG_DATA_HOME") || Desk.home + "/.local/share") + "/icons/"
	function picture(style: string): string { return pictures ? Said.uri(icons + pictures + "/look-" + style + ".png") : ""; }

	function choose(style: string) {
		if (!names.includes(style) || style === choice) return;
		wished = style;
		Memory.put("pointer", style);
		tell.go();
	}
	// Called when the pointer was changed through Watari. The file may be new and not watched yet.
	function heard(style: string) {
		if (style === "next") choose(names[(names.indexOf(choice) + 1) % names.length]);
		else { state.watchChanges = false; state.watchChanges = true; state.look(); }
	}
	// One change at a time; going through them quickly ends on the last one.
	Process {
		id: tell
		function go() { if (!running && root.wished) { command = ["watari", "pointer", root.wished]; running = true; } }
		onExited: { if (command[2] === root.wished) { root.wished = ""; state.look(); } else go(); }
	}
	Watched {
		id: state
		property bool known: false
		path: Theme.stateDir + "/pointer"
		blockLoading: true
		onLoaded: {
			const said = text().split("\n"), before = known ? root.on : "";
			known = true;
			root.mine = said[4] ?? "";
			if (!root.names.includes(said[1])) return;
			root.on = said[1];
			// The bar shows for a moment which there are: a key alone would not say.
			if (before && before !== root.on) Desk.shout(root.label(root.on), "pointer");
			if (said[2] === "all") root.pictures = said[3] || said[0];
			// Later, not in here: `kept` may be what started this change.
			Qt.callLater(root.keep);
		}
		onLoadFailed: known = true
	}
	function keep() { if (!wished && kept !== on) Memory.put("pointer", on); }
	// Someone may also set it by hand in island.json.
	readonly property string kept: Memory.data.pointer ?? ""
	onKeptChanged: Qt.callLater(follow)
	function follow() { if (state.known && kept && kept !== on && kept !== wished) choose(kept); }
}
