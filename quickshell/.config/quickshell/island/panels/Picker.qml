import Quickshell
import Quickshell.Io
import QtQuick
import qs
import qs.parts
import qs.picker
import qs.seseragi
import "../find.mjs" as Find
import "../picker/kinds.mjs" as Kinds
import "../sums.mjs" as Sums

// One line to type in, and everything that fits it: programs, open windows,
// files, sums, emoji, every command and panel. A leading > is only actions,
// = only a sum, : only emoji. Or the clipboard, or the lines a script asked to
// choose from (menu.sh). It is always there, so that it opens at once; what it
// looks like is in picker/.
Item {
	id: root
	property string kind: "launcher"
	property bool shown: true
	readonly property Item wants: field
	// What the line says, all of it at once: what is looked for goes by this alone, and so is looked for once a letter.
	readonly property var asks: {
		const text = field.text, said = Find.intent(text), launches = kind === "launcher",
			typed = (launches ? said.words : kind === "emoji" ? text.replace(/^:/, "").trim() : text.trim()).toLowerCase();
		return {
			text: text, said: said, typed: typed, wish: Find.wanted(typed),
			// Which of three it is: "first" before anything is typed, the sheet of "emoji", or a "list".
			view: kind === "emoji" || launches && said.kind === "emoji" ? "emoji" : launches && !text && !every ? "first" : "list",
			// It is something to work out. Rates come from outside, once a day at most.
			got: launches && (said.kind === "sum" || said.kind === "all")
				? Kinds.answer(said.kind === "sum" ? said.words : text, said.kind === "sum", Rates.context) : null
		};
	}
	readonly property var said: asks.said
	readonly property string typed: asks.typed
	readonly property string view: asks.view
	// All programs, without a word for one.
	property bool every: false
	// A row that cannot be taken back, chosen once: the next Return does it.
	property string armed: ""
	onArmedChanged: if (armed) disarm.restart(); else disarm.stop()
	Timer { id: disarm; interval: 3000; onTriggered: root.armed = "" }
	property double armedAt: 0
	property var files: []
	property var emoji: []
	// Where this repo is, for setup.sh.
	property string repo: ""
	property var copies: []

	readonly property int edge: Theme.room.edge
	readonly property int listTop: 62
	readonly property int foot: 42
	readonly property bool clipboard: kind === "clipboard"
	// The clipboard keeps its size, whatever is looked for in it.
	readonly property bool bare: view === "list" && rows.length === 0
	implicitWidth: clipboard ? Math.min(880, Dots.broadest(root)) : kind === "menu" ? 560 : 720
	implicitHeight: listTop + foot
		+ (view === "first" ? first.height : view === "emoji" ? sheet.height : clipboard ? 396 : bare ? 190 : listHeight)
	// As many rows as are seen at once.
	readonly property bool large: kind === "launcher" && field.text !== ""
	readonly property real listHeight: kind === "menu" ? Math.min(rows.length, 9) * 42
		: (large ? 94 : 46) + Math.min(rows.length - 1, large ? 6 : 8) * 46

	// A row: { id, name, about, icon or symbol or glyph, run or stay or changes, danger }. `changes` is a command
	// that changes the whole screen: Desk.change.
	function exec(words) { return () => Desk.start(words); }
	function watari(...words) { return exec(["watari", ...words]); }
	function inTerminal(line, ...words) {
		return exec([
			Desk.home + "/scripts/terminal.sh", "--gtk-single-instance=false", "-e", "sh", "-c",
			line + '; echo; echo "Press Enter to close."; read x', "sh", ...words
		]);
	}
	readonly property var commands: [
		...(Without.out("utakata") ? [] : [
			{ id: "n-new", name: "New note", about: "In Utakata", symbol: "edit_note", run: exec(["utakata", "new"]) },
			{
				id: "n-show", name: "Notes: Utakata, the scratchpad", about: "Super+Ctrl+N", symbol: "stylus_note",
				run: exec(["utakata", "show"])
			},
			{
				id: "n-selected", name: "What is selected into a new note", about: "Super+Ctrl+Shift+N", symbol: "note_add",
				run: exec(["utakata", "new", "--selected"])
			}
		]),
		// The panels
		...Stream.list.map(w => ({ id: "p-" + w.name, name: w.title, about: w.about, symbol: w.symbol, stay: w.name })),
		...Panels.rows,
		{
			id: "p-smaller", name: "Make an image or video smaller", about: "Select a file and press Ctrl O", symbol: "compress",
			stay: "files"
		},
		// What the control centre holds, by name
		{ id: "s-wifi", name: "Wi-Fi", about: "Networks nearby", words: ["wifi", "internet"], symbol: "wifi", stay: "links" },
		{ id: "s-bluetooth", name: "Bluetooth", about: "Headphones, keyboards and so on", symbol: "bluetooth", stay: "links" },
		{
			id: "s-sound", name: "Volume and microphone", about: "And every program by itself", words: ["mute", "loud"],
			symbol: "volume_up", stay: "sound"
		},
		{ id: "s-brightness", name: "Brightness", about: "In the control centre", symbol: "brightness_6", stay: "control" },
		{
			id: "s-awake", name: Idle.awake ? "Let the screen sleep" : "Keep awake", about: "No dark screen, no lock; Super+Ctrl+Z",
			symbol: "coffee", run: () => Idle.keep("")
		},
		{
			id: "s-quiet", name: Notices.quiet ? "Notices back on" : "Do not disturb", symbol: "do_not_disturb_on",
			words: ["do not disturb", "dnd"],
			about: Notices.quiet ? "Do not disturb is on" + (Notices.term ? " " + Notices.term : "") : "Until you turn it off",
			run: () => Notices.hush(!Notices.quiet, 0)
		},
		{
			id: "s-quiet-hour", name: "Do not disturb for an hour", symbol: "do_not_disturb_on", about: "Then notices show again",
			run: () => Notices.hushFor(1)
		},
		{
			id: "s-quiet-tomorrow", name: "Do not disturb until tomorrow", symbol: "do_not_disturb_on", about: "Until 7 in the morning",
			run: () => Notices.hushFor(2)
		},
		{
			id: "s-side", name: Desk.rail ? "Bar on top" : "Bar on the left", about: "Super+Shift+B", symbol: "side_navigation",
			run: () => Desk.toggleRail()
		},
		{
			id: "s-motion", name: Water.reduced ? "More motion" : "Less motion", symbol: "animation",
			run: () => Memory.put("calm", !Water.reduced)
		},
		{
			id: "s-enaga", name: Enaga.on ? "No Enaga on the desktop" : "Enaga on the desktop",
			about: "The small bird, where there is nothing to do", symbol: "raven", run: () => Enaga.choose(!Enaga.on)
		},
		...(
			Without.out("living-wallpapers") ? []
			: [{
				id: "s-living", name: Living.enabled ? "Still wallpapers" : "Living wallpapers", about: "Super+Ctrl+Shift+W",
				symbol: "landscape", run: () => Living.toggle()
			}]
		),
		...[
			["cream", "Sounds: cream", "Creamy water, round and quiet", "water_drop"],
			["drop", "Sounds: drop", "Clear water, brighter, for small speakers", "opacity"],
			["dew", "Sounds: dew", "Like cream, single drops, and nothing slides", "grain"],
			["off", "Sounds off", "None, wherever you go", "volume_off"]
		].map(([to, name, about, symbol]) => ({
			id: "s-sounds-" + to, name: name, about: Sounds.set === to ? "Now" : about + "; Super+Ctrl+Shift+S for the next",
			symbol: symbol, run: () => Sounds.choose(to)
		})),
		{
			id: "s-water", name: Typing.chosen ? "Fluid while typing: off" : "Fluid while typing",
			about: Theme.label(Typing.waits) || "Super+Ctrl+Shift+T; draws all the time, so not on battery", symbol: "water_drop",
			run: () => Typing.toggle()
		},
		...(
			Typing.step < 2
				? [{
					id: "s-water-more", name: "Stronger fluid while typing", about: "Now " + Typing.strength, symbol: "opacity",
					run: () => Typing.change(1)
				}]
			: []
		),
		...(
			Typing.step > 0
				? [{
					id: "s-water-less", name: "Quieter fluid while typing", about: "Now " + Typing.strength, symbol: "opacity",
					run: () => Typing.change(-1)
				}]
			: []
		),
		{ id: "s-forget", name: "Forget which panels, programs and emoji I use", about: "", symbol: "clear_all", danger: "forget all three", run: () => {
			Memory.put("used", {});
			Memory.put("opened", {});
		} },
		{
			id: "s-again", name: "Start the island again", about: "Load widgets and panels of your own", symbol: "restart_alt",
			run: () => Qt.quit()
		},
		...Theme.all.map(
			t => ({
				id: "t-" + t.name, name: "Theme: " + t.label, symbol: t.light ? "light_mode" : "dark_mode", changes: ["watari", "theme", t.name]
			})
		),
		...Theme.names.map(
			n => ({
				id: "a-" + n, name: "Accent: " + Theme.called(n), about: Theme.wears === n ? "Now" : "Super+Ctrl+A for the next",
				symbol: "palette", run: () => Theme.chooseAccent(n)
			})
		),
		{
			id: "a-theme", name: "Accent: the theme’s own",
			about: Theme.choice === "theme" ? "Now" : Theme.called(Theme.nearest(Theme.own)), symbol: "palette",
			run: () => Theme.chooseAccent("theme")
		},
		{
			id: "a-wallpaper", name: "Accent from the wallpaper", about: Theme.choice === "wallpaper" ? "Now" : "The colour nearest it",
			symbol: "palette", run: () => Theme.chooseAccent("wallpaper")
		},
		...Pointers.styles.map(
			([to, name]) => ({
				id: "m-" + to, name: "Pointer: " + name, about: Pointers.choice === to ? "Now" : "Super+Ctrl+Shift+P for the next",
				symbol: "arrow_selector_tool", run: () => Pointers.choose(to)
			})
		),
		{
			id: "t-toggle", name: "Dark or light, the other one", about: "The same theme", symbol: "contrast",
			changes: ["watari", "theme", "toggle"]
		},
		{
			id: "t-follow", name: "Theme follows the time of day", about: "On or off", symbol: "schedule",
			run: exec(["sh", "-c", "watari theme follow | grep -q on && watari theme follow off || watari theme follow on"])
		},
		// watari
		...Desk.shown.filter(d => d.name !== Desk.kind).map(
			({ name: d, title }) => ({
				id: "f-to-" + d, name: "Move to " + title, about: "The windows come along", symbol: "flip_to_front", changes: ["watari", "to", d]
			})
		),
		...(
			Desk.kind !== "niri" && !Without.out("niri")
				? [{ id: "f-show-niri", name: "niri, live over this desktop", symbol: "picture_in_picture", run: watari("show", "niri") }]
			: []
		),
		{ id: "f-next", name: "Next wallpaper", symbol: "imagesearch_roller", run: watari("wallpaper", "next") },
		{ id: "f-previous", name: "Previous wallpaper", symbol: "imagesearch_roller", run: watari("wallpaper", "previous") },
		{ id: "f-random", name: "Any wallpaper", symbol: "shuffle", run: watari("wallpaper", "random") },
		...["fish", "nu", "zsh", "bash"].map(
			sh => ({ id: "f-shell-" + sh, name: "Terminal opens with " + sh, symbol: "terminal", run: watari("shell", sh) })
		),
		// xmonad keeps its own scratchpads, on their keys.
		...(Desk.kind !== "xmonad" ? [
			{
				id: "f-quick", name: "Quick commands", about: "A small terminal that comes and goes", symbol: "terminal",
				run: watari("scratch", "quick.commands")
			}
		] : []),
		// Deep focus
		{
			id: "f-focus", name: "Deep focus", about: "This window alone, the rest away; Super+Ctrl+F", symbol: "center_focus_strong",
			run: watari("focus", "toggle")
		},
		{ id: "f-adjust", name: "Adjust deep focus", about: "Window size, blur and grain", symbol: "tune", stay: "adjust" },
		{
			id: "f-focus-big", name: "Deep focus bigger", about: "Now " + Math.round(Focus.size * 100) + "%", symbol: "zoom_in",
			run: watari("focus", "size", "+10")
		},
		{
			id: "f-focus-small", name: "Deep focus smaller", about: "Now " + Math.round(Focus.size * 100) + "%", symbol: "zoom_out",
			run: watari("focus", "size", "-10")
		},
		{
			id: "f-focus-soft", name: "Deep focus: softer behind", about: "Blur " + Math.round(Focus.blur * 100) + "%", symbol: "blur_on",
			run: watari("focus", "blur", "+20")
		},
		{
			id: "f-focus-sharp", name: "Deep focus: sharper behind", about: "Blur " + Math.round(Focus.blur * 100) + "%",
			symbol: "blur_off", run: watari("focus", "blur", "-20")
		},
		{
			id: "f-focus-grain", name: "Deep focus: more grain", about: "Grain " + Math.round(Focus.grain * 100) + "%", symbol: "grain",
			run: watari("focus", "grain", "+15")
		},
		{
			id: "f-focus-clean", name: "Deep focus: less grain", about: "Grain " + Math.round(Focus.grain * 100) + "%", symbol: "deblur",
			run: watari("focus", "grain", "-15")
		},
		{
			id: "f-reload", name: Desk.kind === "xmonad" ? "Restart xmonad" : "Read the desktop’s settings again",
			about: Desk.kind === "xmonad" ? "The windows stay" : "", symbol: "refresh", run: watari("reload")
		},
		{
			id: "f-close-ws", name: "Close every window on this workspace", symbol: "close", danger: "close them all",
			run: watari("close", "workspace")
		},
		// setup.sh, in a terminal of its own
		...(
			repo ? ["packages", "minato", "watari", "utakata", "rokoku", "dotfiles", "xmonad", "keys", "login"].map(
				step => ({
					id: "setup-" + step, name: "setup.sh " + step, about: "In a terminal", symbol: "build",
					run: inTerminal('cd -- "$1" && ./setup.sh "$2"', repo, step)
				})
			)
			: []
		),
		// The machine
		{ id: "m-lock", name: "Lock the screen", symbol: "lock", run: exec([Desk.home + "/scripts/lock.sh"]) },
		{
			id: "m-area", name: "Screenshot of a part", symbol: "screenshot_region",
			run: exec([Desk.home + "/scripts/screenshot.sh", "area"])
		},
		{
			id: "m-screen", name: "Screenshot of every screen", symbol: "screenshot_monitor",
			run: exec([Desk.home + "/scripts/screenshot.sh", "full"])
		},
		{
			id: "m-record", name: Recorder.on ? "Stop recording" : "Record the screen", about: "Super+Print", symbol: "screen_record",
			run: () => Recorder.toggle()
		},
		{ id: "m-sleep", name: "Sleep", symbol: "bedtime", run: exec([Desk.home + "/scripts/sleep.sh"]) },
		{
			id: "m-logout", name: "Log out", symbol: "logout", danger: "log out",
			run: exec(["sh", "-c", "watari quit || exec xmonad --stop"])
		},
		{ id: "m-reboot", name: "Restart the computer", symbol: "restart_alt", danger: "restart", run: exec(["systemctl", "reboot"]) },
		{
			id: "m-poweroff", name: "Shut down", words: ["turn off", "power off"], symbol: "power_settings_new", danger: "shut down",
			run: exec(["systemctl", "poweroff"])
		}
	].filter(c => !c.stay || Stream.has(c.stay) || Panels.has(c.stay))

	function start(entry) {
		Memory.use(entry.id);
		if (entry.runInTerminal)
			Desk.start(
				[Desk.home + "/scripts/terminal.sh", "--gtk-single-instance=false", "-e", ...entry.command],
				entry.workingDirectory || Desk.home
			);
		// Its own way of starting would open the window in the other of two desktops that share a session.
		else if (entry.id === "com.mitchellh.ghostty") Desk.start([Desk.home + "/scripts/terminal.sh"]);
		else Desk.start(entry.command, entry.workingDirectory);
	}
	function program(e) {
		return { name: e.name, about: e.genericName || e.comment, icon: e.icon, verb: "Open", run: () => start(e) };
	}
	// Pinned, a program stands first before anything is typed.
	readonly property var pins: Memory.data.pins ?? nobody
	readonly property var nobody: []
	function pin(id: string) { Memory.put("pins", pins.includes(id) ? pins.filter(p => p !== id) : [...pins, id]); }
	function moreOf(e): var {
		const on = pins.includes(e.id);
		return [
			{ id: "", name: "Open", symbol: "open_in_new", run: () => start(e) },
			{ id: "", name: on ? "Unpin" : "Pin", symbol: on ? "keep_off" : "keep", here: () => pin(e.id) },
			...e.actions.slice(0, 4).map(a => ({ id: "", name: a.name, symbol: "arrow_outward", run: () => Desk.start(a.command, e.workingDirectory) }))];
	}
	// What is looked through at every letter, its names ready to be compared (find.mjs). A row is made of the few that are shown.
	readonly property var programs: Array.from(DesktopEntries.applications.values)
	readonly property var programNames: Find.heap(
		programs.map(e => [e.name, e.genericName, ...e.keywords].map(n => Find.ready(n))), programs.map(e => e.id)
	)
	// The commands change with all kinds of things while this is closed: their names are made ready once it is open.
	readonly property var kept: ({ of: null, names: null })
	function doings(): var {
		if (kept.of !== commands) {
			kept.names = Find.heap(
				commands.map(c => [Find.ready(c.name), Find.ready(c.about)]), commands.map(c => c.id), commands.map(c => c.words)
			);
			kept.of = commands;
		}
		return kept.names;
	}
	// How often each was chosen. No binding: Memory.used() reads all that is remembered, and so would come round for whatever is.
	readonly property var uses: Memory.data.used ?? null
	property var worn: ({})
	onUsesChanged: { const all = {}; for (const id in uses ?? {}) all[id] = Memory.used(id); worn = all; }

	// Every row gets a score: how well it fits, and how often it was chosen.
	function doing(c) { return Object.assign({ verb: c.stay ? "Open" : "Do it" }, c); }
	function rated(rows, wish, weight: real): var {
		const all = Find.heap(rows.map(r => [Find.ready(r.name), Find.ready(r.about)]), rows.map(r => r.id));
		return Find.search(all, wish, { shares: [1, 0.6], used: worn, weight: weight }).map(
			f => ({ name: rows[f.at].name, score: f.score, row: () => rows[f.at] })
		);
	}
	function windowRow(w) {
		return {
			id: "", win: w.id, name: w.title || w.app, about: "Window on " + Desk.titled(w.wsName), end: Desk.titled(w.wsName), app: w.app,
			verb: "Go there", run: () => Desk.focusWindow(w.id), close: () => Desk.closeWindow(w.id)
		};
	}
	// A copy's row is made when it is first seen, not for all two hundred as they come.
	function copyText(c): string { if (c.low === undefined) c.low = Find.plain(c.text).toLowerCase(); return c.low; }
	function copyRow(c) { if (c && !c.row) c.row = copyMade(c); return c?.row ?? null; }
	function copyMade(c) {
		const it = Kinds.clip(c.text, c.format), [symbol, hue, what] = Kinds.CLIPS[it.kind];
		return {
			copy: c.id, name: it.title, about: c.size || it.about, text: c.text, format: c.format, kind: it.kind, what: what,
			symbol: symbol, hue: hue,
			colour: it.kind === "colour" ? Kinds.colour(c.text) : null,
			from: c.from, run: watari("clipboard", "copy", c.id) };
	}
	readonly property var got: asks.got
	onGotChanged: if (shown) {
		if (got?.wants === "rates" || got?.kind === "money") Rates.need();
		else if (got?.wants === "zone") Rates.needZone(got.zone);
	}
	function sumRows(got, said): var {
		if (!got) return [];
		if (got.wants) return [{
			name: got.wants === "zone" ? "Looking at the clock there…" : Rates.failed ? "No exchange rates yet"
				: "Asking what it is worth…",
			about: got.wants === "zone" ? "" : Rates.failed ? "The European Central Bank cannot be reached. Try again in a minute."
				: "The European Central Bank’s rates, once a day",
			symbol: "calculate", score: 1000 }];
		const plain = Kinds.copied(got);
		return [{
			name: plain, sum: got, line: said.words, verb: "Copy", symbol: "calculate", score: 1000,
			run: () => Copies.give(["--", plain], plain)
		}];
	}
	// They stay as they are while it closes: the window that was asked for is there by then, and would come in as a row.
	property var rows: []
	Binding on rows { when: root.shown; restoreMode: Binding.RestoreNone; value: root.fitting }
	readonly property var fitting: {
		const { text, said, typed, wish, view, got } = asks;
		if (view !== "list") return [];
		if (clipboard) return copies.filter(c => !typed || copyText(c).includes(wish.low));
		if (kind === "menu") {
			const all = Desk.menu.lines.map((l, i) => ({ name: l, at: i, score: typed ? Find.fit(l, typed) : 1, run: () => Desk.answer(l) }));
			return typed ? Find.best(all, 400) : all;
		}
		if (said.kind === "action") return Find.search(doings(), wish, { shares: [1, 0.6], used: worn, most: 60 }).map(f => doing(commands[f.at]));
		const sums = sumRows(got, said);
		if (said.kind === "sum") return sums;
		const found = Find.search(programNames, wish, { shares: [1, 0.7, 0.5], used: worn, most: typed ? 40 : 400 }).map(
			f => ({ name: programs[f.at].name, score: f.score, row: () => program(programs[f.at]) })
		);
		if (!typed) return found.map(r => r.row());
		found.push(...rated(Desk.windows.map(windowRow), wish, 0.9));
		found.push(
			...Find.search(doings(), wish, { shares: [1, 0.6], used: worn, least: 40 }).map(
				f => ({ name: commands[f.at].name, score: f.score, row: () => doing(commands[f.at]) })
			)
		);
		found.push(...rated(files, wish, 0.7));
		// Utakata has put them in order already, and the words may stand anywhere in one. Those for the letters before
		// stay until the new ones come, if they still can be meant.
		found.push(
			...notes.list.map(
				(n, i) => ({
					name: n.title || "(no title)", score: notes.words === typed || Find.fit(n.title, typed) > 0 ? 58 - i : 0,
					row: () => ({
						id: "", name: n.title || "(no title)", about: "Note", symbol: "sticky_note_2", hue: "yellow", verb: "Open",
						run: () => Utakata.open(n.id)
					})
				})
			)
		);
		// Among everything else, only an emoji whose name has the word.
		if (typed.length > 1)
			found.push(
				...Find.search(emojiNames, wish, { used: worn, least: 55, most: 3 }).map(
					f => ({ name: emojis[f.at].name, score: f.score * 0.5, row: () => Object.assign({ verb: "Copy" }, emojis[f.at]) })
				)
			);
		const top = [...sums, ...Find.best(found, 40).map(r => r.row())];
		const words = said.words;
		// In the middle of a sum nothing is missing: it waits, and a Return that came too soon does nothing.
		if (!top.length && Sums.begun(text, Rates.context)) top.push({ name: words, about: "", symbol: "calculate" });
		top.push({
			name: words, about: top.length ? "Search the web" : "Nothing here has that name. Look for it on the web.",
			symbol: "travel_explore", verb: "Search",
			run: () => Desk.start(["xdg-open", "https://duckduckgo.com/?q=" + encodeURIComponent(words)])
		});
		return top;
	}
	// The notes that were found, and for which words.
	property var notes: ({ words: "", list: [] })
	Connections { target: Utakata; function onFoundChanged() { root.notes = { words: root.typed, list: Utakata.found }; } }

	// --- Before anything is typed. Worked out when something changes, not when it opens.
	readonly property var often: {
		const some = programs.filter(e => pins.includes(e.id) || worn[e.id] > 0).sort(
			(a, b) => pins.includes(b.id) - pins.includes(a.id) || (worn[b.id] ?? 0) - (worn[a.id] ?? 0)
		).slice(0, 6);
		// The rest by name.
		for (const i of programNames.order) { if (some.length >= 6) break; if (!some.includes(programs[i])) some.push(programs[i]); }
		return some.map(e => Object.assign(program(e), { more: moreOf(e), known: pins.includes(e.id) || worn[e.id] > 0 }));
	}
	readonly property var widgets: Stream.list.map(
		w => ({ id: "p-" + w.name, name: w.title, about: w.about, symbol: w.symbol, stay: w.name })
	)
	// The one before first, and not the one in use: that is where one is already.
	property var others: []
	Binding on others {
		when: root.shown && root.kind === "launcher"
		restoreMode: Binding.RestoreNone
		value: {
			const at = id => { const i = Desk.recent.indexOf(id); return i < 0 ? 999 : i; };
			return Desk.windows.filter(w => !w.focus).sort((a, b) => at(a.id) - at(b.id)).slice(0, 3).map(root.windowRow);
		}
	}

	// --- Emoji: those used most, then every group; or those that fit, the best first.
	readonly property var emojis: emoji.map(
		e => ({
			id: "e-" + e.char, name: e.name, about: e.group, glyph: e.char,
			run: () => Copies.give(["--", e.char], e.char + "  " + e.name)
		})
	)
	readonly property var emojiNames: Find.heap(emoji.map(e => [Find.ready(e.name)]), emoji.map(e => "e-" + e.char))
	readonly property var emojiGroups: {
		const all = [];
		for (const e of emojis) {
			if (all[all.length - 1]?.name !== e.about) all.push({ name: e.about, list: [] });
			all[all.length - 1].list.push(e);
		}
		return all;
	}
	readonly property var emojiSheet: [
		{ name: "Often used", list: emojis.filter(e => worn[e.id] > 0).sort((a, b) => worn[b.id] - worn[a.id]).slice(0, 20) }, ...emojiGroups
	]
	readonly property var emojiShown: {
		const { view, typed, wish } = asks;
		if (view !== "emoji") return [];
		if (!typed) return emojiSheet;
		return [{ name: "Called “" + typed + "”", list: Find.search(emojiNames, wish, { used: worn, most: 60 }).map(f => emojis[f.at]) }];
	}
	FileView {
		id: emojiFile
		printErrors: false
		onLoaded: root.emoji = Find.emoji(text())
	}
	// Read and made ready ahead, while nothing moves. After a reload that may be when this one has gone.
	function readEmoji() { if (emojiFile?.path === "") emojiFile.path = Quickshell.env("ISLAND_EMOJI") || "/usr/share/unicode/emoji/emoji-test.txt"; }
	Component.onCompleted: Yutori.later(readEmoji, "launcher", true)
	SearchSession {
		awake: root.shown && root.kind === "launcher" && root.said.kind === "all" && root.typed.length > 1
		query: root.typed
		onResultsChanged: root.files = results.slice(0, 8).map(f => {
			const type = Kinds.file(f.ext);
			return {
				name: f.name, about: "~/" + f.folder, symbol: type.symbol, hue: type.hue, verb: "Open",
				run: () => Desk.start(["xdg-open", f.path])
			};
		})
	}
	Process {
		running: true
		command: ["sh", "-c", 'cd "$1" 2>/dev/null && cd "$(pwd -P)/../../../.." && [ -x setup.sh ] && pwd -P', "sh", Quickshell.shellDir]
		stdout: StdioCollector { onStreamFinished: root.repo = text.replace(/\n$/, "") }
	}

	// --- Choosing.
	readonly property var row: view === "first" ? first.row : view === "emoji" ? sheet.row
		: clipboard ? copyRow(rows[list.currentIndex]) : rows[list.currentIndex] ?? null
	// What the keys stand on now: the tile, cell or line of it.
	readonly property Item chosen: !row ? null : view === "first" ? first.stands : view === "emoji" ? sheet.stands : list.currentItem
	// Return was quicker than the clipboard could be read: it means the first there is.
	property bool eager: false
	// The second click of a double click is no yes to what was only just asked.
	function clicked(row) { if (!armed || Date.now() - armedAt > Application.styleHints.mouseDoubleClickInterval) choose(row); }
	function choose(row) {
		if (row?.here) { row.here(); first.back(); return; }
		if (!row && clipboard && reader.running) { eager = true; return; }
		if (!row?.run && !row?.stay && !row?.changes) return;
		if (Find.press(row, armed) === "ask") { armed = row.id; armedAt = Date.now(); return; }
		armed = "";
		// It stands still until it is gone, so that it was used counts only then: it may move its row.
		if (row.changes) { used = row.id; Desk.change(row.changes); return; }
		// The answer first: closing the menu without one says nothing was chosen.
		if (kind === "menu") { row.run(); Desk.close(); return; }
		if (row.stay) Panels.grow(root.chosen, row.stay); else Desk.close();
		// Only now, or the rows would change their order in sight.
		if (row.id) Memory.use(row.id);
		if (!row.stay) row.run();
	}
	property string used: ""
	// One copy is let go of: the second press does it, and the next one is chosen.
	function forget(row) {
		if (!row?.copy) return;
		if (armed !== "forget " + row.copy) { armed = "forget " + row.copy; return; }
		const at = list.currentIndex, below = String(rows[at + 1]?.id ?? "");
		Copies.run("forget", row.copy);
		// What had closed up above it does so above the next now.
		for (const g of parted) if (g.below === String(row.copy)) g.below = below;
		const gone = one.createObject(root, { row: row, below: below });
		gone.open.from(1);
		parted = [...parted, gone];
		forgetting = true;
		// The next is chosen while this one is still there, so that the light goes there from here.
		list.currentIndex = below ? at + 1 : Math.max(0, at - 1);
		copies = copies.filter(c => c.id !== row.copy);
		armed = "";
		list.currentIndex = Math.max(0, Math.min(at, rows.length - 1));
		forgetting = false;
	}
	// It could not: then it is still there, and says why.
	Connections {
		target: Copies
		enabled: root.shown && root.clipboard
		function onDone() {
			if (!Copies.wrong) return;
			tell.createObject(root, { app: "Island", title: "That copy is still kept", body: Copies.wrong });
			Copies.wrong = "";
			if (!reader.running) reader.read();
		}
	}
	Component { id: tell; Tell { } }
	// Its line closes up: until then its room lies above the copy that came after it, or below them all.
	property var parted: []
	property bool forgetting: false
	readonly property Component one: Component {
		QtObject {
			property var row: null
			property string below: ""
			readonly property Spring open: Spring { to: 0; feel: Water.calm; epsilon: 0.003; onSettled: Qt.callLater(root.closed) }
		}
	}
	function closed() { join(parted.filter(g => g.open.moving)); }
	function join(left: var) {
		if (left.length === parted.length) return;
		const out = parted.filter(g => !left.includes(g));
		parted = left;
		for (const g of out) g.destroy();
	}
	function step(by: int) { view === "first" ? first.step(by) : view === "emoji" ? sheet.step(by) : list.move(by); }
	function down(by: int) { view === "first" ? first.go(0, by) : view === "emoji" ? sheet.down(by) : list.move(by); }
	// False where there is nothing beside this one: the key is the line's then.
	function side(by: int): bool {
		if (view === "first") first.go(by, 0);
		else if (view === "emoji") sheet.step(by);
		else return false;
		return true;
	}
	function page(by: int) {
		if (view === "emoji") sheet.group(by);
		else if (view === "first") { if (by > 0) every = true; }
		else if (every && by < 0 && list.currentIndex === 0) every = false;
		else list.move(by * 7);
	}
	// Copies are told by their number, so that those that stay are the same lines. They are
	// taken here and not by a binding: the first is chosen once they are all there.
	readonly property var clips: { const of = {}; if (clipboard) for (const c of rows) of[c.id] = c; return of; }
	// Any other list goes by places. A line stays where it is and only what stands in it changes with a letter: making the
	// lines anew takes longer than a picture may. The first sixteen, as many as are made ahead
	// for a long list, are always there, without a height while nothing stands in them.
	ScriptModel { id: numbers }
	property int filled: 0
	function places(n: int): var { return Array.from({ length: Math.max(16, n) }, (_, i) => i); }
	readonly property var blank: ({ name: "" })
	onRowsChanged: {
		// The lines take their new heights first, or the list would make some for room that is taken.
		filled = rows.length; list.forceLayout();
		numbers.values = clipboard ? rows.map(c => String(c.id)) : places(rows.length);
		if (forgetting) return;
		join([]);
		// A command may be worded anew at any moment, as something it tells of has changed. What was asked stays asked, then.
		const asked = armed;
		if (!stand()) { list.currentIndex = 0; list.positionViewAtBeginning(); }
		armed = asked && rows[list.currentIndex]?.id === asked ? asked : "";
	}
	// Files and notes come a moment after the words, and a window may change its title: what
	// was chosen by hand stays chosen then, wherever it stands now. Other words begin anew.
	property var held: null
	function same(r): string { return r ? r.win ? "window " + r.win : r.id || r.name + "\n" + (r.about ?? "") : ""; }
	function hold() { held = clipboard || list.currentIndex < 1 ? null : { words: field.text, row: same(rows[list.currentIndex]) }; }
	function stand(): bool {
		const i = held && held.words === field.text ? rows.findIndex(r => same(r) === held.row) : -1;
		if (i < 0) { held = null; return false; }
		list.currentIndex = i;
		return true;
	}
	onKindChanged: fresh()
	onTypedChanged: Utakata.find(shown && kind === "launcher" && said.kind === "all" ? typed : "")
	// A script waits for its answer: closed without one is no answer.
	onShownChanged: {
		if (!shown) { armed = ""; Utakata.find(""); if (used) Memory.use(used); used = ""; return; }
		readEmoji();
		fresh();
	}
	// What was copied is not kept once this has gone from the screen, nor what was typed: it would be
	// looked for again whenever a window changes its title.
	// And the lights are back at the beginning, so that none of them runs there as it opens.
	onVisibleChanged: if (!visible) {
		every = false; field.clear();
		rows = []; copies = []; join([]); known = false; first.at = 0; sheet.at = 0; list.currentIndex = 0;
	}
	// The parts come in one after another, the way a wave runs along.
	Wave {
		id: come
		count: 10; on: true; gap: 0.006; feel: Water.snap
		onSettled: { root.looked = root.shown; if (root.shown && root.kind === "launcher") root.doings(); }
	}
	// Whether all of it has come in: what changes from then on is seen to change.
	property bool looked: false
	function fresh() {
		looked = false; held = null;
		armed = ""; every = false; eager = false;
		field.clear();
		first.at = 0; sheet.at = 0;
		list.currentIndex = 0;
		list.positionViewAtBeginning();
		if (!shown) return;
		come.again();
		if (clipboard || kind === "launcher") { if (reader.running) reader.again = true; else reader.read(); }
	}
	// Opened again before it had quite gone: still a fresh start.
	Connections { target: Desk; function onPanelChanged() { if (Desk.panel === root.kind) root.fresh(); } }

	// The list of what was copied stays in memory, and only while it is looked at.
	property bool known: false
	Process {
		id: reader
		property bool again: false
		property bool whole: false
		function read() {
			again = false;
			whole = root.clipboard;
			command = ["watari", "clipboard", "list", whole ? "200" : "3"];
			running = true;
		}
		stdout: StdioCollector { id: gave; waitForEnd: true }
		onExited: code => {
			const looks = root.shown && (root.clipboard || root.kind === "launcher");
			// Asked for the launcher, and now it is the clipboard's turn.
			if (looks && (again && root.clipboard !== whole)) { read(); return; }
			if (!looks) return;
			root.known = true;
			root.copies = (code ? [] : JSON.parse(gave.text)).map(({ id, text: what, from }) => {
				const image = /^\[\[ binary data .* (png|jpe?g|webp|bmp|gif) (\d+)x(\d+) \]\]$/i.exec(what);
				// Watari says "not known" where it did not see which program copied.
				return {
					id: id, from: from === "not known" ? "" : from, text: image ? image[1] + " picture" : what, format: image?.[1] ?? "",
					size: image ? image[2] + " × " + image[3] : ""
				};
			});
			if (root.eager) { root.eager = false; root.choose(root.clipboard ? root.copyRow(root.rows[0]) : root.rows[0]); }
		}
	}

	// --- The line to type in.
	Symbol {
		x: root.edge + 6; height: root.listTop - 4; size: 22; color: Theme.soft
		text: root.clipboard ? "content_paste" : root.view === "emoji" ? "mood" : root.kind === "menu" ? "list"
			: root.said.kind === "action" ? "bolt" : root.said.kind === "sum" ? "calculate" : "search"
	}
	TextInput {
		id: field
		x: root.edge + 42; width: parent.width - x - root.edge; height: root.listTop - 4
		verticalAlignment: TextInput.AlignVCenter
		color: Theme.text
		selectionColor: Theme.accent
		selectedTextColor: Theme.overAccent
		font {
			family: Theme.font
			pixelSize: Theme.type.title
			weight: Theme.fontWeight
			variableAxes: Theme.fontAxes
			letterSpacing: Theme.fontSpacing
		}
		clip: true; maximumLength: 400
		cursorDelegate: Rectangle { width: 2; radius: 1; color: Theme.accent; visible: field.activeFocus }
		onTextEdited: { root.every = false; root.armed = ""; }
		Label {
			// Beside the cursor, not under it.
			anchors { fill: parent; leftMargin: 4 }
			visible: !field.text && !field.preeditText
			color: Theme.faint
			font.pixelSize: Theme.type.title
			text: root.clipboard ? "Search what you copied" : root.kind === "emoji" ? "Find an emoji"
				: root.kind === "menu" ? (Desk.menu.prompt || "Choose one") : root.every ? "All programs" : "Open anything"
		}
		Keys.onPressed: e => {
			const ctrl = e.modifiers & Qt.ControlModifier, shift = e.modifiers & Qt.ShiftModifier,
				enter = e.key === Qt.Key_Return || e.key === Qt.Key_Enter;
			e.accepted = true;
			if (e.key === Qt.Key_Escape) {
				if (root.view === "first" && first.asked) first.back();
				else if (root.armed) root.armed = "";
				else if (root.every) root.every = false;
				else Desk.close();
			}
			else if (ctrl && e.key === Qt.Key_D && root.clipboard) { if (!e.isAutoRepeat) root.forget(root.row); }
			else if (ctrl && e.key === Qt.Key_E && root.clipboard) { if (!e.isAutoRepeat) Copies.open(root.row?.from ?? ""); }
			else if (ctrl && e.key === Qt.Key_O && root.clipboard) { if (!e.isAutoRepeat) copied.compact(); }
			else if (enter && ctrl && root.clipboard) { if (copied.open()) Desk.close(); }
			else if (enter) { if (!e.isAutoRepeat) root.choose(root.row); }
			else if (shift && root.clipboard && (e.key === Qt.Key_Down || e.key === Qt.Key_Up))
				copied.scrollBy(e.key === Qt.Key_Down ? 1 : -1);
			else if (ctrl && e.key === Qt.Key_M && root.view === "first") first.ask(first.at);
			else if (e.key === Qt.Key_Tab) root.step(1);
			else if (e.key === Qt.Key_Backtab) root.step(-1);
			else if (e.key === Qt.Key_Down || (ctrl && (e.key === Qt.Key_N || e.key === Qt.Key_J))) root.down(1);
			else if (e.key === Qt.Key_Up || (ctrl && (e.key === Qt.Key_P || e.key === Qt.Key_K))) root.down(-1);
			else if (!ctrl && !shift && (e.key === Qt.Key_Left || e.key === Qt.Key_Right))
				e.accepted = root.side(e.key === Qt.Key_Right ? 1 : -1);
			else if (e.key === Qt.Key_PageDown) root.page(1);
			else if (e.key === Qt.Key_PageUp) root.page(-1);
			else e.accepted = false;
		}
	}

	// --- What there is to choose from. What typing brings is there at once, and only its light
	// is still on the way, from what was chosen before. The first view comes back softly.
	Resting { id: pointer }
	property string was: "first"
	onViewChanged: {
		if (shown && view === "list" && was === "first" && first.spot && !Water.reduced) {
			origin.of = first.spot; origin.lit = true;
			Qt.callLater(() => Qt.callLater(root.leave));
		}
		written = shown && view === "list" && was === "first" ? 2 : 999;
		was = view;
	}
	// As the list takes the place of the first view its lines are written over a few pictures, the best first: all of them
	// in one take longer than that lasts.
	property int written: 999
	FrameAnimation { running: root.written < 999; onTriggered: root.written = root.written < 12 ? root.written + 3 : 999 }
	function leave() { origin.lit = false; }
	component View: Item {
		id: view
		property string name
		readonly property bool on: root.view === name
		x: root.edge; y: root.listTop; width: root.implicitWidth - 2 * root.edge
		visible: on; enabled: on
		opacity: name === "first" ? there.value : 1
		Spring { id: there; to: view.on ? 1 : 0; feel: view.on ? Water.still : [0.09, 0]; epsilon: 0.004; enabled: root.shown }
	}
	View {
		name: "first"
		First {
			id: first
			width: 720 - 2 * root.edge
			programs: root.often; wins: root.others; widgets: root.widgets
			copies: root.kind === "launcher" ? root.copies.slice(0, 3).map(root.copyRow) : []
			live: root.shown && root.looked
			none: root.known && !root.copies.length
			came: [come.values[0], come.values[2], come.values[4], come.values[6]]
			onChosen: root.choose(row)
			onEvery: { root.every = true; field.forceActiveFocus(); }
		}
	}
	View {
		name: "emoji"
		Emoji {
			id: sheet
			width: 720 - 2 * root.edge
			live: root.shown && root.view === "emoji"
			groups: root.emojiShown; words: root.typed
			came: come.values[1] ?? 1
			onChosen: root.choose(row)
		}
	}
	View {
		name: "list"
		height: root.implicitHeight - root.listTop - root.foot
		ListView {
			id: list
			x: root.clipboard ? 0 : -8; width: root.clipboard ? 376 : parent.width + 16; height: parent.height
			clip: true
			model: numbers
			reuseItems: true
			footer: Parted { width: list.width; of: root.parted.filter(g => !g.below) }
			boundsBehavior: Flickable.DragAndOvershootBounds
			// Where the light of the first view was, for the moment in which the list comes.
			Item {
				id: origin
				property var of: null
				property bool lit: false
				x: (of?.x ?? 0) - list.x; y: (of?.y ?? 0) + list.contentY; width: of?.w ?? 0; height: of?.h ?? 0
			}
			// Only while it is seen: this list is always there, and its rows change behind one's back.
			Honey {
				z: -1 // a list puts its rows below what else lies in it
				under: !visible || list.currentItem?.warns ? null : origin.lit && list.currentItem ? origin : list.currentItem?.seat ?? null
				colour: Theme.picked
				hero: true
				radius: Theme.round.card
			}
			onCurrentIndexChanged: { root.armed = ""; positionViewAtIndex(currentIndex, ListView.Contain); }
			function move(by: int) {
				const n = root.rows.length;
				if (n)
					currentIndex = Math.abs(by) === 1 ? (currentIndex + by + n) % n : Math.max(0, Math.min(n - 1, currentIndex + by));
				root.hold();
			}
			delegate: Line {
				kind: root.kind
				there: root.clipboard || modelData < root.filled
				row: root.clipboard ? root.copyRow(root.clips[modelData]) ?? root.blank
					: modelData < root.written ? root.rows[modelData] ?? root.blank : root.blank
				parted: root.parted.length ? root.parted.filter(g => g.below === modelData) : []
				large: root.large && index === 0
				came: come.values[Math.min(9, index)] ?? 1
				asking: !!row.danger && root.armed === row.id
				leaving: !!row.copy && root.armed === "forget " + row.copy
				onLooked: at => { if (pointer.stirred(at)) { list.currentIndex = index; root.hold(); } }
				onChosen: root.clicked(row)
			}
		}
		Copied {
			id: copied
			visible: root.clipboard && has.value > 0.01
			x: 390; width: parent.width - x; height: parent.height
			live: root.shown && root.clipboard
			Binding on row { when: !root.forgetting; restoreMode: Binding.RestoreNone; value: root.clipboard ? root.row : null }
			opacity: (come.values[2] ?? 1) * has.value
			onFinished: Desk.close()
			Spring { id: has; to: copied.row ? 1 : 0; feel: to ? Water.still : [0.12, 0]; epsilon: 0.004 }
		}
		Nothing {
			readonly property var says: root.clipboard ? (!root.known ? ["", "", ""]
					: root.copies.length
						? [
							"content_paste_search", "Nothing copied has “" + root.typed + "” in it",
							"Only the beginning of each is looked through."
						]
					: ["content_paste", "Nothing copied yet", "Copy something, and from then on it is kept here. Passwords are left out,\nand so are the programs you choose with Ctrl E."])
				: root.kind === "menu" ? !Desk.menu.lines.length
					? ["list", "Nothing to choose from", "The script that asked gave no lines."]
					: ["list", "No line has that in it", "Delete a letter or two."]
				: root.said.kind === "sum"
					? [
						"calculate", root.said.words ? "Not a sum yet" : "Write a sum",
						"18% of 64,   5 km in miles,   30 usd in eur,   15:00 in tokyo"
					]
				: root.said.kind === "action"
					? ["bolt", "No command is called that", "Try one of these words: theme, accent, wallpaper, record, focus, lock."]
				: ["apps", "No programs", "Install one, and it shows up here."]
			// It comes softly, and makes room at once for the first line there is.
			there: root.bare && says[1] !== ""
			visible: there
			anchors.horizontalCenter: parent.horizontalCenter; y: root.clipboard ? 100 : 22; room: 480
			symbol: says[0]; title: says[1]; text: says[2]
		}
	}

	function begin(sign: string) { field.text = sign; field.forceActiveFocus(); }
	Hints {
		// What they go by. The rows change with every letter, these seldom do, and only then are the hints written anew.
		readonly property bool any: root.row !== null
		readonly property bool several: root.rows.length > 1
		readonly property bool calls: root.typed !== ""
		readonly property string does: root.row?.run || root.row?.stay || root.row?.changes ? root.row.verb || "Choose" : ""
		anchors.horizontalCenter: parent.horizontalCenter
		y: root.implicitHeight - 32
		room: root.implicitWidth - 2 * root.edge
		keys: root.view === "first" ? [
			["← ↑ ↓ →", "Choose"], ["Enter", "Open"], ["Ctrl M", "More"], [">", "Commands", () => root.begin(">")],
			["=", "Sums", () => root.begin("=")], [":", "Emoji", () => root.begin(":")],
			["Esc", first.asked ? "Back" : "Close", () => {
				if (first.asked) first.back();
				else Desk.close();
			}]
		]
			: root.view === "emoji"
				? [
					...(any ? [["← ↑ ↓ →", "Choose"], ...(calls ? [] : [["PgDn", "Next group"]]), ["Enter", "Copy"]] : []),
					["Esc", "Close", () => Desk.close()]
				]
			: root.clipboard ? [
				...(any ? [["↑ ↓", "Choose"], ["Enter", "Copy"]] : []), ...(copied.address ? [["Ctrl Enter", "Open"]] : []),
				...(copied.longer ? [["Shift ↑ ↓", "Read on"]] : []),
				...(any ? [["Ctrl D", "Forget", () => root.forget(root.row)]] : []),
				["Ctrl E", "Leave out a program", () => Copies.open(root.row?.from ?? "")],
				["Esc", root.armed ? "Back" : "Close", () => {
					if (root.armed) root.armed = "";
					else Desk.close();
				}]
			]
			: [
				...(several ? [["↑ ↓", "Choose"]] : []),
				...(does ? [["Enter", does]] : []),
				["Esc", root.armed || root.every ? "Back" : "Close", () => {
					if (root.armed) root.armed = "";
					else if (root.every) root.every = false;
					else Desk.close();
				}]
			]
	}
}
