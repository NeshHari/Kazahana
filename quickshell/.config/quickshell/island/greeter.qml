//@ pragma Env QT_QUICK_CONTROLS_STYLE=Basic
//@ pragma Env QT_WAYLAND_DISABLE_WINDOWDECORATION=1
//@ pragma Env QT_WAYLAND_FRAME_CALLBACK_TIMEOUT=2000
// The login screen, for greetd: name, password and which desktop. "setup.sh login" installs it.
// It looks like the lock (parts/Door), with the wallpaper and theme the desktop had last, which
// Greeting.qml wrote into /var/cache/island-login. That folder is this program's XDG_STATE_HOME
// (watari/greetd.toml), so Theme.qml finds the theme there.
// FRAME_CALLBACK_TIMEOUT: see shell.qml.

import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.Greetd
import QtQuick
import qs
import qs.parts
import qs.seseragi

ShellRoot {
	id: root
	// From the last login: {"user": "...", "desktop": "..."}
	property var last: ({})
	property string user: last.user ?? ""
	property string desktop: last.desktop ?? "xmonad"
	property var kept: null
	property var there: ["xmonad"]
	property bool ready: false

	FileView {
		id: memory
		path: (Quickshell.env("ISLAND_GREETER") || "/var/cache/island-greeter") + "/last.json"
		blockLoading: true; printErrors: false
		Component.onCompleted: try { root.last = JSON.parse(text()) ?? {}; } catch (e) {}
	}
	Process {
		running: true; command: ["watari", "list"]
		stdout: StdioCollector {
			onStreamFinished: {
				const l = text.split("\n").filter(l => l && !l.includes("not installed")).map(l => l.split(" ")[1]).filter(
					d => !(Memory.data.without ?? []).includes(d)
				);
				if (l.length) { root.there = l; if (!l.includes(root.desktop)) root.desktop = l[0]; }
			}
		}
	}
	function step(by: int) { desktop = there[(Math.max(0, there.indexOf(desktop)) + by + there.length) % there.length]; }

	DoorTalk {
		id: word
		// The field shows from the start, not only after a key.
		there: true
		// Longer than the lock's: people take their time here, and nothing else turns the screen off.
		usual: ({ wipe: 60, tired: 90, sleep: 120, dim: 180, dark: 300 })
		hidden: root.user !== ""
		wanted: root.question || (root.user ? "Type your password" : "Who is it? Type your name")
		onEntered: text => root.enter(text)
		onAsked: what => {
			if (what === "other") root.step(1);
			else if (word.open) return;
			// Escape at a question cancels the session too, or the next name would continue this one's.
			else if (what === "stop" || what === "back" && root.asking) {
				root.kept = null;
				root.asking = false;
				root.question = "";
				Greetd.cancelSession();
				word.busy = false;
				word.say = "";
				word.symbol = "";
			}
			else if (what === "back" && !word.busy) { root.user = ""; word.say = ""; word.symbol = ""; word.bad = false; word.wrong = 0; }
		}
	}
	function enter(text: string) {
		if (word.busy) return;
		if (!user) { if (text.trim()) { user = text.trim(); word.typed = ""; } return; }
		if (asking) { asking = false; question = ""; word.busy = true; word.typed = ""; Greetd.respond(text); return; }
		if (!text) return;
		kept = text;
		told = ""; word.barred = false;
		word.busy = true; word.bad = false; word.say = ""; word.typed = "";
		Greetd.createSession(user);
	}
	property bool asking: false
	// What PAM asks for, if it is not the password.
	property string question: ""
	// Set while PAM refuses even the right password, after too many wrong ones.
	property string told: ""
	function refuse(why: string) {
		kept = null; asking = false; question = "";
		word.refuse(told || why, told ? "hourglass_top" : "close"); word.barred = told !== "";
		word.busy = false;
	}

	Connections {
		target: Greetd
		function onAuthMessage(message, error, responseRequired, echoResponse) {
			if (!responseRequired) {
				// pam_faillock's two messages, in the lock's words. The time comes in the second.
				const minutes = /(\d+) minutes? left/i.exec(message);
				if (minutes)
					root.told = "Too many tries. It lets you in again at " + Qt.formatTime(new Date(Date.now() + minutes[1] * 60000), "HH:mm");
				else if (/locked/i.test(message)) root.told = "Too many tries. Wait a little.";
				else if (message.trim()) {
					word.symbol = /finger/i.test(message) ? "fingerprint" : "info";
					word.say = message.trim().slice(0, 160);
				}
				Greetd.respond("");
				return;
			}
			if (root.kept !== null && !echoResponse && !DoorKeys.code(message)) {
				const k = root.kept;
				root.kept = null;
				Greetd.respond(k);
				return;
			}
			// Something other than the password, such as a code.
			if (!/pass(word|phrase)/i.test(message)) root.question = message.replace(/[:\s]+$/, "").slice(0, 80);
			root.asking = true; word.say = ""; word.symbol = ""; word.busy = false;
		}
		function onAuthFailure(message) { root.refuse(word.miss()); }
		// After a wrong password greetd also reports that there is no session to cancel, which is ignored.
		// If a desktop does not start, you can type again.
		function onError(error) {
			if (word.open) { root.ready = false; word.open = false; Greetd.cancelSession(); }
			if (!word.bad) root.refuse(error);
		}
		function onReadyToLaunch() { root.ready = true; word.open = true; word.busy = false; }
	}
	function launch() {
		if (!ready) return;
		ready = false;
		memory.setText(JSON.stringify({ user: root.user, desktop: root.desktop }));
		memory.waitForJob();
		Greetd.launch(["watari", "run", root.desktop], [], true);
	}
	// Launches after 900 ms even if the picture is not done.
	Timer { interval: 900; running: root.ready; onTriggered: root.launch() }

	FloatingWindow {
		visible: true
		color: Theme.base
		Door {
			id: door
			anchors.fill: parent
			login: true
			talk: word
			paper: ({ path: Memory.data.wallpaper ?? "", living: true, arc: null, bright: Memory.data.bright })
			who: root.user
			keys: word.typed ? []
				: [...(root.there.length > 1 ? [["Tab", "Another desktop"]] : []), ...(root.user ? [["Esc", "Somebody else"]] : [])]
			onGone: root.launch()

			// The desktops to choose from, with a line under the chosen one.
			Item {
				id: choice
				readonly property int at: Math.max(0, root.there.indexOf(root.desktop))
				readonly property real one: 124 * door.unit
				x: Math.max(20, door.middle - width / 2)
				y: door.edgeRoom.y + door.edgeRoom.height - height
				width: root.there.length * one; height: 44 * door.unit
				Drop { id: mark; x: choice.at * choice.one + choice.one * 0.2; width: choice.one * 0.6; height: 3; feel: Water.drop }
				Rectangle {
					x: mark.left; width: mark.wide; y: parent.height - 5 * door.unit
					height: Math.max(2, 2.5 * door.unit); radius: height / 2
					color: door.groundInk
					antialiasing: true
				}
				Repeater {
					model: root.there
					MouseArea {
						required property string modelData
						required property int index
						x: index * choice.one; width: choice.one; height: choice.height
						cursorShape: Qt.PointingHandCursor
						onClicked: { root.desktop = modelData; door.listen(); }
						Label {
							anchors.centerIn: parent
							// As it is written everywhere else (Desk.kinds); the other two are small.
							text: parent.modelData === "hyprland" ? "Hyprland" : parent.modelData
							color: door.groundInk
							opacity: root.desktop === parent.modelData ? 1 : 0.78
							font {
								family: Theme.display
								pixelSize: 17 * door.unit
								weight: root.desktop === parent.modelData ? Theme.displayWeight : Font.Normal
								variableAxes: Theme.axes
							}
						}
					}
				}
			}
		}
	}
}
