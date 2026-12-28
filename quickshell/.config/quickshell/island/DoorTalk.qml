import QtQuick
import qs

// The state of the lock or the login: what is typed, the message about it, and whether the
// user is there. All screens share one, so a password begun on one screen can be finished on
// the next.
//
// Nothing here opens anything: entered() only tells lock.qml or greeter.qml.
QtObject {
	id: root
	property string typed: ""
	// Off while the login asks for the name, which is shown as it is typed.
	property bool hidden: true
	// What to type, shown while the field is empty.
	property string wanted: "Type your password"
	// The message below the field, and the symbol before it.
	property string say: ""
	property string symbol: ""
	// Wrong tries in a row.
	property int wrong: 0
	// The last one was wrong. True until you type again.
	property bool bad: false
	property bool busy: false
	// Too many wrong tries: PAM refuses even the right password for now.
	property bool barred: false
	property bool open: false
	signal entered(string text)
	// Escape, Tab and the media keys, by name: see Door.qml.
	signal asked(string what)

	// --- Back to sleep, step by step, in seconds since the last key or pointer move:
	//   wipe    a half-typed password is cleared
	//   tired   the bird's lids grow heavy, and the field fades
	//   sleep   the bird is asleep
	//   dim     the picture is dimmed to a half, and halfway to "dark" to about a quarter
	//   dark    it is black, and nothing is drawn any more
	// 0 leaves a step out. In ~/.local/state/island.json, any of them:
	//   "lock": { "wipe": 25, "tired": 30, "sleep": 40, "dim": 45, "dark": 57, "off": 60 }
	// "off" is when the screens are switched off, which Idle.qml does.
	property var usual: ({ wipe: 25, tired: 30, sleep: 40, dim: 45, dark: 57 })
	readonly property var times: {
		const mine = Memory.data.lock ?? {}, t = {};
		for (const n in usual) { const s = Number(mine[n] ?? usual[n]); t[n] = Number.isFinite(s) && s > 0 ? s * 1000 : 0; }
		return t;
	}
	// The user is there, or was a moment ago.
	property bool there: false
	property bool tired: false
	// How much of the light is left: 1, 0.5, 0.22 or 0.
	property real light: 1
	// The steps still to come, the next one first. All are timed from the last key and not from
	// the step before, so delays on a busy machine do not add up.
	property var steps: []
	property double since: 0
	function plan(from: var) {
		since = Date.now();
		const t = times, all = [];
		if (from) all.push([t.wipe, "wipe"], [t.tired, "tired"], [t.sleep, "sleep"]);
		all.push([t.dim, "dim"], [t.dim && t.dark > t.dim ? (t.dim + t.dark) / 2 : 0, "dimmer"], [t.dark, "dark"]);
		steps = all.filter(s => s[0] > 0).sort((a, b) => a[0] - b[0]);
		next();
	}
	function next() {
		away.stop();
		if (!steps.length) return;
		away.interval = Math.max(1, steps[0][0] - (Date.now() - since));
		away.start();
	}
	signal touched()
	function touch() { touched(); light = 1; tired = false; there = true; plan(true); }
	// Straight to asleep. The dim and dark steps follow at their usual times.
	function leave() { typed = ""; tired = false; there = false; plan(false); }
	readonly property Timer away: Timer {
		onTriggered: {
			// Not while a password is being checked, nor while the lock opens.
			if (root.busy || root.open) { root.plan(root.there); return; }
			const what = root.steps[0][1]; root.steps = root.steps.slice(1);
			if (what === "wipe") root.typed = "";
			else if (what === "tired") root.tired = true;
			else if (what === "sleep") { root.typed = ""; root.tired = false; root.there = false; }
			else root.light = what === "dim" ? 0.5 : what === "dimmer" ? 0.22 : 0;
			root.next();
		}
	}
	Component.onCompleted: plan(there)

	onTypedChanged: if (typed) { bad = false; if (!busy) { say = ""; symbol = ""; } touch(); }
	function refuse(why: string, sign: string) {
		say = why; symbol = sign; wrong++; bad = true; touch();
	}
	// What to say of a wrong password, before refuse() has counted it.
	function miss(): string {
		return (wrong === 0 ? "That was not it" : wrong === 1 ? "That was not it either" : "Still not it, " + (wrong + 1) + " tries so far")
			+ (DoorKeys.capitals ? ". Caps Lock is on" : "");
	}
	function enter() { touch(); if (!open) entered(typed); }
}
