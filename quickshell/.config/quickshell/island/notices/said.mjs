// The texts about a notification, without Qt, so that node can test it
// (tests/check/w-notices).
import { path, uri as file } from "../shelf.mjs";

const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const midnight = ms => { const d = new Date(ms); return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime(); };

/** Whether that was today, so that a time alone is enough to say when. */
export const today = (ms, now) => midnight(now) === midnight(ms);
/** When "until tomorrow" ends: at seven. At two in the night the tomorrow that is meant is the one about to begin. */
export function morning(ms) {
	const d = new Date(ms);
	if (d.getHours() >= 5) d.setDate(d.getDate() + 1);
	return d.setHours(7, 0, 0, 0);
}
/** Whether a time is such an end, and not an hour from some moment: to the millisecond at seven. */
export function atMorning(ms) { const d = new Date(ms); return d.getHours() === 7 && !(d.getMinutes() || d.getSeconds() || d.getMilliseconds()); }
/** The end of that, or of an hour, in words: "until 15:20", "until tomorrow, 07:00". */
export function term(end, now) {
	const d = new Date(end), two = n => String(n).padStart(2, "0"), at = two(d.getHours()) + ":" + two(d.getMinutes());
	return "until " + (d.toDateString() === new Date(now).toDateString() ? at : "tomorrow, " + at);
}

/** "just now", "2 minutes ago", "an hour ago", "yesterday", "on Tuesday", "on 4 December". */
export function ago(ms, now) {
	const min = Math.floor((now - ms) / 60000), days = Math.round((midnight(now) - midnight(ms)) / 864e5), d = new Date(ms);
	if (min < 1) return "just now";
	if (min < 60) return min === 1 ? "a minute ago" : min + " minutes ago";
	const h = Math.floor(min / 60);
	// Just after midnight, an hour ago is not yet "yesterday".
	if (days === 0 || h < 4) return h === 1 ? "an hour ago" : h + " hours ago";
	if (days === 1) return "yesterday";
	if (days < 7) return "on " + DAYS[d.getDay()];
	return "on " + d.getDate() + " " + MONTHS[d.getMonth()]
		+ (d.getFullYear() === new Date(now).getFullYear() ? "" : " " + d.getFullYear());
}
export const many = (n, one, more) => n + " " + (n === 1 ? one : more ?? one + "s");

// The island's own: a symbol, its colour, and the widget that Enter opens.
const OWN = {
	Clock: ["schedule", "peach", "clock"], "To-dos": ["checklist", "green", "tasks"], Focus: ["self_improvement", "mauve", "session"],
	Calendar: ["calendar_month", "sapphire", "calendar"], Recorder: ["screen_record", "red", "shelf"],
	Battery: ["battery_alert", "red", "monitor"],
	Screenshot: ["screenshot_region", "sky", "shelf"],
	Island: ["extension", "blue", ""], watari: ["directions_boat", "teal", ""], lock: ["lock", "lavender", ""],
	"notify-send": ["terminal", "teal", ""]
};
export function own(app) {
	const o = Object.prototype.hasOwnProperty.call(OWN, app) ? OWN[app] : null;
	return o && { symbol: o[0], hue: o[1], widget: o[2] };
}
/** The name to show for an app: "Firefox" for "firefox", "A script" for notify-send. */
export function called(app) {
	if (app === "notify-send") return "A script";
	// "org.gnome.Files" is Files.
	if (/^[\w-]+(\.[\w-]+){2,}$/.test(app)) app = app.split(".").pop();
	return app ? app.charAt(0).toUpperCase() + app.slice(1) : "Other";
}

// Quickshell turns a file given as "image-path" into image://icon//the/file.
const bare = s => (s || "").replace(/^image:\/\/icon\//, "");
/** A file or the image sent along, as a source for a picture. "" for the name of an icon, and for an address on the network, which is never fetched. */
export function uri(s) {
	const p = bare(s);
	return p.startsWith("/") ? file(p) : /^(?:file|image):\/\//.test(p) ? p : "";
}
/** The name of an icon, or "" if it is anything else. */
export function icon(s) { const p = bare(s); return /[\/:]/.test(p) ? "" : p; }

/** The text to show: bold, italic, underline and new lines stay, every other tag goes. A path becomes the file's name. */
export function tidy(body) {
	return (body || "").replace(/^\s*(?:file:\/)?\/[^\n<>]*\/([^\/\n<>]+?)\s*$/, (all, name) => path(all.trim()).split("/").pop() || name)
		.replace(/<br\s*\/?>|<\/(?:p|div|li)>/gi, "\n")
		.replace(/<(?!\/?[a-z][^<>]*>)/gi, "&lt;")
		.replace(/<(?!\/?[biu]>)[^<>]*>/gi, "")
		.replace(/&(?!(?:[a-z]+|#\d+|#x[0-9a-f]+);)/gi, "&amp;")
		.replace(/[ \t\r]*\n\s*/g, "\n").trim().replace(/\n/g, "<br/>");
}
// "&#8217;" or "&#x2019;"
const numbered = (all, hex, n) => {
	const c = hex ? parseInt(hex, 16) : Number(n);
	return c > 0 && c <= 0x10ffff ? String.fromCodePoint(c) : "";
};
/** The same without any tags. */
export function plain(body) {
	return tidy(body).replace(/<br\/>/g, " ").replace(/<[^>]*>/g, "")
		.replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&apos;/g, "'")
		.replace(/&#(?:x([0-9a-f]+)|(\d+));/gi, numbered).replace(/&nbsp;/g, " ").replace(/&amp;/g, "&");
}

/** What a notice is called: its title, or, for one that came without, the beginning of its text, or the name of its program. */
export function headline(title, body, app) { return (title || "").trim() || plain(body).trim() || called(app); }

// What stands on or after a letter and belongs to it: accents, vowels of Arabic, Hindi and its relatives, and Thai, the colour of a
// hand. An emoji may be several, joined by \u200d, and a flag is two letters.
const LETTER = "(?:(?:\ud83c[\udde6-\uddff]){2}|[\ud800-\udbff][\udc00-\udfff]|[^])"
	+ "(?:[\u0300-\u036f\u0591-\u05c7\u0610-\u061a\u064b-\u065f\u0670\u0900-\u0903\u093a-\u093c\u093e-\u094f\u0962\u0963\u0981-\u0983\u09bc-\u09cd"
	+ "\u0b82\u0bbe-\u0bcd\u0e31\u0e34-\u0e3a\u0e47-\u0e4e\u20d0-\u20ff\u3099\u309a\ufe00-\ufe0f]|\ud83c[\udffb-\udfff])*";
const LETTERS = new RegExp(LETTER + "(?:\u200d" + LETTER + ")*", "g");
/** The letters as they are seen: "é", a flag or a family is one, so that nothing is cut in the middle of it. */
export function signs(text) { return (text || "").match(LETTERS) ?? []; }

// Chinese and Japanese may be cut between any two characters, everything else between words.
const SIGNS = "\\u3040-\\u30ff\\u3400-\\u9fff\\uf900-\\ufaff\\uff00-\\uffef";
const PARTS = new RegExp("<[^>]*>|\\s+|[" + SIGNS + "]|[^\\s<" + SIGNS + "]+|<", "g");
const PLAIN = new RegExp("\\s+|[" + SIGNS + "]|[^\\s" + SIGNS + "]+", "g");
const sign = new RegExp("^[" + SIGNS + "]$");
/** The parts of a text, and the indexes of those it may end after. */
export function places(text, marked) {
	const parts = text.match(marked ? PARTS : PLAIN) ?? [], tag = p => marked && /^<./.test(p), ends = [];
	for (let i = 0; i < parts.length; i++) {
		if (tag(parts[i]) || /^\s/.test(parts[i])) continue;
		let n = i + 1;
		while (n < parts.length && tag(parts[n]) && parts[n] !== "<br/>") n++;
		if (n >= parts.length || sign.test(parts[i]) || sign.test(parts[n]) || /^\s/.test(parts[n]) || parts[n] === "<br/>") ends.push(i);
	}
	return { parts, ends };
}
/** The first `count` words and "…". Open tags are closed. */
export function cut(p, count, marked, dots = "…") {
	if (count <= 0) return dots;
	const kept = p.parts.slice(0, p.ends[count - 1] + 1), open = [];
	if (marked) for (const t of kept) {
		if (/^<[biu]>$/i.test(t)) open.push(t[1]);
		else if (/^<\/[biu]>$/i.test(t)) open.pop();
	}
	const text = kept.join("").replace(/[\s,;:–—-]+$/, "");
	// The ";" of an "&amp;" at the end was not punctuation: put it back.
	return (marked ? text.replace(/(&[a-z]+|&#x?\w+)$/i, "$1;") : text) + dots + open.reverse().map(t => "</" + t + ">").join("");
}

/** How long a notice is shown, in milliseconds: long enough to read, less while others wait. */
export function patience(summary, body, waiting) {
	const all = 4600 + 34 * Math.min(170, (summary || "").length + plain(body).length);
	return Math.round(waiting ? Math.max(2500, all * 0.5) : Math.max(5000, all));
}
/** Whether a button leads somewhere else, so that the island closes. */
export const leads = word => /\b(open|show|view|play|watch|join|call|answer|go to|read|see|details|reply)\b/i.test(word || "");
/** Cut to a few whole words, for a button. */
export function short(text, most = 32) {
	if (text.length <= most) return text;
	const at = text.lastIndexOf(" ", most);
	return (at > most / 3 ? text.slice(0, at) : signs(text).slice(0, most).join("")).trim() + "…";
}
