//@ pragma UseQApplication
//@ pragma Env QT_QUICK_CONTROLS_STYLE=Basic
//@ pragma Env QT_WAYLAND_FRAME_CALLBACK_TIMEOUT=2000
// The lock. It is a separate program, so nothing that happens to the island can
// open it. If it crashes, the desktop stays locked until lock.sh has started it
// again. Run by ~/scripts/lock.sh.
//
// Only PAM opens it: "right" is set in one place, where PAM says Success, and
// unlock() does nothing without it. What it looks like is in parts/Door.qml.
// FRAME_CALLBACK_TIMEOUT: see shell.qml.

import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.Pam
import QtQuick
import qs
import qs.parts
import qs.seseragi

ShellRoot {
	id: root
	property bool right: false
	readonly property string run: Quickshell.env("XDG_RUNTIME_DIR") + "/island"
	// It must not reload when a file changes: that would throw away a half-typed password.
	// ISLAND_MOTION_SPEED is as in shell.qml, but never so slow that the lock does not open.
	Component.onCompleted: {
		Quickshell.watchFiles = false;
		Water.speed = Math.max(0.05, Number(Quickshell.env("ISLAND_MOTION_SPEED")) || 1);
	}

	// lock.sh waits for this file before it lets the machine sleep. It is emptied only when
	// the lock is opened, which is how lock.sh tells that from a crash.
	FileView { id: done; path: Quickshell.env("ISLAND_NO_MARKER") ? "" : root.run + "/locked"; blockWrites: true; printErrors: false }

	// After two crashes within 8 seconds of starting, the lock comes up without the
	// bird's world, in case that is what crashes it.
	property bool plain: false
	// The first start, over the desktop, and not a restart after a crash.
	property bool first: false
	DoorPaper { id: papers }
	FileView {
		id: tries
		path: root.run + "/lock-tries"
		blockLoading: true; blockWrites: true; printErrors: false
		Component.onCompleted: { const n = Number(text()) || 0; root.plain = n >= 2; root.first = n === 0; setText(String(n + 1)); }
	}
	Timer { interval: 8000; running: true; onTriggered: tries.setText("0") }

	DoorTalk {
		id: word
		onEntered: text => root.enter(text)
		onAsked: what => {
			if (what === "stop") root.stop();
			else if (what === "back") word.leave();
			else line.say({ "do": what });
		}
	}

	// --- PAM. An answer is kept until PAM asks for it. One entered while another is
	// still being checked is tried next.
	property var kept: null
	// How many answers were entered, and how many when PAM last began. Each answer gets
	// one try, even if PAM ends without having asked for it.
	property int given: 0
	property int begun: 0
	// PAM asks for something other than the password: a code, or a new password.
	property bool asking: false
	property string told: ""
	property double until: 0
	readonly property string service: Quickshell.env("ISLAND_PAM") || "login"

	function enter(text: string) {
		if (right) return;
		// An empty Enter never answers a hidden question: PAM would count it as a wrong try.
		if (pam.active && !text && !(asking && pam.responseVisible)) return;
		if (pam.active && asking) {
			word.busy = true;
			asking = false;
			word.wanted = "Type your password";
			pam.respond(text);
			word.typed = "";
			return;
		}
		// With nothing typed, PAM may still ask for a finger or a security key.
		kept = text || null; given++;
		if (pam.active) { word.typed = ""; return; }
		begin();
		word.typed = "";
	}
	function begin() {
		told = ""; until = 0; word.bad = false; word.say = ""; word.symbol = "";
		word.busy = true; begun = given; word.barred = false;
		// Has the island load its copy of the lock's picture now, in case the password is right.
		line.say({ prepare: true });
		if (!pam.start()) { kept = null; refuse(broken, "error"); }
	}
	function stop() {
		kept = null;
		if (!pam.active || right) return;
		pam.abort();
		asking = false; word.busy = false; word.say = ""; word.symbol = ""; word.wanted = "Type your password";
	}
	function refuse(why: string, sign: string) {
		if (right) return;
		asking = false; word.wanted = "Type your password";
		word.refuse(why, sign);
		word.busy = false;
	}
	readonly property string missing: "Passwords cannot be checked. Ctrl+Alt+F3 opens a text login."
	readonly property string broken: absent > 1 ? missing : "The password could not be checked. Try again, or Ctrl+Alt+F3 for a text login."

	// Puts PAM's messages in our words.
	function heard(text: string, wrong: bool) {
		const minutes = /(\d+) minutes? left/i.exec(text);
		if (minutes) { until = Date.now() + Number(minutes[1]) * 60000; return; }
		if (/locked/i.test(text)) { told = "Too many tries. Wait a little."; return; }
		if (/fail|not recogni|no match/i.test(text) && /finger/i.test(text)) { told = "That finger was not it"; return; }
		if (wrong) { told = text.trim().slice(0, 160); return; }
		if (/finger|swipe/i.test(text)) { word.symbol = "fingerprint"; word.say = "Put your finger on the reader"; }
		else if (/touch|insert|security key|device/i.test(text)) { word.symbol = "key"; word.say = "Touch your security key"; }
		else if (text.trim()) { word.symbol = "info"; word.say = text.trim().slice(0, 160); }
	}
	function not(): string { return until > Date.now() ? waiting() : told || word.miss(); }
	// pam_faillock counts the wrong tries and locks the account after "deny" of them. Where it
	// is not in use there is no list to read, and no message about it.
	readonly property string rules: "/etc/security/faillock.conf"
	FileView { id: limits; path: root.rules; blockLoading: true; printErrors: false }
	function limit(name: string, usual: int): int {
		return Number(new RegExp("^\\s*" + name + "\\s*=\\s*(\\d+)", "m").exec(limits.text())?.[1] ?? usual);
	}
	Process {
		id: counted
		command: ["faillock", "--user", Quickshell.env("USER")]
		stdout: StdioCollector {
			onStreamFinished: {
				const n = text.split("\n").filter(l => /\sV\s*$/.test(l)).length, most = root.limit("deny", 3),
					wait = Math.ceil(root.limit("unlock_time", 600) / 60);
				// Only while the message it belongs to is still there.
				if (!n || !word.bad || word.say !== root.plainly) return;
				if (most - n === 1)
					word.say += ". One more, and it makes you wait "
						+ (wait > 1 ? wait + " minutes" : wait ? "a minute" : "until somebody unlocks it");
			}
		}
	}
	property string plainly: ""
	function waiting(): string {
		const m = Math.ceil((until - Date.now()) / 60000);
		return "Too many tries. It lets you in again at " + Qt.formatTime(new Date(until), "HH:mm")
			+ (m > 1 ? ", in " + m + " minutes" : ", in a minute");
	}
	SystemClock {
		precision: SystemClock.Minutes
		onDateChanged: {
			line.look();
			if (!root.until || !word.say) return;
			if (root.until > Date.now()) word.say = root.waiting();
			else { root.until = 0; word.barred = false; word.say = "You can try again"; word.symbol = "lock_open"; }
		}
	}

	PamContext {
		id: pam
		config: root.service
		onActiveChanged: if (!active && root.kept !== null) Qt.callLater(root.again)
		onPamMessage: {
			if (!responseRequired) { root.heard(message, messageIsError); return; }
			// What was typed is the password. A code, or a question whose answer may be seen, is asked for separately.
			if (root.kept !== null && !responseVisible && !DoorKeys.code(message)) {
				const k = root.kept;
				root.kept = null;
				word.say = "";
				word.symbol = "";
				respond(k);
				return;
			}
			root.asking = true;
			if (!/pass(word|phrase)/i.test(message)) word.wanted = message.replace(/[:\s]+$/, "").slice(0, 80);
			word.busy = false;
		}
		onCompleted: result => {
			if (result === PamResult.Success) {
				root.right = true;
				root.kept = null;
				word.typed = "";
				word.say = "";
				word.symbol = "";
				word.open = true;
				word.busy = false;
				return;
			}
			const many = result === PamResult.MaxTries && !root.told && !root.until;
			root.refuse(
				many ? "Too many tries. Wait a little." : result === PamResult.Error ? root.broken : root.not(),
				root.until || many ? "hourglass_top" : "close"
			);
			word.barred = root.until > Date.now();
			root.plainly = word.say;
			if (!root.until && !many && !root.told && result !== PamResult.Error && !counted.running) counted.running = true;
			if (root.kept !== null) Qt.callLater(root.again);
		}
		onError: root.refuse(root.broken, "error")
	}
	function again() {
		if (kept === null || pam.active || right) return;
		if (given === begun) kept = null; else begin();
	}
	// Without a file for the service PAM refuses everything. Better to say so before you type.
	property int absent: 0
	component Rule: FileView {
		printErrors: false
		onLoadFailed: if (++root.absent === 2) { word.say = root.missing; word.symbol = "error"; word.touch(); }
	}
	Rule { path: "/etc/pam.d/" + root.service }
	Rule { path: "/usr/lib/pam.d/" + root.service }

	// --- In and out.
	property bool seen: false
	DoorLine { id: line; onShown: { root.seen = true; root.unlock(); } }
	// The state of the picture on each screen, for the island to go on from: positions and
	// speeds, and nothing of what was typed.
	property var shots: []
	property int away: 0
	function took(shot) {
		if (!right) return;
		away++;
		if (shot) shots = [...shots, shot];
		if (away < Quickshell.screens.length) return;
		if (!line.there || !shots.length) { unlock(); return; }
		line.say({ open: shots });
		patience.start();
	}
	// The first is how long the island has to draw it, the second a limit for the whole way out.
	Timer { id: patience; interval: 700 / Water.speed; onTriggered: root.unlock() }
	Timer { interval: 2500 / Water.speed; running: root.right; onTriggered: root.unlock() }
	// logind's LockedHint, for programs that lock themselves with the session, such as a password manager.
	// Set once the desktop confirms the lock (again by a lock that replaces a crashed one), and cleared
	// only when it opens. It is only a hint: nothing waits for it, and it may fail.
	function hint(on: bool) {
		Quickshell.execDetached([
			"sh", "-c",
			'command -v busctl >/dev/null && busctl --system --timeout=5 --allow-interactive-authorization=no call org.freedesktop.login1 /org/freedesktop/login1/session/auto org.freedesktop.login1.Session SetLockedHint b "$1" >/dev/null 2>&1',
			"sh", String(on)
		]);
	}
	function unlock() {
		if (!right || !lock.locked) return;
		done.setText(""); tries.setText("0");
		// The island was too slow to draw its picture, so it must not show it over the desktop later.
		if (!seen) line.say({ late: true });
		lock.locked = false;
		hint(false);
		line.say({ go: true });
		Qt.callLater(Qt.quit);
	}

	WlSessionLock {
		id: lock
		locked: true
		// If the desktop refuses the lock, lock.sh tries again, and reports it if that never works.
		// Quickshell emits secureChanged for a refusal too, even when "secure" was never true.
		onSecureChanged: if (secure) { if (done.path) done.setText("locked\n"); root.hint(true); } else if (!root.right) Qt.exit(1)
		WlSessionLockSurface {
			id: surface
			color: Theme.base
			Door {
				anchors.fill: parent
				talk: word
				plain: root.plain
				// The surface may get its screen only after it is made, and each screen has its own wallpaper.
				paper: surface.screen ? papers.of(surface.screen.name) : null
				comes: root.first ? papers.from(surface.screen?.name ?? "") : null
				known: root.plain ? {} : line.known
				onGone: {
					let how = null;
					try { how = state(); } catch (e) { console.warn("the living wallpaper's state could not be read:", e); }
					root.took(how && { screen: surface.screen?.name ?? "", state: how });
				}
			}
		}
	}
}
