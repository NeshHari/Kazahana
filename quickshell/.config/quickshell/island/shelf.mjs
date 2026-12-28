// The texts of the shelf, and where things stand on it, without Qt, so that node can test it:
// node --test quickshell/.config/quickshell/island/tests/shelf.test.mjs

const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const two = n => String(n).padStart(2, "0");
const midnight = ms => { const d = new Date(ms); return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime(); };
const daysAgo = (ms, now) => Math.round((midnight(now) - midnight(ms)) / 864e5);

/** 1.2 MB, 340 KB: three digits at most. */
export function size(n) {
	if (n < 1000) return n + " B";
	for (const unit of ["KB", "MB", "GB", "TB"]) {
		n /= 1000;
		if (n < 999.5 || unit === "TB") return (n < 9.95 && unit !== "KB" ? n.toFixed(1) : Math.round(n)) + " " + unit;
	}
}
/** 0:07, 12:30, 1:02:03 */
export function length(seconds) {
	const s = Math.max(0, Math.round(seconds)), h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60;
	return (h ? h + ":" + two(m) : m) + ":" + two(s % 60);
}
/** Short, for below a picture: "now", "5 min", "3 h", "Tue", "4 Dec", "2024". */
export function age(ms, now) {
	const min = Math.floor((now - ms) / 60000), ago = daysAgo(ms, now), d = new Date(ms);
	if (min < 1) return "now";
	if (min < 60) return min + " min";
	if (ago === 0) return Math.floor(min / 60) + " h";
	if (ago === 1) return "yesterday";
	if (ago < 7) return DAYS[d.getDay()].slice(0, 3);
	return d.getFullYear() === new Date(now).getFullYear() ? d.getDate() + " " + MONTHS[d.getMonth()].slice(0, 3) : String(d.getFullYear());
}
/** In full: "Today at 15:04", "Yesterday at 9:12", "Tuesday at 18:00", "4 December at 10:00". */
export function when(ms, now) {
	const ago = daysAgo(ms, now), d = new Date(ms), at = " at " + two(d.getHours()) + ":" + two(d.getMinutes());
	if (now - ms < 60000 && now >= ms - 5000) return "Just now";
	if (ago === 0) return "Today" + at;
	if (ago === 1) return "Yesterday" + at;
	if (ago > 1 && ago < 7) return DAYS[d.getDay()] + at;
	return d.getDate() + " " + MONTHS[d.getMonth()] + (d.getFullYear() === new Date(now).getFullYear() ? "" : " " + d.getFullYear()) + at;
}

// Each type of file: its symbol, its colour and its name.
const TYPES = {
	image: ["image", "sky", "Picture"], video: ["movie", "mauve", "Video"], pdf: ["picture_as_pdf", "red", "PDF"],
	audio: ["music_note", "green", "Sound"],
	archive: ["folder_zip", "yellow", "Archive"], text: ["description", "blue", "Text"], folder: ["folder", "peach", "Folder"],
	program: ["terminal", "teal", "Program"], other: ["draft", "lavender", "File"]
};
const type = item => TYPES[item?.type] ?? TYPES.other;
export const symbol = item => item?.coming ? "downloading" : type(item)[0];
export const hue = item => type(item)[1];
/** Its title. A screenshot's file name is only the time, which facts() gives anyway. */
export function title(item) {
	if (!item) return "";
	if (item.kind === "shot") return "Screenshot";
	if (item.kind === "recording") return "Recording";
	return item.name;
}
/** As much of a text as fits, without its middle: "Photos from...garden.zip". With three dots, as in notices/Words.qml. */
export function middle(text, fits) {
	if (fits(text)) return text;
	const all = Array.from(text);
	const cut = n => (all.slice(0, Math.ceil(n / 2)).join("") + "..." + all.slice(all.length - Math.floor(n / 2)).join("")).replace(/\s*\.\.\.\s*/, "...");
	let low = 0, high = all.length;
	while (low < high) { const n = Math.ceil((low + high) / 2); if (fits(cut(n))) low = n; else high = n - 1; }
	return cut(low);
}
/** Its details: when, how long, how large. */
export function facts(item, now) {
	if (!item) return [];
	if (item.coming) return ["On its way", item.size ? size(item.size) + " so far" : ""].filter(Boolean);
	const all = [when(item.when, now)];
	if (item.seconds > 0) all.push(length(item.seconds) + " long");
	if (item.w > 0 && item.type !== "pdf") all.push(item.w + " × " + item.h);
	if (item.type === "folder") all.push(item.items === 1 ? "1 item" : (item.items ?? 0) + " items");
	else all.push(size(item.size));
	if (!item.w && item.type !== "folder") all.push(item.ext ? item.ext.toUpperCase() : type(item)[2]);
	return all;
}
/** The title of a notice about a failed recording. Watari's message begins with "The recording" when a file was saved all the same (record/film.rs). */
export function unsaved(problem) {
	if (problem.startsWith("The recording cannot be played")) return "Recording cannot be played";
	return problem.startsWith("The recording ") ? "Recording kept" : "No recording";
}
/** A path as a file:// address, with #, %, ? and spaces escaped. */
export const uri = path => "file://" + path.split("/").map(encodeURIComponent).join("/");
/**
 * The path of a file:// address. It always begins with "/", so no program can take it for an
 * option. "" if it is not a file on this machine or its name is not UTF-8. A % that begins no
 * escape is kept as it is.
 */
export function path(address) {
	const at = /^file:\/\/(?:localhost)?(\/[^?#]*)/i.exec(address ?? "");
	if (!at) return "";
	try {
		const p = decodeURIComponent(at[1].replace(/%(?![0-9a-f]{2})/gi, "%25"));
		return p.includes("\0") ? "" : p;
	} catch (e) {
		return "";
	}
}
/** Whether the large view shows its first lines. */
export const readable = item => item?.type === "text";

// --- Where the files stand. They are small, in a row, and the chosen one is large; on the
// way from one to the next both are in between. Everything follows from the position "at",
// so the movement can stop or turn back anywhere.
export const SMALL = 112, LARGE = 206, GAP = 14, ROOM = 12;
/** Its width divided by its height, limited so that nothing is a strip or a tower. */
export function ratio(item) {
	if (!item || !(item.w > 0 && item.h > 0)) return item?.type === "folder" ? 1.12 : 0.78;
	return Math.max(0.56, Math.min(1.9, item.w / item.h));
}
/** Where each begins if all are small, and as the last entry where the next would begin. */
export function sums(items) {
	const all = [0];
	for (let i = 0; i < items.length; i++) all.push(all[i] + ratio(items[i]) * SMALL + GAP);
	return all;
}
export function near(i, at) { const t = Math.max(0, 1 - Math.abs(i - at)); return t * t * (3 - 2 * t); }
/** How much wider item i is than when small, including the room round it. */
function more(sums, i, at, swell) {
	if (i < 0 || i > sums.length - 2) return 0;
	return near(i, at) * swell * ((sums[i + 1] - sums[i] - GAP) / SMALL * (LARGE - SMALL) + 2 * ROOM);
}
/** Where item i begins, before the row is shifted. */
export function start(sums, i, at, swell) {
	const low = Math.floor(at);
	return sums[i] + (i > low ? more(sums, low, at, swell) : 0) + (i > low + 1 ? more(sums, low + 1, at, swell) : 0)
		+ near(i, at) * swell * ROOM;
}
/** How far the row is shifted: the chosen one in the middle, but no gap before the first or after the last. */
export function shift(sums, at, swell, width) {
	const n = sums.length - 1;
	if (n < 1) return 0;
	const low = Math.max(0, Math.min(n - 1, Math.floor(at))), next = Math.min(n - 1, low + 1), f = Math.max(0, Math.min(1, at - low));
	const middle = i => start(sums, i, at, swell) - near(i, at) * swell * ROOM
		+ (sums[i + 1] - sums[i] - GAP + more(sums, i, at, swell)) / 2;
	const whole = sums[n] - GAP + more(sums, Math.floor(at), at, swell) + more(sums, Math.floor(at) + 1, at, swell);
	if (whole <= width) return (width - whole) / 2;
	const a = middle(low), want = width / 2 - (a + (middle(next) - a) * f);
	return Math.min(0, Math.max(width - whole, want));
}
/** A box of this shape, as large as fits the room but never larger than it is. */
export function fitted(w, h, roomW, roomH) {
	if (!(w > 0 && h > 0)) return { w: roomW, h: roomH };
	const s = Math.min(1, roomW / w, roomH / h);
	return { w: Math.round(w * s), h: Math.round(h * s) };
}
/** The part of a window that is on the screen, or null if that is under 16 px wide or high. */
export function within(win, screen) {
	if (!win || !screen) return null;
	const x = Math.max(win.x, screen.x), y = Math.max(win.y, screen.y);
	const w = Math.min(win.x + win.w, screen.x + screen.w) - x, h = Math.min(win.y + win.h, screen.y + screen.h) - y;
	return w >= 16 && h >= 16 ? { x, y, w, h } : null;
}
