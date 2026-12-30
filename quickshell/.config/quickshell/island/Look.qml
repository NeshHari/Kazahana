import QtQuick
import qs.seseragi

// What the island wears of one theme: every colour, worked out from the theme's file and the chosen accent, and its
// fonts. Theme.qml has two of these: the one that is worn, and the next one, which is worked out while nobody waits
// for it. So a colour that half the island depends on changes once with a new theme, and not once for each it is made of.
QtObject {
	id: root
	// The theme's file, read.
	property var data: ({})
	// The accent chosen by name, "theme" or "wallpaper"; the colours of the wallpaper; the accent that a splash still holds.
	property string choice: "theme"
	property var last: []
	property var held: null
	// The font set chosen for each theme, and the terminal's font.
	property var worn: ({})

	readonly property var roles: data.roles ?? {}
	readonly property var colours: data.colours ?? {}
	readonly property bool lightTheme: !!data.light

	// Text has to be readable wherever the island puts it: on the ground, on a card and on a chosen
	// row. A colour too pale for that (some of Latte's are) is darkened by day or lightened by night
	// until its contrast is high enough: 7 to 1 for `text`, 5.8 for `soft`, 4.5 for the rest.
	function linear(v: real): real { return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); }
	function luminance(c: color): real { return 0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b); }
	function contrast(a: color, b: color): real {
		const x = luminance(a), y = luminance(b);
		return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
	}
	function mix(a: color, b: color, part: real): color {
		return Qt.rgba(a.r + (b.r - a.r) * part, a.g + (b.g - a.g) * part, a.b + (b.b - a.b) * part, 1);
	}
	// How light a colour looks, 0 to 1 (the L of OKLab): equal steps in it look equally large.
	function lightness(c: color): real {
		const r = linear(c.r), g = linear(c.g), b = linear(c.b);
		return 0.2105 * Math.cbrt(0.4122 * r + 0.5363 * g + 0.0514 * b)
			+ 0.7936 * Math.cbrt(0.2119 * r + 0.6807 * g + 0.1074 * b) - 0.0041 * Math.cbrt(0.0883 * r + 0.2817 * g + 0.63 * b);
	}
	// A colour of the theme, made as light as a card and then `step` lighter by night or darker by
	// day. The themes' own steps differ: under the pointer Ukiyo's day had half of Catppuccin's.
	function stands(c: color, step: real): color {
		const k = Math.pow((lightness(breathe(roles.raised ?? "#181825")) + (lightTheme ? -step : step)) / Math.max(0.01, lightness(c)), 3);
		const of = v => { const l = Math.min(1, linear(v) * k); return l <= 0.0031308 ? l * 12.92 : 1.055 * Math.pow(l, 1 / 2.4) - 0.055; };
		return Qt.rgba(of(c.r), of(c.g), of(c.b), 1);
	}
	// A colour as a light of its own, like the sun. Gruvbox's yellow by day is deep enough to be read as text, and
	// a sun of it would be brown: such a one is made lighter, in the same hue.
	function shining(c: color): color {
		const l = lightness(c), k = l < 0.66 ? Math.pow(0.7 / Math.max(0.01, l), 3) : 1;
		if (k === 1) return c;
		const of = v => { const x = Math.min(1, linear(v) * k); return x <= 0.0031308 ? x * 12.92 : 1.055 * Math.pow(x, 1 / 2.4) - 0.055; };
		return Qt.rgba(of(c.r), of(c.g), of(c.b), 1);
	}
	readonly property real pointedStep: lightTheme ? 0.06 : 0.09
	readonly property real lineStep: lightTheme ? 0.12 : 0.16
	// How much of the accent the chosen row has. A pale accent by day needs more of it, or the row
	// under the pointer would be clearer than the chosen one.
	readonly property real leastTint: lightTheme ? 0.16 : 0.2
	readonly property real tint: {
		const ground = breathe(roles.ground ?? "#11111b"), from = lightness(ground),
			need = Math.abs(lightness(breathe(roles.raised ?? "#181825")) - from) + pointedStep;
		let part = leastTint;
		while (part < 0.4 && Math.abs(lightness(mix(ground, dye, part)) - from) < need) part += 0.01;
		return part;
	}
	// Gold ink on indigo paper, a vermilion seal on white. A thin layer of an accent is not always that accent: gold on
	// Ukiyo's indigo is olive, and vermilion on its paper salmon. A theme can name one of its colours for the washes
	// (`gilt` in themes/*.toml): what is chosen has that colour then, and the accent lies on it pure, as a line, a sign
	// or a filled drop, never thinned.
	readonly property bool gilt: !!colours[data.gilt]
	// What a wash is made of: the accent, or that colour.
	readonly property color dye: gilt ? colours[data.gilt] : goal
	readonly property var papers: {
		const ground = breathe(roles.ground ?? "#11111b");
		return [ground, breathe(roles.raised ?? "#181825"), mix(ground, dye, tint)];
	}
	function readable(colour: color, need: real, on: var): color {
		const to = Qt.color(lightTheme ? "#000000" : "#ffffff"), all = on ?? papers;
		let c = colour;
		for (let part = 0.04; part <= 1 && all.some(p => contrast(c, p) < need); part += 0.04) c = mix(colour, to, part);
		return c;
	}
	// Grounds, cards, lines and soft text lean a few hundredths towards the accent, at the same
	// brightness, so that they belong together and a new accent is felt everywhere. An accent from the
	// far side of the wheel, like gold on the blue of Ukiyo's night, would only make them grey, so
	// they lean towards it less.
	readonly property real breath: lightTheme ? 0.035 : 0.06
	function breathe(c: color): color {
		const side = q => [q.r - q.g, (q.r + q.g) / 2 - q.b], a = side(c), b = side(goal);
		const near = (a[0] * b[0] + a[1] * b[1]) / Math.max(0.0001, Math.hypot(...a) * Math.hypot(...b));
		const m = mix(c, goal, breath * (0.62 + 0.38 * near)), k = Math.pow((luminance(c) + 0.001) / (luminance(m) + 0.001), 1 / 2.2);
		return Qt.rgba(Math.min(1, m.r * k), Math.min(1, m.g * k), Math.min(1, m.b * k), 1);
	}
	property color base: breathe(roles.ground ?? "#11111b")
	property color raised: breathe(roles.raised ?? "#181825")
	property color surface: breathe(roles.surface ?? "#1e1e2e")
	property color hover: stands(breathe(roles.hover ?? "#313244"), pointedStep)
	property color line: stands(breathe(roles.line ?? "#45475a"), lineStep)
	property color text: readable(roles.text ?? "#cdd6f4", 7)
	// Readable on `hover` as well, which by day is the darkest ground.
	property color soft: readable(
		readable(breathe(roles.soft ?? "#a6adc8"), 5.8), 4.5, [stands(breathe(roles.hover ?? "#313244"), pointedStep)]
	)
	property color faint: readable(breathe(roles.faint ?? "#6c7086"), 4.5)
	property color red: readable(roles.error ?? "#f38ba8", 4.5)
	property color yellow: readable(roles.warning ?? "#f9e2af", 4.5)
	property color green: readable(roles.success ?? "#a6e3a1", 4.5)
	property color peach: readable(colours.peach ?? "#fab387", 4.5)

	readonly property var accents: data.accents ?? ["#cba6f7"]
	readonly property var names: data.accentNames ?? ["mauve"]
	// A theme with few accents wears the nearest of its own for one it does not have, and `choice`
	// keeps the name for the next theme that has it.
	readonly property string wears: data.wears?.[choice] ?? choice
	readonly property color own: data.accent ?? "#cba6f7"
	// The accent nearest in hue to the most colourful part of the wallpaper. A grey picture gives the theme's own.
	readonly property color found: {
		let best = null, most = 0.12;
		for (const c of last) {
			const chroma = Math.max(c.r, c.g, c.b) - Math.min(c.r, c.g, c.b);
			if (chroma > most) { most = chroma; best = c; }
		}
		return best ? accents[names.indexOf(nearest(best))] ?? own : own;
	}
	// Each theme has its own colour for a name.
	readonly property color aim: {
		const i = names.indexOf(wears);
		return i >= 0 ? (accents[i] ?? own) : choice === "wallpaper" ? found : own;
	}
	readonly property color goal: idle ? kept : held ?? aim
	// Nobody goes by it, so another accent is not worked out for it until it is needed: it stays with the last one.
	property bool idle: false
	property color kept: "#cba6f7"
	onGoalChanged: if (!idle) kept = goal
	readonly property color accent: goal
	// The name of the accent nearest a colour, by hue.
	function nearest(c: color): string {
		let near = names[names.length - 1], gap = 9;
		accents.forEach((a, i) => {
			const d = Math.abs(Qt.color(a).hsvHue - c.hsvHue), turn = Math.min(d, 1 - d);
			if (turn < gap) { gap = turn; near = names[i]; }
		});
		return near;
	}
	property color mark: readable(goal, 4.5, [...marked, mix(breathe(roles.surface ?? "#1e1e2e"), dye, steep)])
	// The same on a quiet button under the pointer, which has a little more of the accent. Taken from
	// `goal`, not `mark`: `mark` is still fading while the theme changes, and this would lag behind it.
	property color pressed: readable(
		goal, 4.5,
		[...marked, mix(breathe(roles.surface ?? "#1e1e2e"), dye, steep), mix(breathe(roles.surface ?? "#1e1e2e"), dye, steep * 1.35)]
	)
	// The red of an urgent notification, readable on that notification's own red light.
	property color overUrgent: {
		const own = readable(roles.error ?? "#f38ba8", 4.5);
		return readable(own, 4.5, [base, raised].map(c => mix(c, own, lightTheme ? 0.2 : 0.24)));
	}
	// The last is the chosen one in a row of parts on a card (stream/Clock.qml): the row has a little of the text in it.
	readonly property var marked: [...papers, mix(papers[1], dye, steep), mix(mix(papers[1], text, 0.055), dye, steep)]
	property color overAccent: {
		// The ground, or, where that is too close to the accent, the surface or a dark ink.
		const ground = roles.ground ?? "#11111b";
		if (contrast(ground, goal) >= 4.5) return ground;
		return [ground, roles.surface ?? ground, "#11111b"].reduce((a, b) => contrast(b, goal) > contrast(a, goal) ? b : a);
	}
	function companionOf(c: color): color { return (data.companions ?? [])[accents.indexOf(c.toString())] ?? c; }
	readonly property color beside: companionOf(goal)
	// The companion for a line or a word on the ground.
	property color companionMark: readable(beside, 4.5, marked)
	// How much of the accent is in `quiet`. A pale accent by day needs more of it, as for `tint`: a chosen
	// button has to be darker than the card, or it is lost between its white neighbours.
	readonly property real leastDim: lightTheme ? 0.15 : 0.2
	readonly property real dim: {
		if (!lightTheme) return leastDim;
		const under = breathe(roles.surface ?? "#1e1e2e"), most = lightness(breathe(roles.raised ?? "#181825")) - 0.02;
		let part = leastDim;
		while (part < (gilt ? 0.6 : 0.3) && lightness(mix(under, dye, part)) > most) part += 0.01;
		return part;
	}
	// How much of `dye` is in `quiet`: a ground near the card's own has to be stronger than the accent would be.
	readonly property real steep: gilt && !lightTheme ? 0.4 : dim
	// The ground of a switch that is on, solid, so that on and off differ at a glance, and the
	// symbol on it.
	readonly property real live: gilt ? 1 : lightTheme ? 0.34 : 0.45
	readonly property color lively: mix(raised, accent, live)
	readonly property color overLively: gilt ? overAccent : readable(goal, 4.5, [mix(papers[1], goal, live)])

	readonly property var fontSets: data.fontSets ?? []
	readonly property string fontsFor: lightTheme ? data.pair ?? data.name ?? "" : data.name ?? ""
	readonly property var fonts: fontSets.find(s => s.name === worn[fontsFor]) ?? data.fonts ?? {}
}
