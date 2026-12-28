pragma Singleton

import QtQuick
import Quickshell

// Everything the island opens that is not a widget of the stream (those are in Stream.qml), one
// line each. Bar.qml makes the panel from it, the launcher lists it, Desk.qml looks up what a key
// may open, and the checks go through it. Own.qml adds the user's own. `tests/dev/new panel NAME`
// writes a line and the file.
//
//   name     what a key, the launcher and `qs ipc … open NAME` call it
//   file     in panels/, without .qml; an Item with implicitWidth, implicitHeight
//            and "wants", the item inside that gets the keys
//   title, symbol, about   how the launcher shows it; without a title it is not listed
//   only     "xmonad", "niri" or "hyprland": listed on that desktop alone
//   part     what it belongs to in parts.toml: with that left out it is gone (Without.qml)
//   given    properties it starts with, where one file is several panels
//   wide     true: its property "room" is set to the width of the screen
//   picks    true: one of the launcher's own lists (panels/Picker.qml), always loaded
//   over     true: not a panel but a layer over the whole screen, made in shell.qml; the island
//            stays a pill
//   again    true: its key, pressed while it is open, goes on in it (Desk.again)
Singleton {
	id: root
	readonly property var ours: [
		{ name: "overview", file: "Overview", title: "Overview", symbol: "grid_view", wide: true, again: true },
		{
			name: "files", file: "Browse", given: { windows: false }, title: "Find files", symbol: "folder_open",
			about: "Names, folders and extensions"
		},
		{ name: "windows", file: "Browse", given: { windows: true }, title: "Open windows", symbol: "select_window", again: true },
		{ name: "wallpapers", file: "../Shabon", over: true, title: "Wallpapers", symbol: "wallpaper" },
		{ name: "clipboard", file: "Picker", part: "clipboard-history", picks: true, title: "Clipboard history", symbol: "content_paste" },
		{
			name: "private", file: "Private", part: "clipboard-history", title: "Clipboard: what is never kept",
			symbol: "content_paste_off", about: "Leave out a program"
		},
		{
			name: "settings", file: "Settings", title: "Settings", symbol: "settings", about: "Size, theme, fonts, sounds, currency and more",
			words: ["preferences", "options"]
		},
		{
			name: "size", file: "Settings", given: { at: "size" }, title: "Size of everything", symbol: "format_size",
			about: "On this screen: larger or smaller",
			words: ["zoom", "display", "scale", "resolution", "text size", "larger", "bigger", "smaller", "monitor", "screen size"]
		},
		{ name: "bar", file: "BarList", title: "Bar", symbol: "toolbar", about: "What stands in it, and in which order" },
		{ name: "emoji", file: "Picker", picks: true, title: "Emoji", symbol: "mood" },
		{
			name: "keys", file: "KeyList", title: "Keys", symbol: "keyboard", about: "Every key on this desktop",
			words: ["help", "shortcuts"], wide: true
		},
		{ name: "layouts", file: "Layouts", only: "xmonad", title: "Layouts", symbol: "dashboard", about: "Super+Alt+Space" },
		{ name: "desktops", file: "Desktops", title: "Desktops", symbol: "flip_to_front", about: "xmonad, niri, Hyprland" },
		// These have no title, so the launcher does not list them: some are the launcher or have rows
		// of their own there, the others are not opened by hand.
		{ name: "launcher", file: "Picker", picks: true },
		{ name: "menu", file: "Picker", picks: true },
		{ name: "adjust", file: "Adjust" },
		{ name: "power", file: "Power" },
		// Super+Shift+Q: the power panel, already asking about logging out.
		{ name: "quit", file: "Power", given: { asking: true } },
		// Questions: polkit's for a password, and xmonad's.
		{ name: "ask", file: "Ask" },
		{ name: "choose", file: "Choose" },
		// Whether a new size stays (Sizes.qml).
		{ name: "keep", file: "Keep" },
		// The very first login (Welcome.qml).
		{ name: "welcome", file: "Welcome" }
	]
	readonly property var list: Own.panels(ours)
	readonly property var names: list.map(p => p.name)
	onNamesChanged: Desk.gone()
	readonly property var picks: list.filter(p => p.picks).map(p => p.name)
	// As rows for the launcher.
	readonly property var rows: list.filter(
		p => p.title && (!p.only || p.only === Desk.kind) && !(Desk.alone && p.name === "desktops")
	).map(
		p => ({ id: "p-" + p.name, name: p.title, about: p.about ?? "", words: p.words, symbol: p.symbol, stay: p.name })
	)

	// Opens a panel that grows out of a row or a card (Bar.qml). `from` is set only while the panel
	// changes, so that one opened by a key does not grow out of the last row.
	property Item from: null
	function grow(item: Item, name: string) { from = item; Desk.open(name); from = null; }

	// Compiled ahead, one at a time while nothing moves, so that the first opening after the start is
	// as quick as any other. The launcher's lists are loaded already.
	property var ready: ({})
	Component.onCompleted: {
		for (const file of new Set(list.filter(p => !p.picks && !p.over).map(p => p.file)))
			Yutori.later(
				() => ready[file] = Qt.createComponent(Qt.resolvedUrl("panels/" + file + ".qml"), Component.Asynchronous),
				ours.find(p => p.file === file).name, true
			);
	}

	// Where one file is several panels it is known by the first. "" for those that are always there.
	function first(name: string): string {
		const p = about(name);
		return p?.picks ? "" : p?.file ? list.find(o => o.file === p.file).name : name;
	}

	function has(name: string): bool { return names.includes(name); }
	function about(name: string): var { return list.find(p => p.name === name) ?? null; }
	function url(name: string): url { const p = about(name); return p.url ?? Qt.resolvedUrl("panels/" + p.file + ".qml"); }
	// The properties it starts with. `room` is the width of the screen.
	function given(name: string, room: real): var {
		const p = about(name);
		return Object.assign({}, p.given, p.wide ? { room: room } : {});
	}
}
