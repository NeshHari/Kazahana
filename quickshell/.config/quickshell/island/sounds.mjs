// Which sound something in the island makes, and from where. Which note that is, how loud, and what is left out
// when many come at once is for the engine to say: suikin/src/turns.rs.

// One action, one sound. Of what happens in the same moment, the one furthest along this list is
// heard: releasing a button that closes the panel sounds as the panel closing.
const RANK = [
	"move", "release", "press", "close", "open", "overview", "space", "off", "on", "choose", "take", "burst", "splash", "done", "notice",
	"no"
];
export const KINDS = RANK;
export function stronger(a, b) { return RANK.indexOf(b) > RANK.indexOf(a) ? b : a; }

// The sound for a change of panel, or "". `chose`: Enter was just pressed. The one that opens by
// itself to ask for a password is silent.
export function panel(before, now, chose) {
	if (before === now || before === "ask" || now === "ask") return "";
	if (before && chose) return "choose";
	return now === "overview" ? "overview" : !before ? "open" : !now ? "close" : "move";
}

// How far to the left (below 0) or right a sound comes from, for a place `x` on a screen `wide`
// pixels wide. The middle if either is not known.
export const SIDE = 0.35;
export function side(x, wide) {
	if (!Number.isFinite(x) || !Number.isFinite(wide) || wide <= 0) return 0;
	return Math.max(-SIDE, Math.min(SIDE, (2 * x / wide - 1) * SIDE));
}

// Reads the word from the key or `watari ui sounds …`: a set, a volume in percent, or nothing for
// the next set.
export function chosen(word, now, sets) {
	if (sets.includes(word)) return { set: word };
	if (/^\d{1,3}$/.test(word ?? "")) return { volume: Math.min(100, Number(word)) / 100 };
	return word ? {} : { set: sets[(sets.indexOf(now) + 1) % sets.length] };
}
