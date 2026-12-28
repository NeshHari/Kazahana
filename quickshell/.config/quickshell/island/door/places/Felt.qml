import QtQuick
import qs.seseragi

// How many buds are open or lights are lit for what is typed. Each letter adds a random amount, so
// nobody can count the letters by them.
QtObject {
	id: root
	required property Item place
	// How many buds or lights there are.
	property int many: 1
	property real heat: 0
	property int had: 0
	// The heat from before the field was cleared for the check: the picture keeps it until PAM has answered.
	property real last: 0
	readonly property string mood: place.mood
	readonly property bool held: (mood === "looking" || mood === "open") && heat === 0
	// The field was emptied well before that, and the buds have closed by now: keep them closed.
	onMoodChanged: if (mood === "looking" && heat === 0 && grown.value < 0.5 * (1 - Math.exp(-last))) last = 0
	readonly property int letters: place.letters
	onLettersChanged: {
		const n = letters - had; had = letters;
		if (letters === 0) { last = heat; heat = 0; }
		else if (n > 0) for (let i = 0; i < Math.min(n, 40); i++) heat += (0.9 + 1.5 * Math.random()) / many;
		else for (let i = 0; i < Math.min(-n, 40); i++) heat = Math.max(0.9 / many, heat - (0.6 + 1.7 * Math.random()) / many);
	}
	// The order they open in, new for each lock.
	property var order: { const o = []; for (let i = 0; i < many; i++) o.splice(Math.floor(Math.random() * (i + 1)), 0, i); return o; }
	// How far number i is open, 0 to 1, when `all` (0 to 1) of the whole is.
	function part(i: int, all: real): real {
		const g = Math.max(0, Math.min(1, (all * (many + 2.2) - order[i]) / 2.2));
		return g * g * (3 - 2 * g);
	}

	readonly property Spring grown: Spring {
		to: root.mood === "asleep" || root.mood === "no" ? 0 : 1 - Math.exp(-(root.held ? root.last : root.heat))
		feel: root.mood === "no" ? [0.35, 0] : [0.8, 0]
		epsilon: 0.003
	}

	function state(): var { return { heat: heat, last: last, had: had, order: order }; }
	function take(s: var) { order = s.order; had = s.had; last = s.last ?? 0; heat = s.heat; }
}
