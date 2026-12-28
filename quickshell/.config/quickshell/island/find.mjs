// The search of the launcher and other lists, without Qt, so that node can test it:
//   node --test quickshell/.config/quickshell/island/tests/find.test.mjs

// Letters that are not a plain letter with an accent, and what people type for them.
const alone = {
	"ß": "ss", "ẞ": "SS", "æ": "ae", "Æ": "AE", "œ": "oe", "Œ": "OE", "ø": "o", "Ø": "O", "ł": "l", "Ł": "L", "đ": "d", "Đ": "D", "ð": "d",
	"Ð": "D", "þ": "th", "Þ": "Th", "ħ": "h", "Ħ": "H", "ı": "i"
};
// The signs above and below letters: accents, and the vowels that Arabic mostly leaves out.
const marks = /[\u0300-\u036f\u064b-\u065f\u0670]/g;
/** "Café" -> "Cafe", for comparing only: removes accents. Letters of other scripts stay, but Japanese is all in hiragana, and
    letters in full or half width are plain ones: "カフェ" and "ｶﾌｪ" are "かふぇ", "Ａ" is "A". */
export function plain(text) {
	return /^[\0-\x7f]*$/.test(text) ? text
		: text.normalize("NFKD").replace(marks, "").normalize("NFC").replace(/[ァ-ヶ]/g, c => String.fromCharCode(c.charCodeAt(0) - 96)).replace(/[ßẞæÆœŒøØłŁđĐðÐþÞħĦı]/g, c => alone[c]);
}

/** How well a name matches what was typed, with or without accents: 0 is not at all, 100 exactly. */
export function fit(name, typed) { return match(ready(name), wanted(typed)); }

// Looking at each name takes longer than comparing it. So a list that is searched at every letter gets
// its names ready once, and what was typed is made ready once for all of them.
/** A name, ready to be compared. */
export function ready(name) {
	const own = name || "", simple = plain(own);
	return { low: simple.toLowerCase(), heads: initials(simple), marked: simple === own ? "" : own.toLowerCase() };
}
/** What was typed, ready to be looked for. */
export function wanted(typed) {
	const own = typed || "", simple = plain(own);
	const low = simple.toLowerCase();
	return { low, own: own.toLowerCase(), marked: simple !== own, letters: [...low] };
}
/** The same as fit, of a name and a wish that are ready. */
export function match(name, wish) {
	const found = fits(name, wish);
	// A name with the same accents as typed comes first.
	return found > 1 && (name.marked || wish.marked) && !(name.marked || name.low).includes(wish.own) ? found - 1 : found;
}
function fits({ low: name, heads }, { low: typed, letters }) {
	if (!typed) return 1;
	if (!name) return 0;
	const first = name.indexOf(typed);
	if (first === 0) return name.length === typed.length ? 100 : 80 - Math.min(20, name.length - typed.length);
	// The first letters of its words: "vsc" for Visual Studio Code.
	if (typed.length > 1 && heads.startsWith(typed)) return 70 - Math.min(10, heads.length - typed.length);
	// At the beginning of a word, or anywhere.
	for (let i = first; i > 0; i = name.indexOf(typed, i + 1)) {
		const c = name.charCodeAt(i - 1);
		if (!(c > 96 && c < 123 || c > 47 && c < 58)) return 55;
	}
	if (first > 0) return 40;
	// The letters in order, the closer the better.
	let at = -1, gaps = 0;
	for (let i = 0; i < letters.length; i++) {
		const next = name.indexOf(letters[i], at + 1);
		if (next < 0) return 0;
		if (at >= 0) gaps += next - at - 1;
		at = next;
	}
	return Math.max(0, 30 - gaps * 2);
}

/** What search() looks through: `names` has a line of ready names for each thing, the first its own and the others what else it
    goes by, and `ids` says how each is known to `used`. `words` has for some of them, in small letters, what others call it. They
    are kept in the order of their names, as one text with a line for each. */
export function heap(names, ids = [], words = []) {
	// Without a function to compare by, the engine sorts by itself, which is much faster.
	const order = names.map((line, i) => line[0].low + "\t" + i).sort().map(s => +s.slice(s.lastIndexOf("\t") + 1));
	const ends = [], lines = order.map(i => [...names[i].map(n => n.low), ...(words[i] ?? [])].join("\t").replace(/\n/g, " ") + "\n");
	let end = 0;
	for (const line of lines) ends.push(end += line.length);
	return { names, ids, words, order, ends, text: lines.join("") };
}
/** The best of a heap, as [{ at, score }], at most `most`, none under `least`, ties by name. `shares`: how much each name of a
    line counts, the last for all that follow. `used`: how often each was chosen, by id; `weight` is for the whole heap.
    It is asked at every letter, between two pictures. So one look over the whole text finds the few lines that have the letters in
    this order, as no other can match, and only those are compared; and nothing is made for those that are not among the best. */
export function search({ names, ids, words, order, ends, text }, wish, { shares = [1], used = {}, weight = 1, least = 0, most = 40 } = {}) {
	const out = [], letters = wish.letters.map(c => c.replace(/[\\\]^-]/, "\\$&"));
	const look = new RegExp("^" + letters.map(c => "[^" + c + "\\n]*[" + c + "]").join(""), /[\ud800-\udfff]/.test(wish.low) ? "gmu" : "gm");
	for (let i = 0; i < order.length; i++) {
		if (letters.length) {
			const m = look.exec(text);
			if (!m) break;
			while (ends[i] <= m.index) i++;
			look.lastIndex = ends[i];
		}
		const at = order[i], line = names[at];
		let found = 0;
		for (let k = 0; k < line.length; k++) {
			const share = shares[Math.min(k, shares.length - 1)];
			// The rest cannot be better.
			if (found >= share * 100) break;
			found = Math.max(found, match(line[k], wish) * share);
		}
		// What others call it, typed from its start. Not letters in order, which fit nearly anything.
		if (found < 60 && wish.own && words[at]?.some(w => w.startsWith(wish.own))) found = 60;
		const score = rank(found * weight, used[ids[at]] ?? 0);
		if (!(score > 0) || score < least || out.length === most && score <= out[most - 1].score) continue;
		// Its place is after all that are as good: those come before it by name.
		let from = 0, to = out.length;
		while (from < to) { const half = (from + to) >> 1; if (out[half].score >= score) from = half + 1; else to = half; }
		out.splice(from, 0, { at, score });
		if (out.length > most) out.pop();
	}
	return out;
}

/** "Visual Studio Code" -> "vsc", "LibreOffice" -> "lo", "do-not-disturb" -> "dnd" */
export function initials(name) {
	return (plain(name).match(/[A-Z]+(?![a-z])|[A-Z]?[a-z]+|[0-9]+/g) || []).map(w => w[0]).join("").toLowerCase();
}

/** What is searched for: a leading > means actions, = a sum, : emoji. */
export function intent(text) {
	const t = (text || "").replace(/^\s+/, "");
	const kinds = { ">": "action", "=": "sum", ":": "emoji" };
	const kind = kinds[t[0]];
	return kind ? { kind, words: t.slice(1).trim() } : { kind: "all", words: t.trim() };
}

/** Adds a bonus for things chosen recently or often (`used`). */
export function rank(score, used) {
	return score > 0 ? score + Math.min(25, used * 4) : 0;
}

/** The best first, ties by name; at most `most`. */
export function best(rows, most = 50) {
	return rows.filter(r => r.score > 0).sort((a, b) => b.score - a.score || String(a.name).localeCompare(String(b.name))).slice(0, most);
}

/** Unicode's emoji-test.txt as [{ char, name, group }], fully qualified only and without the skin tones. */
export function emoji(text) {
	const out = [], line = /^(?:# group: (.*)|[0-9A-F ]+;\s*fully-qualified\s*#\s*(\S+)\s+E[0-9.]+\s+(.+))$/gm;
	let group = "";
	for (let m; (m = line.exec(text || ""));) {
		if (m[1] !== undefined) group = m[1].trim();
		else if (!m[3].includes("skin tone")) out.push({ char: m[2], name: m[3].trim(), group });
	}
	return out;
}

/** The answer to a sum, with units, as text, or null. */
export { sum } from "./sums.mjs";

/** A dangerous row needs two presses. Gives what this one does: "run", or "ask" to show "Enter again to …". */
export function press(row, armed) {
	if (!row?.danger) return "run";
	return armed === row.id ? "run" : "ask";
}
