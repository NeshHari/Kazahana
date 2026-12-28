// How the page Modules finds a module: by a piece of its name, by what it is for, or by the imports of a whole config.
// Pure, so that site/sift.test.mjs can hold it to the real list. site/modules.js draws what it says.

const plain = text => text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim();
/** "PerScreen" as "per screen", and "BSP" as "bsp". */
const parts = name => plain(name.replace(/(?<=[a-z])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])/g, " "));
const stem = w => w.length > 3 && w.endsWith("s") && !/[su]s$/.test(w) ? w.slice(0, -1) : w;
const IDLE = new Set("a an the to of in on for with and or xmonad module import qualified how do i my is are".split(" "));

/** What it looks in, made once. all: { name, about, note }. */
export function ready(all) {
	return all.map((m, at) => {
		const names = m.name.split("."), last = names.at(-1);
		return {
			at, name: m.name, deep: names.length, whole: plain(m.name).replaceAll(" ", ""), last: last.toLowerCase(), words: " " + parts(last),
			kind: " " + parts(names.slice(1, -1).join(" ")), about: " " + plain(m.about), note: " " + plain(m.note ?? "")
		};
	});
}

/** The modules that a piece of a config imports, once each, or null where it is not one. */
export function imports(asked) {
	const names = [...new Set(asked.match(/\bXMonad(?:\.[A-Z]\w*)*/g) ?? [])];
	return names.length > 1 || /^\s*import\s/.test(asked) && names.length ? names : null;
}

/** One letter wrong, missing, too many, or two the wrong way round. */
export function slip(a, b) {
	if (a === b || Math.abs(a.length - b.length) > 1) return a === b;
	let i = 0, k = 0;
	while (i < a.length && a[i] === b[i]) i++;
	while (k < a.length - i && k < b.length - i && a[a.length - 1 - k] === b[b.length - 1 - k]) k++;
	const x = a.slice(i, a.length - k), y = b.slice(i, b.length - k);
	return x.length < 2 && y.length < 2 || x.length === 2 && y === x[1] + x[0];
}

function points(m, words, joined, whole) {
	let sum = m.whole === whole ? 800 : m.last === joined || m.whole === "xmonad" + joined ? 400
		: m.last.startsWith(joined) ? 200 : joined.length > 2 && m.last.includes(joined) ? 80 : 0;
	const named = sum > 0;
	for (const w of words) {
		const at = " " + w;
		const n = m.words.includes(at) ? 40 : w.length > 2 && m.last.includes(w) ? 20 : m.kind.includes(at) ? 14
			: m.about.includes(at) ? 10 : w.length > 3 && m.about.includes(w) ? 4 : m.note.includes(at) ? 2 : 0;
		if (!n && !named) return 0;
		sum += n;
	}
	return sum;
}

/** The places in the list of what fits, the best first; `words` are those it was found by, and `gone` the imports that
 *  no module here has. Nothing asked is null: then all of them are meant. */
export function find(all, asked) {
	const list = imports(asked);
	if (list) {
		const by = new Map(all.map(m => [m.name, m.at]));
		return { found: list.filter(n => by.has(n)).map(n => by.get(n)), words: [], gone: list.filter(n => !by.has(n)), imports: true };
	}
	const said = plain(asked).split(" ").filter(Boolean);
	if (!said.length) return null;
	const some = said.filter(w => !IDLE.has(w));
	const rank = words => {
		const joined = words.join("");
		return all.map(m => [points(m, words.map(stem), joined, said.join("")), m]).filter(r => r[0])
			.sort(([a, x], [b, y]) => b - a || x.deep - y.deep || x.last.length - y.last.length || (x.name < y.name ? -1 : 1)).map(r => r[1].at);
	};
	let words = some.length ? some : said, found = rank(words);
	if (!found.length) {
		// Perhaps a letter is wrong. The word that it nearly is, from the names first.
		const known = [...all.flatMap(m => [m.last, ...m.words.split(" ")]), ...all.flatMap(m => m.about.split(" "))].filter(w => w.length > 3);
		words = words.map(w => w.length < 4 || all.some(m => m.words.includes(w) || m.last.includes(w) || m.about.includes(w)) ? w
			: known.find(k => slip(w, k)) ?? known.find(k => k.length > w.length && slip(w, k.slice(0, w.length))) ?? w);
		found = rank(words);
	}
	return { found, words, gone: [] };
}
