pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// Tells a double click from two clicks, where it matters. A double click must not switch
// something on and off again, nor count as the second press that something dangerous asks for.
//
//   if (!Click.again("mute")) Audio.toggle()          two in a quarter of a second are one
//   if (!Click.again("off", Click.sure)) shutDown()   the second press, not a double click
//
// Only for the pointer: key events are already marked as repeats.
// This measures from when it is called, and a busy island may get the second click late. Only
// MouseArea uses the compositor's timestamps, so every use also needs
//   onDoubleClicked: { }          (area.onDoubleClicked: { } in a Press)
// which swallows the second half of a double click.
Singleton {
	id: root
	readonly property int twice: 250
	readonly property int sure: 450
	property string last: ""
	property double at: 0
	function again(name: string, within = twice): bool {
		const now = Date.now(), is = name === last && now - at < within;
		if (!is) { last = name; at = now; }
		return is;
	}

	// The open panel, if spot() is to search it.
	property Item panel: null
	// For the checks: where something is on the screen, in that panel or the current widget, found by
	// its name, text or symbol. Gives "x y width height", x and y being the middle. nth counts from 0.
	//   qs ipc -c island call click spot "Do not disturb" 0
	IpcHandler {
		target: "click"
		function spot(what: string, nth: int): string {
			const found = [], look = item => {
				if (!item || !item.visible || item.opacity < 0.01) return;
				if ([item.name, item.objectName, item.text, item.symbol].some(w => typeof w === "string" && w === what)) found.push(item);
				for (const c of item.children) look(c);
			};
			look(root.panel ?? Stream.view?.current?.item);
			const it = found[nth];
			if (!it) return "";
			const a = it.mapToItem(null, 0, 0), b = it.mapToItem(null, it.width, it.height);
			return [(a.x + b.x) / 2, (a.y + b.y) / 2, b.x - a.x, b.y - a.y].map(Math.round).join(" ");
		}
	}
}
