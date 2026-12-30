pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// What the desktop says about itself, and what it is told: xmonad directly, niri
// and Hyprland through "watari bridge", which speaks the same words.
Singleton {
	id: root

	readonly property string runtime: Quickshell.env("XDG_RUNTIME_DIR")
	readonly property string home: Quickshell.env("HOME")

	// Which desktop this runs on, and whether that one is a guest in another.
	readonly property string kind: Quickshell.env("WATARI_DESK") || "xmonad"
	readonly property var desks: [
		{ name: "xmonad", title: "xmonad", about: "Tiles, on our own Minato", hue: "mauve" },
		{ name: "niri", title: "niri", about: "An endless strip", hue: "peach" },
		{ name: "hyprland", title: "Hyprland", about: "Tiles with a lot of show", hue: "sky" }
	]
	// Those to choose from: without what is left out, but always with the one that is here.
	readonly property var shown: desks.filter(d => d.name === kind || !Without.out(d.name))
	// There is no other to go to: then nothing leads there, and the panel of the desktops says how to add one.
	readonly property bool alone: shown.length < 2
	readonly property var its: desks.find(d => d.name === kind) ?? null
	readonly property string called: its?.title ?? kind
	// Which of the three are installed, once Watari has said so.
	property var installed: []
	onShownChanged: count()
	function count() { lists.running = true; }
	Process {
		id: lists
		running: true
		command: ["watari", "list"]
		stdout: StdioCollector {
			onStreamFinished: root.installed = text.split("\n").filter(l => l && !l.includes("not installed")).map(l => l.split(" ")[1])
		}
	}
	readonly property bool live: !!Quickshell.env("WATARI_LIVE")
	readonly property string display: Quickshell.env("WAYLAND_DISPLAY").replace(/\//g, "_")
	readonly property string desk: kind === "xmonad" ? runtime + "/xmonad/_DESK" : runtime + "/watari/desk-" + display
	readonly property string words: kind === "xmonad" ? runtime + "/xmonad/_ISLAND" : runtime + "/watari/ui-" + display
	readonly property string door: kind === "xmonad" ? runtime + "/xmonad-river-" + display + ".sock"
		: runtime + "/watari/bridge-" + display + ".sock"

	property var screens: []
	property int focus: 0
	property var ws: []
	property string layout: ""
	// The keyboard's layout in use, in short ("de"), where the desktop says so.
	property string keyboard: ""
	// The layout's name for a moment after it changes, or the pointer's: `flashOf` says which.
	property string flash: ""
	property string flashOf: "layout"
	Timer { id: unflash; interval: 1400; onTriggered: root.flash = "" }
	function shout(name: string, of = "layout") { if (!name || name === "Scroll") return; flashOf = of; flash = name; unflash.restart(); }
	onLayoutChanged: if (ready) shout(layout.split(" ")[0])
	property bool ready: false
	readonly property var here: screens[focus] ?? null
	readonly property var windows: [].concat(...ws.map((w, i) => w.wins.map(x => Object.assign({ ws: i, wsName: w.name }, x))))
	// The windows of a workspace that can be seen on it. Those put away (Super+-) are still in its list,
	// with the place they had, but hide nothing.
	function seen(i: int): var { return (ws[i]?.wins ?? []).filter(w => !w.min); }
	// A workspace's name as a title: its config writes it small.
	function titled(name: string): string { return name.replace(/^./, c => c.toUpperCase()); }
	readonly property var active: windows.find(w => w.focus) ?? null

	// What the island shows, and on which screen. "" is the pill.
	property string panel: ""
	// The layer of a panel that has one of its own ("over" in Panels.qml), while it is there.
	property var over: null
	property string interfaceName: ""
	property string weatherView: ""
	property var recent: []
	onActiveChanged: {
		if (!active) return;
		// Two that opened in one moment: the first had the keyboard too, only nobody here saw it.
		const missed = windows.filter(w => w.ws === active.ws && w.id !== active.id && !recent.includes(w.id)).map(w => w.id).reverse();
		if (recent[0] !== active.id || missed.length)
			recent = [active.id, ...missed, ...recent.filter(id => id !== active.id)].slice(0,120);
	}
	readonly property bool rail: Memory.data.side === "left"
	function toggleRail() { Memory.put("side", rail ? "top" : "left"); }
	function reserve() { if (ready && kind === "xmonad") send("_ISLAND_RAIL " + (rail ? 1 : 0)); }
	onRailChanged: reserve()
	onReadyChanged: reserve()
	// xmonad has restarted. What it was told just before may be lost, as it answers before it acts.
	property real since: 0
	signal returned()
	onReturned: reserve()
	property bool hidden: false
	// Watari is about to go to another desktop: see Curtain.qml.
	property bool curtain: false
	// Something in the open panel still flows to its place, as after a click: the picture waits for that.
	property bool pours: false
	// How many screens a curtain is drawn on now; 0 once every one has lifted.
	property int covered: 0
	onCoveredChanged: Theme.covered = covered > 0
	// Asked for by a key: things the panel that is open may act on.
	signal again()
	// What is tucked away in the bar comes out, or goes back.
	signal unfold()

	// A screen that is just going is null for whoever was on it.
	function on(screen: ShellScreen): var {
		if (!screen) return null;
		return screens.find(s => s.x === screen.x && s.y === screen.y) ?? null;
	}
	function isHere(screen: ShellScreen): bool {
		if (!screen) return false;
		return here ? here.x === screen.x && here.y === screen.y : screen === Quickshell.screens[0];
	}

	// Pressed where no window is: on the bar, or on the wallpaper. That screen is the one in use from then on, at once,
	// so that what the click opens opens there. What is open on another closes, as with a click beside it.
	function look(screen: ShellScreen) {
		const n = screen ? screens.findIndex(s => s.x === screen.x && s.y === screen.y) : -1;
		if (n < 0 || n === focus) return;
		close();
		focus = n;
		view(screens[n].ws);
	}

	// Lines a script asked to choose from (menu.sh), and where the answer goes.
	property var menu: ({ lines: [], prompt: "", reply: "" })
	function choices(file: string, prompt: string, reply: string) {
		answer("");
		menu = { lines: [], prompt: prompt, reply: reply };
		reading.command = ["cat", "--", file];
		reading.running = true;
	}
	Process {
		id: reading
		stdout: StdioCollector {
			waitForEnd: true
			onStreamFinished: {
				root.menu = Object.assign({}, root.menu, { lines: text.split("\n").filter(l => l !== "") });
				root.panel = "menu";
			}
		}
	}
	// Once, and an empty one when the panel closes or gives way to another.
	function answer(text: string) {
		const to = menu.reply;
		if (!to) return;
		menu = Object.assign({}, menu, { reply: "" });
		Quickshell.execDetached(["sh", "-c", 'printf "%s\n" "$1" | timeout 5 tee "$2" >/dev/null', "sh", text, to]);
	}
	onPanelChanged: { if (panel !== "menu") answer(""); gone(); }
	// One that somebody has hidden: what leads there closes the island, or it would
	// be open with nothing in it, and keep the keyboard.
	function gone() { if (panel && !Stream.has(panel) && !Panels.has(panel)) close(); }

	function open(said: string) {
		const name = Stream.named(said);
		// A name nobody has would open an empty island that keeps the keyboard.
		if (!Stream.has(name) && !Panels.has(name)) { console.warn("nothing is called", name, "(Stream.qml, Panels.qml)"); return; }
		if (panel === name && Panels.about(name)?.again) again();
		else panel = panel === name ? "" : name;
	}
	function close() { panel = ""; }
	// Opens a program, an address or a file, also from the launcher. How the island's own memory is given back
	// (~/scripts/shell.sh, MALLOC_CONF) is the island's business: no program is to inherit it.
	function start(words: var, folder: var) {
		Quickshell.execDetached(
			Object.assign(
				{ command: ["sh", "-c", says, "sh", ...words], environment: { MALLOC_CONF: null } },
				folder ? { workingDirectory: folder } : {}
			)
		);
	}
	// What did not open is said. xdg-open waits for some programs: one that ends badly later did open.
	readonly property string says: `
		sorry() { notify-send -a Kazahana -- "$1" "$2"; }
		case $1 in
		xdg-open)
			# A .desktop file starts a program, and one that came from somewhere may look like a document.
			case $(printf %s "$2" | tr '[:upper:]' '[:lower:]') in
			http://* | https://*) ;;
			*.desktop) [ -d "$2" ] || { sorry "$(basename -- "$2") was not opened" "It is no document: it starts a program."; exit; } ;;
			esac
			from=$(date +%s); "$@" && exit; [ $(($(date +%s) - from)) -lt 5 ] || exit
			case $2 in
			http*) sorry "No page was opened" "No browser is installed yet, or it did not start." ;;
			*) if [ -e "$2" ]; then sorry "$(basename -- "$2") did not open" "No program here opens this kind of file."
				else sorry "$(basename -- "$2") did not open" "It is not there any more."; fi ;;
			esac ;;
		*) command -v -- "$1" >/dev/null || { sorry "It did not start" "$(basename -- "$1") is not installed."; exit; }
			exec "$@" ;;
		esac`
	function run(words: list<string>) { close(); start(words); }
	// Something that changes the whole screen under a picture of it: another desktop, another theme.
	// The panel it was chosen in stands still until the picture lies over it, and is gone then. Were
	// it closing, the picture would show it half closed, and further out than it last was.
	readonly property bool changing: changes.running && panel !== "" && panel === changes.from
	signal away()
	function change(words: list<string>) {
		if (changes.running) { run(words); return; }
		changes.from = panel;
		changes.command = words;
		changes.running = true;
	}
	function covers() { if (changing || leaves) { close(); away(); } leaves = ""; }
	// The desktop one is on the way to. The card it was chosen in says so, and without the card a drop below the
	// island (Bar.qml). Watari takes its picture, which stands until the other desktop is there, once that can be read.
	property string leaves: ""
	property bool asked: false
	property bool signed: false
	onLeavesChanged: if (!leaves) asked = signed = false
	// Where that is said, on all screens together, and whether nothing but the windows was to be seen before: the
	// bar knows (Bar.qml). Watari hears it, for a window may only glide as its picture without a card in it.
	property bool clear: false
	property bool bare: false
	property rect sign
	function leaving(to: string) {
		bare = to !== "" && clear;
		if (to && panel && panel !== "desktops") close();
		leaves = to;
		asked = to !== "";
	}
	// Nothing came of it, and nobody said so.
	Timer { running: root.leaves !== ""; interval: 8000 * (Number(Quickshell.env("WATARI_SLOW")) || 1); onTriggered: root.leaves = "" }
	Socket {
		path: root.runtime + "/watari/leaves.sock"
		connected: root.asked
		// The first at once, the other when it can be read.
		readonly property bool there: connected && root.signed
		function say(line: string) { write(line + "\n"); flush(); }
		onConnectedChanged: if (connected) say(root.bare ? "bare" : "over")
		onThereChanged: if (there) Qt.callLater(() => say([root.sign.x, root.sign.y, root.sign.width, root.sign.height].map(Math.round).join(" ")))
		onError: {}
	}
	// The curtain of this screen has drawn the picture (Curtain.qml).
	function stood(screen: ShellScreen) { if (isHere(screen)) covers(); }
	Process {
		id: changes
		property string from: ""
		environment: ({ MALLOC_CONF: null })
		// It changed nothing, or there was no picture.
		onExited: { root.leaves = ""; if (root.panel === from) root.close(); }
	}

	function view(n: int) { send("_NET_CURRENT_DESKTOP " + n); }
	function focusWindow(id) { send("_NET_ACTIVE_WINDOW " + id + " 2"); }
	function closeWindow(id) { send("_NET_CLOSE_WINDOW " + id); }
	function moveWindow(id, n: int) { send("_NET_WM_DESKTOP " + id + " " + n); }

	// One message, one connection: that is how xmonad's socket works.
	function send(text: string) { ask("command " + text); }
	function ask(line: string) { call.createObject(root, { line: line }); }

	Component {
		id: call
		Socket {
			id: socket
			property string line
			path: root.door
			connected: true
			onConnectedChanged: {
				if (connected) { write(line + "\n"); flush(); }
				else Qt.callLater(destroy);
			}
			onError: Qt.callLater(destroy)
			parser: SplitParser { onRead: socket.connected = false }
		}
	}

	function read(text: string) {
		if (!text) return;
		let d;
		try { d = JSON.parse(text); } catch (e) { return; }
		// Only what changed, so that nothing is drawn again for nothing.
		if (JSON.stringify(d.screens) !== JSON.stringify(screens)) screens = d.screens;
		focus = d.focus;
		layout = d.layout;
		keyboard = d.keyboard ?? "";
		ready = true;
		const again = since > 0 && d.since !== since;
		since = d.since ?? 0;
		if (again) returned();
		if (JSON.stringify(d.ws) !== JSON.stringify(ws)) {
			const before = windows, old = active;
			ws = d.ws;
			Carry.changed(old, active, before);
		}
	}

	Watched {
		path: root.desk
		onLoaded: root.read(text())
	}

	// Keys that were pressed, the last few, each on its line with its moment:
	// "launcher @1700000000000". Two close together are both there.
	// Only the island hears them (shell.qml). Uneri and the lock are programs of their own with this in them too:
	// one key would mute and unmute, and take two screenshots.
	property bool hears: false
	Watched {
		property double last: 0
		property double born: 0
		Component.onCompleted: if (!born) born = Date.now()
		path: root.hears ? root.words : ""
		onLoaded: {
			// The first reading may come before this is complete, so it is noted here.
			if (!born) born = Date.now();
			for (const said of text().split("\n")) {
				const at = said.lastIndexOf(" @"), then = Number(said.slice(at + 2)), age = Date.now() - then;
				if (at < 0 || !(then > last)) continue;
				last = then;
				// One from before this island is only meant for it if it is fresh.
				if (age < 2000 || then > born && age < 10000) root.key(said.slice(0, at).split(" "));
			}
		}
	}

	// Hyper, which is Caps Lock held, is down alone: Moves.qml shows its letters.
	property bool hyper: false

	// Every word it knows besides them: nothing of one's own may have such a name.
	readonly property var said: [
		"side", "hide", "unfold", "volume", "mute", "brightness", "play", "next", "previous", "dismiss", "menu", "theme", "accent",
		"pointer", "living", "water", "typing", "sounds", "awake", "shot", "record", "curtain", "covered", "layout", "hyper",
		"wells", "leaves"
	]
	function key(words: list<string>) {
		const by = Number(words[1] ?? 0);
		switch (words[0]) {
		// The layout Full has the whole screen already, and no room to give back.
		case "side": toggleRail(); break;
		case "hide": if (layout !== "Full") hidden = !hidden; break;
		case "unfold": unfold(); break;
		case "volume": Audio.change(by / 100); break;
		case "mute": Audio.toggle(); break;
		case "brightness": Light.change(by / 100); break;
		case "play": Music.toggle(); break;
		case "next": Music.next(); break;
		case "previous": Music.previous(); break;
		case "dismiss": Notices.dismiss(); break;
		case "menu": open("launcher"); break;
		case "theme": Theme.chosen(words[1] ?? ""); break;
		case "accent": Theme.chooseAccent(words[1] ?? "next"); break;
		case "pointer": Pointers.heard(words[1] ?? "next"); break;
		case "living": Living.toggle(); break;
		case "water": Typing.toggle(); break;
		case "sounds": Sounds.choose(words[1] ?? ""); break;
		case "typing": Typing.heard(words.slice(1)); break;
		case "awake": Idle.keep(words[1] ?? ""); break;
		case "shot": Shots.asked(words.slice(1)); break;
		case "record": Recorder.toggle(); break;
		// Watari begins to change the theme, or is done with it.
		case "wells": Theme.begins(words[1] ?? ""); break;
		case "curtain": curtain = words[1] !== "off"; break;
		// Watari's own picture lies over everything, on the way to another desktop.
		case "covered": covers(); break;
		// It is about to go there, or nothing has come of it.
		case "leaves": leaving(words[1] ?? ""); break;
		// Hyprland says so itself: its layouts are not in what the bridge reads.
		case "layout": shout(({ master: "Tall", dwindle: "BSP", monocle: "Tabs" })[words[1]] ?? words[1]); break;
		case "hyper": hyper = words[1] === "held"; break;
		default: open(words[0]);
		}
	}
}
