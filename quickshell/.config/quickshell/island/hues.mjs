// The colours of a song, from those of its cover. Without Qt, so that node can test it:
// node --test quickshell/.config/quickshell/island/tests/hues.test.mjs
//
// A colour is anything with r, g and b from 0 to 1, as in QML. Hue and strength are the
// cover's (OKLab), the brightness is the theme's: a pale cover gives a gentle colour, a loud
// one a tamed one, and what is filled with it can be seen and written on in every theme.
import { toLab, fromLab } from "./seseragi/water.mjs";

const TURN = 2 * Math.PI, rad = d => d * TURN / 360;
const chroma = c => Math.max(c.r, c.g, c.b) - Math.min(c.r, c.g, c.b);
const hue = c => { const [, a, b] = toLab(c.r, c.g, c.b); return Math.atan2(b, a); };
// From one hue to another the shorter way, -π to π.
const way = (from, to) => { const d = (to - from) % TURN; return d > Math.PI ? d - TURN : d < -Math.PI ? d + TURN : d; };

const linear = v => v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
const luminance = c => 0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b);
export function contrast(a, b) { const x = luminance(a), y = luminance(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); }
export const mix = (a, b, part) => ({ r: a.r + (b.r - a.r) * part, g: a.g + (b.g - a.g) * part, b: a.b + (b.b - a.b) * part });

// How strongly the player's own light, which has the same colour, lies under the place in the song.
export const GLOW = 0.22;
// The rail of the place, over that light (stream/Player.qml).
export const RAIL = 0.13;
const rail = (c, on) => mix(mix(on.ground, c, GLOW), on.text, RAIL);

// The strongest colour of this brightness and hue, up to `strong`, that a screen can show.
function shade(light, strong, h) {
	for (let c = strong; ; c -= 0.004) {
		const [r, g, b] = c > 0 ? fromLab(light, c * Math.cos(h), c * Math.sin(h)) : fromLab(light, 0, 0);
		if (c <= 0 || Math.min(r, g, b) > 0.001 && Math.max(r, g, b) < 0.999) return { r, g, b };
	}
}
// By day a yellow this deep would be olive: it leans to amber.
function sunny(h) {
	const d = h * 360 / TURN;
	return rad(d > 60 && d < 105 ? 60 + (d - 60) * 0.2 : d >= 105 && d < 130 ? 69 + (d - 105) * 61 / 25 : d);
}
// As bright as the theme has it, and further until it stands out by 3 to 1 from the rail and
// the theme's ground can be read on it by 4.5 to 1. `under` is the light there, if it is another colour.
function worn(strong, h, on, under) {
	const step = on.day ? -0.01 : 0.01;
	// Yellow is only yellow when it is light.
	const start = on.day ? 0.54 : 0.69 + 0.12 * Math.exp(-((way(rad(95), h) / rad(28)) ** 2));
	let c;
	for (let light = start; light > 0.2 && light < 0.97; light += step) {
		c = shade(light, strong, on.day ? sunny(h) : h);
		if (contrast(c, on.ground) >= 4.6 && contrast(c, rail(under ?? c, on)) >= 3.15) break;
	}
	return c;
}

/**
 * The colours of a song: `lead`, `other`, the cover's colour that differs most from it, and
 * `companion`, which goes with the lead in one shape: the other, brought near enough that there is no
 * mud between them. `crest`, `spray` and `warm` are the same three for
 * Uneri: nothing is written on them, so by day they need not be so deep that yellow turns brown.
 * `grey` if the cover has no colour of its own. null without any colours. `on` is { day, ground, text,
 * soft } of the theme.
 */
export function hues(found, on) {
	const all = Array.from(found ?? []);
	if (!all.length) return null;
	const some = all.filter(c => chroma(c) > 0.07).sort((a, b) => chroma(b) - chroma(a));
	// Black and white: the theme's own grey.
	if (!some.length) {
		const [, a, b] = toLab(on.soft.r, on.soft.g, on.soft.b), c = worn(Math.hypot(a, b), Math.atan2(b, a), on);
		return { lead: c, other: c, companion: c, crest: c, spray: c, warm: c, grey: true };
	}
	// The lead is what most of the cover is in, not its loudest spot: neighbours in hue count together.
	const weights = some.map(c => some.reduce((sum, o) => sum + chroma(o) * Math.max(0, 1 - Math.abs(way(hue(c), hue(o))) / rad(50)), 0));
	const most = some[weights.indexOf(Math.max(...weights))];
	// Cream beside yellow is yellow: of its hue the strongest tone that a quarter of the cover has, or a stronger one.
	const kin = some.filter(c => Math.abs(way(hue(most), hue(c))) < rad(25)),
		main = kin[Math.min(Math.ceil(all.length / 4) - 1, kin.indexOf(most))];
	const first = hue(main), gap = c => Math.abs(way(first, hue(c))) * chroma(c);
	const second = some.filter(c => c !== main).sort((a, b) => gap(b) - gap(a))[0] ?? main;
	const strength = c => {
		const [l, a, b] = toLab(c.r, c.g, c.b);
		return Math.max(0.05, Math.min(0.145, 0.8 * Math.hypot(a, b) / Math.max(0.2, l)));
	};
	const turn = way(first, hue(second)), d = first * 360 / TURN;
	// Beside yellow, green looks like brass: it always goes to the warm side.
	const near = d > 72 && d < 118 && turn > 0 ? -rad(28) : Math.max(-rad(40), Math.min(rad(40), turn));
	const strong = strength(main), weak = strength(second);
	const lead = worn(strong, first, on);
	const other = worn(weak, hue(second), on), companion = worn(Math.min(strong, Math.max(weak, strong * 0.7)), first + near, on, lead);
	// A weak orange of middle brightness is brown: by day a warm hue is never weaker than apricot.
	const ripe = (c, h) => Math.max(c, 0.08 + 0.045 * Math.exp(-((way(rad(58), h) / rad(38)) ** 2)));
	const open = (c, h, much = strong) => on.day ? shade(0.62 + 0.1 * Math.exp(-((way(rad(72), h) / rad(34)) ** 2)), ripe(much, h), sunny(h)) : c;
	return {
		grey: false, lead, other, companion, crest: open(lead, first), spray: open(other, hue(second), weak),
		warm: open(companion, first + near)
	};
}
