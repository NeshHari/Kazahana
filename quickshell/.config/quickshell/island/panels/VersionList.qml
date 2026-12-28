import Quickshell
import Quickshell.Io
import QtQuick
import qs

// The page of the settings about the version of the desktop. `watari update` does all of it and knows all of it: here
// nobody is asked for a new one unless "Look" is pressed, or looking every day is on. What needs a password goes on in a terminal, which stays open.
Rows {
	id: root
	// { version, follow, daily, new, ready, back, stayed }, or null where Watari has no versions.
	property var it: null
	property string wrong: ""
	readonly property string fresh: it?.new && it.new !== it.version && it.new !== it.ready ? it.new : ""
	// With one that waits for the next login, the way back is first of all to stay.
	readonly property string back: it?.ready ? (it.ready === it.back ? "" : it.version) : it?.back ?? ""
	rows: !it ? [] : [
		{ head: "Kazahana " + it.version + (it.ready ? ". " + it.ready + " is ready: log out and in again, and it is on" : "") },
		...(
			fresh ? [{
				name: "update", title: fresh + " is there", line: "A terminal shows what is new and asks for your password",
				symbol: "deployed_code_update", does: "Update"
			}]
			: []
		),
		...(
			!fresh && !it.ready
				? [{
					name: "look", title: "Look for a newer one",
					line: looks.running ? "Looking…" : looked ? "This is the newest there is"
						: "Asks the server that your Kazahana folder came from",
					symbol: "travel_explore", does: "Look"
				}]
			: []
		),
		...(
			back ? [{
				name: "back", title: it.ready ? "Stay with " + back : "Back to " + back,
				line: (it.ready ? it.ready + " is not taken then" : "The one before the last update")
					+ ". A terminal asks for your password",
				symbol: "history", does: it.ready ? "Stay" : "Back"
			}]
			: []
		),
		{
			name: "steady", title: "Only finished versions",
			line: it.follow === "steady" ? "From one version to the next" : "Off: every change, even one made today",
			symbol: "verified", on: it.follow === "steady"
		},
		{
			name: "daily", title: "Look for a new one every day",
			line: it.daily ? "It tells you, and installs nothing" : "Off: it looks only when you ask", symbol: "event_repeat",
			on: it.daily
		}
	]
	function look() { asks.running = true; }
	Component.onCompleted: look()
	Process {
		id: asks
		command: ["watari", "update", "json"]
		stdout: StdioCollector { id: heard; waitForEnd: true }
		onExited: code => { try { root.it = code ? null : JSON.parse(heard.text); } catch (e) { root.it = null; } }
	}
	property bool looked: false
	Process {
		id: looks
		command: ["watari", "update", "look"]
		stderr: StdioCollector { id: why; waitForEnd: true }
		onExited: code => { root.wrong = code ? why.text.trim().split("\n")[0] : ""; root.looked = !code; root.look(); }
	}
	Process {
		id: tells
		stderr: StdioCollector { id: told; waitForEnd: true }
		onExited: code => { root.wrong = code ? told.text.trim().split("\n")[0] : ""; root.look(); }
	}
	onTurned: (name, on) => {
		if (tells.running) return;
		it = Object.assign({}, it, name === "daily" ? { daily: on } : { follow: on ? "steady" : "newest" });
		tells.command = ["watari", "update", ...(name === "daily" ? ["daily", on ? "on" : "off"] : [on ? "steady" : "newest"])];
		tells.running = true;
	}
	onPressed: name => {
		if (name === "look") { looks.running = true; return; }
		Desk.start([
			Desk.home + "/scripts/terminal.sh", "--gtk-single-instance=false", "-e", "sh", "-c",
			'watari update "$@"; echo; echo "Press Enter to close."; read x', "sh", ...(name === "back" ? ["back"] : [])
		]);
		Desk.close();
	}
}
