import QtQuick
import qs

// The page of the settings that says what is here: every desktop, widget and program that somebody can do without
// (Without.qml, parts.toml), each with a switch. What has to stay has no switch and says why.
Rows {
	id: root
	readonly property var groups: [["desktop", "Desktops"], ["widget", "Widgets"], ["program", "Programs"]]
	readonly property var symbols: ({
		xmonad: "grid_view", niri: "view_column", hyprland: "auto_awesome_mosaic", utakata: "stylus_note", rokoku: "timer",
		"clipboard-history": "content_paste", "living-wallpapers": "landscape",
		"login-screen": "login", "hyper-keys": "keyboard", island: "water_drop", watari: "flip_to_front" })
	// They keep their places, whatever is turned.
	rows: groups.reduce((rows, [kind, title]) => {
		const all = Without.parts.filter(p => p.kind === kind);
		return all.length ? [...rows, { head: title }, ...all.map(told)] : rows;
	}, [])
	function told(p: var): var {
		const out = Without.wants[p.name] ?? p.out;
		return {
			name: p.name, title: p.title,
			symbol: symbols[p.name] ?? Stream.ours.find(w => "widget-" + w.name === p.name)?.symbol ?? "extension", pale: out,
			line: p.still || (out ? "Left out. " + (p.keeps || p.about) : p.about), on: p.stays ? undefined : !out, fixed: p.stays };
	}
	onTurned: (name, on) => Without.set(name, !on)
}
