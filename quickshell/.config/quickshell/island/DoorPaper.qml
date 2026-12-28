import Quickshell
import Quickshell.Io
import QtQuick

// Which wallpaper the lock shows on each screen. When the lock is called the island writes that to
// wall.json (Opening.qml), with the state of the living picture, so nothing jumps between the two.
// If there is no such file, or the wallpaper has changed since, the lock takes the chosen wallpaper,
// and without one the theme's own (door/Wall.qml).
Scope {
	id: root
	function of(screen: string): var {
		const chosen = file.text().trim(), mine = told?.screens?.[screen];
		return mine && told.chosen === chosen ? mine : { path: chosen, living: Memory.data.living ?? true, arc: null };
	}
	// Where the bird comes from: the island on that screen. Null if the island wrote this more than 6 s ago.
	function from(screen: string): var {
		const h = told?.screens?.[screen]?.home;
		return h && Date.now() - told.at < 6000 ? Qt.point(h[0], h[1]) : null;
	}
	readonly property var told: { try { return JSON.parse(wall.text()); } catch (e) { return null; } }
	FileView { id: wall; path: Quickshell.env("XDG_RUNTIME_DIR") + "/island/wall.json"; blockLoading: true; printErrors: false }
	FileView { id: file; path: Memory.cache + "/wallpaper/current"; blockLoading: true; printErrors: false }
}
