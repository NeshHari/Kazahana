pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// Your own currency, for the converter, the launcher's sums and Utakata alike. It is kept in
// ~/.config/utakata/utakata.toml. Only Utakata reads and writes that file, so this asks
// Utakata, at the start and whenever the file changes.
//   Money.code            "GBP", or "" for none
//   Money.choose("GBP")   or "none"
Singleton {
	id: root
	property string code: ""
	// { value: "GBP", name: "British pound", example: "1 234.50 GBP" }, the most used first.
	property var all: []
	readonly property var now: all.find(m => m.value === (code || "none")) ?? null
	property string wrong: ""

	function choose(value: string) {
		if (telling.running) return;
		telling.command = ["utakata", "settings", "set", "currency", value];
		telling.running = true;
	}
	function look() { if (asking.running) asking.again = true; else asking.running = true; }
	Component.onCompleted: look()

	// The first command creates the file if there is none, with the currency of this country.
	Process {
		id: asking
		property bool again: false
		command: ["sh", "-c", "utakata settings >/dev/null 2>&1; exec utakata settings get currency --json"]
		stdout: StdioCollector { id: heard; waitForEnd: true }
		onExited: code => {
			if (!code) {
				const said = JSON.parse(heard.text);
				root.code = said.value === "none" ? "" : said.value;
				root.all = said.choices.map(c => ({ value: c.value, name: c.shows.replace(/ \([A-Z]{3}\)$/, ""), example: c.example }));
				// A file that did not exist at the start is not watched yet.
				if (!file.there) { file.watchChanges = false; file.watchChanges = true; file.look(); }
			}
			if (again) { again = false; Qt.callLater(root.look); }
		}
	}
	Process {
		id: telling
		stderr: StdioCollector { id: told; waitForEnd: true }
		onExited: code => root.wrong = code ? told.text.trim() : ""
	}
	Watched {
		id: file
		property bool there: false
		path: Desk.home + "/.config/utakata/utakata.toml"
		onLoaded: { if (there) root.look(); there = true; }
	}
}
