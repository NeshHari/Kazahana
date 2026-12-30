pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick
import qs.seseragi

// The island's colours, fonts and sizes, from the theme `watari theme` chose: Catppuccin, Ukiyo,
// Rosé Pine or Gruvbox Material, each dark or light. themes/build writes themes/*.json from themes/*.toml.
//
// Every colour fades to the next theme's, so a change is never a flash.
Singleton {
	id: root

	readonly property string stateDir: (Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state") + "/xw"
	property string name: "dark"
	readonly property string title: data.title ?? "Catppuccin Mocha"
	// The folder in ~/wallpapers with the theme's pictures: its own, or that of the theme whose pictures it shares.
	readonly property string walls: wallsOf(name)

	// Every theme, from themes/index.json, which themes/build writes.
	property var all: [{ name: "dark", label: "Dark", family: "Catppuccin", light: false, pair: "light", wallpaper: "nagisa.png" },
		{ name: "light", label: "Light", light: true, pair: "dark", wallpaper: "nagisa.png" }]
	// The pairs: what each is called, and the names of its two themes.
	readonly property var families: all.filter(t => !t.light).map(t => ({ label: t.family ?? t.label, dark: t.name, light: t.pair }))
	function known(n: string): bool { return all.some(t => t.name === n); }
	function about(n: string): var { return all.find(t => t.name === n) ?? {}; }
	// From the list, not from `data`, which is still the old theme's when the name has just changed.
	function wallsOf(n: string): string { return about(n).walls ?? n; }
	function pairOf(n: string): string { return all.find(t => t.name === n)?.pair ?? (n === "light" ? "dark" : "light"); }
	// Read at once: the lock starts anew each time, and would otherwise open in Catppuccin for a
	// moment, and Wallpaper would save that theme's picture as the chosen one.
	// Nothing fades from Catppuccin to the theme at the start either: a window's first frame has the theme's colours.
	property bool begun: false
	Component.onCompleted: { list.text(); state.text(); colourFile.text(); fontFile.text(); begun = true; }
	Watched {
		id: list
		path: Quickshell.shellDir + "/themes/index.json"
		printErrors: true
		blockLoading: true
		onLoaded: {
			try { root.all = JSON.parse(text()).themes; state.reload(); } catch (e) { console.warn("themes", e); }
		}
	}

	// `watari theme` also calls this through the desk, since a file that did not exist when the
	// island started is not watched yet.
	function chosen(n: string) {
		if (known(n)) name = n;
		state.look(); follow.look(); lastDark.look(); fontFile.look();
	}
	Watched {
		id: state
		path: root.stateDir + "/theme"
		blockLoading: true
		onLoaded: {
			const n = text().trim();
			root.name = root.known(n) ? n : "dark";
		}
		// The first time there is not even a folder to watch: make it, and look again.
		onLoadFailed: { root.name = "dark"; if (!folder.done) { folder.done = true; folder.running = true; } }
	}
	Process {
		id: folder
		property bool done: false
		command: ["mkdir", "-p", root.stateDir]
		onExited: {
			state.watchChanges = false;
			state.watchChanges = true;
			state.look();
			fontFile.watchChanges = false;
			fontFile.watchChanges = true;
			fontFile.look();
		}
	}
	FileView {
		id: colourFile
		path: Quickshell.shellDir + "/themes/" + root.name + ".json"
		blockLoading: true
		onLoaded: {
			try { root.dress(JSON.parse(text())); } catch (e) { console.warn("theme", root.name, e); }
		}
	}

	// Two of everything that follows from a theme's file (Look.qml): one is worn, the other gets the next theme.
	// What is worn is taken over a turn at a time: of(3) is the look that whatever has the turn 3 is to go by, and
	// `turned` how many turns there were so far. At rest it is a multiple of `turns`, and all go by the same look.
	Look { id: one; choice: root.choice; last: root.last; held: root.held; worn: root.worn; idle: root.alone && root.second }
	Look { id: two; choice: root.choice; last: root.last; held: root.held; worn: root.worn; idle: root.alone && !root.second }
	// Whether all go by one look and the other has not got the next theme yet: a new accent is not worked out for that one.
	readonly property bool alone: turned % turns === 0 && laid === ""
	readonly property bool second: Math.floor(turned / turns) % 2 === 1
	property int turned: 0
	function of(turn: int): Look { return Math.floor((turned + turns - 1 - turn) / turns) % 2 ? two : one; }
	// For what is worked out with a function: that would be done anew at every turn if it asked of().
	readonly property Look look: of(0)
	// The look that nobody goes by.
	function spare(): Look { return Math.floor(turned / turns) % 2 ? one : two; }

	// Under the curtain of a new theme the colours change at once: the curtain opens on them.
	property bool covered: false
	// Every colour and letter of the island at once is the work of several frames, and the drop on the curtain has to
	// move in all of them. So each frame does as many turns as go into 4 ms, which nobody sees, or into 8 once the
	// curtain waits for nothing else (`awaited`). The last few turns are for what is hidden (`unseen`), as most widgets
	// are: they come one by one when the curtain has gone and nothing moves. Whatever is shown before that has the new
	// look at once.
	readonly property int seen: 49
	readonly property int turns: seen + 3
	readonly property bool dressing: waits !== null || turned % turns > 0 && turned % turns < seen
	property bool awaited: false
	onDressingChanged: if (!dressing) awaited = false
	// A theme that came while the last one was still being put on.
	property var waits: null
	// The theme that the spare look has already.
	property string laid: ""
	function lay(to: var) { if (turned % turns === 0) { laid = to.name ?? ""; spare().data = to; } }
	function dress(to: var) {
		if (turned % turns && covered) { waits = to; return; }
		waits = null;
		dressed();
		if (laid === "" || laid !== to.name) lay(to);
		turned += begun && covered ? 1 : turns;
		laid = "";
	}
	function dressed() { if (turned % turns) turned += turns - turned % turns; }
	function turn() {
		turned++;
		if (turned % turns === 0 && waits) { const to = waits; waits = null; dress(to); }
	}
	onCoveredChanged: {
		if (covered || !dressing) return;
		dressed();
		if (waits) dress(waits);
	}
	FrameAnimation {
		running: root.dressing || root.turned % root.turns !== 0 && !root.covered && Water.moving <= Water.behind
		onTriggered: { const from = Date.now(); do root.turn(); while (root.dressing && Date.now() - from < (root.awaited ? 8 : 4)); }
	}
	// For `visible ? Theme.font : Theme.unseen.font` in what the island has hundreds of.
	readonly property QtObject unseen: QtObject {
		readonly property bool lightTheme: root.of(root.seen).lightTheme
		readonly property string font: root.of(root.seen + 1).fonts.text ?? "Inter"
		readonly property string figures: root.of(root.seen + 2).fonts.figures ?? root.display
		readonly property real figureGrow: root.of(root.seen + 2).fonts.figure_grow ?? 1
	}
	// Two files may say the same: then it stays the same object, or all text would be laid out anew for nothing.
	property var kept: ({})
	function same(what: string, is: var): var {
		const said = JSON.stringify(is);
		if (kept[what]?.said !== said) kept[what] = { said: said, is: is };
		return kept[what].is;
	}
	// Under the splash of a new accent (Shibuki.qml) they change as fast as its front passes.
	property bool splashing: false
	readonly property int fade: !begun || Water.reduced || covered ? 0 : splashing ? 140 : 360
	// Text is readable on all of these; Look.qml says how each is found.
	readonly property bool lightTheme: of(1).lightTheme
	property color base: of(2).base
	property color raised: of(3).raised
	property color surface: of(4).surface
	property color hover: of(5).hover
	property color line: of(6).line
	property color text: of(7).text
	property color soft: of(8).soft
	property color faint: of(9).faint
	property color red: of(10).red
	property color yellow: of(11).yellow
	property color green: of(12).green
	property color peach: of(13).peach
	// They only lean towards the accent: from one to the next no part of them changes by more than 5 of 255, at the same
	// brightness. Nobody sees whether that is a fade, but most of the island is painted with them, and a fade does all of it
	// anew in every frame, below the ring. So with a splash each takes one step, a few of them in each frame.
	component Leaning: SequentialAnimation {
		id: leaning
		required property int at
		required property bool steps
		required property int fade
		PauseAnimation { duration: leaning.steps ? leaning.at * 17 : 0 }
		ColorAnimation { duration: leaning.steps ? 0 : leaning.fade }
	}
	Behavior on base { enabled: root.fade > 0; Leaning { at: 3; steps: root.splashing; fade: root.fade } }
	Behavior on raised { enabled: root.fade > 0; Leaning { at: 3; steps: root.splashing; fade: root.fade } }
	Behavior on surface { enabled: root.fade > 0; Leaning { at: 4; steps: root.splashing; fade: root.fade } }
	Behavior on hover { enabled: root.fade > 0; Leaning { at: 2; steps: root.splashing; fade: root.fade } }
	Behavior on line { enabled: root.fade > 0; Leaning { at: 2; steps: root.splashing; fade: root.fade } }
	Behavior on text { enabled: root.fade > 0; Leaning { at: 6; steps: root.splashing; fade: root.fade } }
	Behavior on soft { enabled: root.fade > 0; Leaning { at: 5; steps: root.splashing; fade: root.fade } }
	Behavior on faint { enabled: root.fade > 0; Leaning { at: 5; steps: root.splashing; fade: root.fade } }
	Behavior on red { enabled: root.fade > 0; Leaning { at: 7; steps: root.splashing; fade: root.fade } }
	Behavior on yellow { enabled: root.fade > 0; Leaning { at: 7; steps: root.splashing; fade: root.fade } }
	Behavior on green { enabled: root.fade > 0; Leaning { at: 7; steps: root.splashing; fade: root.fade } }
	Behavior on peach { enabled: root.fade > 0; Leaning { at: 7; steps: root.splashing; fade: root.fade } }

	// The colours as the theme's file has them, and the sums with them.
	readonly property var roles: look.roles
	readonly property var colours: of(14).colours
	readonly property var papers: look.papers
	function mix(a: color, b: color, part: real): color {
		return Qt.rgba(a.r + (b.r - a.r) * part, a.g + (b.g - a.g) * part, a.b + (b.b - a.b) * part, 1);
	}
	function contrast(a: color, b: color): real { return look.contrast(a, b); }
	function luminance(c: color): real { return look.luminance(c); }
	function shining(c: color): color { return look.shining(c); }
	function readable(colour: color, need: real, on: var): color { return look.readable(colour, need, on); }

	// The accent: the theme's own (Mauve for Catppuccin; Ukiyo has gold by night, vermilion by day),
	// one of the theme's by name, or the one nearest the wallpaper's colour. It is remembered;
	// Super+Ctrl+A goes to the next one.
	// All in one turn: Wallpaper.qml tells watari of which theme a colour is.
	readonly property var data: of(15).data
	readonly property var accents: of(15).accents
	readonly property var names: of(15).names
	readonly property string wears: of(15).wears
	readonly property string choice: Memory.data.accent ?? "theme"
	readonly property color own: of(15).own
	readonly property color found: of(15).found
	readonly property color aim: of(15).aim
	// The accent in use: `aim`, or, while a splash is on its way, the old one from `held`.
	property var held: null
	readonly property color goal: of(15).goal
	// Shibuki.qml sets this when it could play a splash now, and plays one on splash().
	property bool splashes: false
	signal splash()
	property color accent: of(16).accent
	function nearest(c: color): string { return look.nearest(c); }
	// "theme", "wallpaper", a name, or "next" and "previous" through the names.
	function chooseAccent(what: string) {
		const at = names.indexOf(wears);
		if (what === "next" || what === "previous")
			what = names[((at < 0 ? names.indexOf(nearest(aim)) : at) + (what === "next" ? 1 : names.length - 1)) % names.length];
		if (what !== "theme" && what !== "wallpaper" && !(data.wears ?? {})[what]) return;
		if (splashes) held = goal;
		Memory.put("accent", what);
		if (splashes) splash();
	}
	// What the theme calls an accent: Rosé Pine's pink is Rose.
	function called(name: string): string { return data.accentLabels?.[names.indexOf(data.wears?.[name] ?? name)] ?? label(name); }
	// The same, with the two that are no colours, for a screen reader.
	function told(name: string): string {
		return name === "theme" ? "The theme’s own" : name === "wallpaper" ? "Nearest the wallpaper" : called(name);
	}
	function label(name: string): string { return name.charAt(0).toUpperCase() + name.slice(1); }
	Behavior on accent { ColorAnimation { duration: root.fade } }
	// The accent for text and symbols on the island. The accent itself is for fills, and overAccent
	// for text on those. `mark` has to be readable on a quiet button too, whose ground is lighter by
	// night than a card's.
	property color mark: of(17).mark
	property color pressed: of(18).pressed
	property color overUrgent: of(19).overUrgent
	property color overAccent: of(20).overAccent
	// What a wash is made of: the accent, or, where a thin layer of that would be muddy, another colour (Look.qml, `gilt`).
	property color dye: of(48).dye
	readonly property bool gilt: of(48).gilt
	readonly property real steep: of(48).steep
	Behavior on dye { ColorAnimation { duration: root.fade } }
	readonly property color picked: alpha(dye, wash)
	// `tint`, fading along with the accent.
	readonly property real tint: of(21).tint
	property real wash: tint
	Behavior on wash { NumberAnimation { duration: root.fade } }
	// How the accent is used. One thing in a view is its hero (parts/Hero.qml): the day in the
	// calendar, the song's progress, the volume. It alone runs from the accent to its companion and
	// has a glow below it. Everything else that is on is `quiet`, with its symbol in `mark`, and what
	// is neither on nor chosen has no accent at all.
	//
	// The companion is the accent's neighbour in the same palette (themes/*.toml), and is only used
	// beside it. Text that is readable on the accent is readable on it too (themes/build sees to that).
	readonly property color beside: of(22).beside
	property color companion: of(23).beside
	property color companionMark: of(24).companionMark
	readonly property real dim: of(25).dim
	readonly property color quiet: alpha(dye, steep)
	property color lively: of(26).lively
	property color overLively: of(27).overLively
	// The glow below the hero: its colour and its strength.
	readonly property color shine: mix(accent, companion, 0.5)
	readonly property real glow: lightTheme ? 0.34 : 0.4
	Behavior on companion { ColorAnimation { duration: root.fade } }
	Behavior on companionMark { ColorAnimation { duration: root.fade } }
	Behavior on lively { ColorAnimation { duration: root.fade } }
	Behavior on overLively { ColorAnimation { duration: root.fade } }
	Behavior on mark { ColorAnimation { duration: root.fade } }
	Behavior on pressed { ColorAnimation { duration: root.fade } }
	Behavior on overUrgent { ColorAnimation { duration: root.fade } }
	Behavior on overAccent { ColorAnimation { duration: root.fade } }

	// The font set: the one chosen with `watari fonts` for a theme and its pair, or else the theme's
	// own. themes/fonts/sets.toml explains each field, and themes/build fills in all of them.
	property var worn: ({})
	readonly property var fontSets: same("fontSets", look.fontSets)
	readonly property var fonts: same("fonts", of(28).fonts)
	Watched {
		id: fontFile
		path: root.stateDir + "/fonts.json"
		blockLoading: true
		onLoaded: { try { root.worn = JSON.parse(text()); } catch (e) { console.warn("fonts", e); } }
	}
	readonly property string font: of(29).fonts.text ?? "Inter"
	readonly property int fontWeight: of(30).fonts.text_weight ?? Font.Normal
	readonly property var fontAxes: same("fontAxes", of(31).fonts.text_axes ?? ({}))
	readonly property var features: same("features", of(32).fonts.features ?? ({}))
	readonly property string display: of(33).fonts.display ?? "Inter Display"
	// The axes of a variable font besides its weight.
	readonly property var axes: same("axes", of(34).fonts.axes ?? ({}))
	readonly property int displayWeight: of(35).fonts.weight ?? Font.Medium
	// Letter spacing: in pixels for text, as a share of the size for the display font.
	readonly property real fontSpacing: of(36).fonts.text_spacing ?? 0
	readonly property real displaySpacing: of(37).fonts.spacing ?? 0
	// Text in a font with low letters is a pixel larger; headings in a narrow one grow by a factor.
	readonly property int textMore: of(38).fonts.text_more ?? 0
	readonly property real grow: of(39).fonts.grow ?? 1
	readonly property real figureGrow: of(40).fonts.figure_grow ?? 1
	// For numbers that change while they are looked at, like a stopwatch: a font whose digits are all
	// the same width, so they do not shift about.
	readonly property string figures: of(41).fonts.figures ?? display
	readonly property var figureAxes: same("figureAxes", of(42).fonts.figure_axes ?? ({}))
	readonly property int figureWeight: of(43).fonts.figure_weight ?? displayWeight
	// For the lock's clock and other figures that stand still, whose digits may differ in width.
	readonly property string clock: of(44).fonts.clock ?? figures
	readonly property var clockAxes: same("clockAxes", of(45).fonts.clock_axes ?? ({}))
	readonly property int clockWeight: of(46).fonts.clock_weight ?? figureWeight

	// Type sizes, in the island's own pixels. Use no others.
	//   note 11   under a number, on an axis       head 16   the name of a card (Title)
	//   small 12  notes and hints                  title 22  the name of a widget (Title)
	//   body 13   plain text                       figure 30, large 44, hero 68 (Figure)
	//   lead 15   fields, the first line of a row
	readonly property var type: ({
		note: 11 + textMore, small: 12 + textMore, body: 13 + textMore, lead: 15 + textMore, head: 16, title: 22, figure: 30, large: 44,
		hero: 68
	})
	// Room: between things in a card, between cards, inside a card, round a widget.
	readonly property var room: ({ tight: 6, gap: 10, card: 14, edge: 18 })
	// Corners: the island's own, a card, what lies in a card.
	readonly property var round: ({ panel: 16, card: 12, inner: 9 })
	// A colour of the theme by its name, to tell things apart in a chart or to give a card its own
	// light: Theme.hue("sky"). For text use write().
	function hue(name: string): color { return colours[name] ?? accent; }
	function write(name: string): color { return readable(Qt.color(look.colours[name] ?? look.own.toString()), 4.5); }
	// The terminal's font, the same in every theme: `watari fonts code`.
	readonly property string mono: worn.code ?? of(47).fonts.mono ?? "JetBrainsMono Nerd Font"
	readonly property string icons: "Material Symbols Rounded"

	function alpha(c: color, a: real): color { return Qt.rgba(c.r, c.g, c.b, a); }

	// Whether the wallpaper is light.
	property bool light: false

	property var last: []
	// From a picture's colours: whether it is light, and the accent nearest in hue to its most
	// colourful part (for the accent "wallpaper"). A grey picture gives the theme's own.
	function pick(colours: list<color>) {
		last = colours;
		light = colours.reduce((sum, c) => sum + c.hslLightness, 0) / colours.length > 0.58;
	}

	// Another theme was asked for, in the island at this place on its screen, or elsewhere (null): Curtain.qml
	// begins to show it at once, a while before the theme is there.
	signal wells(name: string, place: var)
	// Every watari that changes the theme says so as it begins: then one that was asked from here is known
	// already. The last of them says when it is done, without a name: nothing more comes.
	property var asks: []
	Timer { running: root.asks.length > 0; interval: 10000; onTriggered: root.asks = [] }
	function begins(n: string) {
		const i = asks.indexOf(n);
		if (i >= 0) asks = asks.filter((_, j) => j !== i);
		else if (known(n) || !asks.length) wells(known(n) ? n : "", null);
	}
	// The accent it will have. The wallpaper's is not known before that wallpaper is.
	function accentOf(n: string): color {
		if (n === name) return aim;
		ahead.path = Quickshell.shellDir + "/themes/" + n + ".json";
		try {
			const d = JSON.parse(ahead.text());
			// Whatever is worked out with it is there by the time that the theme is.
			lay(d);
			return d.accents[d.accentNames.indexOf(d.wears?.[choice] ?? choice)] ?? d.accent;
		} catch (e) { return about(n).accent ?? aim; }
	}
	FileView { id: ahead; blockAllReads: true; printErrors: false }
	// Each change in its own process, as another may be chosen while the last one is still being applied.
	function set(name: string) { Quickshell.execDetached(["watari", "theme", name]); }
	// Chosen by hand. This turns `follow` off, or the theme would be changed back within the minute,
	// unless `follow` would choose it as well: a dark one at night.
	function wear(name: string, place: var) {
		wells(name, place ?? null);
		asks = [...asks, name];
		const hour = new Date().getHours();
		if (following && (about(name).light || hour >= 7 && hour < 19)) {
			Quickshell.execDetached(["sh", "-c", "watari theme follow off && exec watari theme \"$1\"", "sh", name]);
			following = false;
		} else set(name);
	}
	Process { id: chooser; onExited: root.keepUp() }
	// `watari theme follow on`: the dark theme chosen last, and from 7:00 to 19:00 its light pair.
	// Checked once a minute.
	property bool following: false
	Watched {
		id: follow; path: root.stateDir + "/follow";
		onLoaded: root.following = text().trim() === "on"
		onLoadFailed: root.following = false
	}
	function setFollow(on: bool) {
		chooser.command = ["watari", "theme", "follow", on ? "on" : "off"];
		chooser.running = true;
		following = on;
	}
	Watched { id: lastDark; path: root.stateDir + "/dark"; }
	Timer {
		interval: 60000; running: root.following; repeat: true
		onTriggered: root.keepUp()
	}
	function keepUp() {
		if (!following) return;
		const hour = new Date().getHours(), day = hour >= 7 && hour < 19;
		const dark = lastDark.text().trim() || "dark";
		const want = day ? pairOf(dark) : dark;
		if (want !== name) set(want);
	}
}
