pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import qs.seseragi
import qs.shot

// Screenshots. A key takes a picture of the screen in use and opens it in ShotEditor, over that
// screen, to choose a part and draw on it. The picture is a file in memory that only its owner
// can read, and is deleted with the editor. A copied one stays until its notice closes, so that
// it can still be saved.
Singleton {
	id: root
	readonly property string script: Desk.home + "/scripts/screenshot.sh"
	property var screen: null
	property string file: ""
	// "edit"; "save" saves the part as soon as it is chosen; "last" saves the same part as last time.
	property string way: "edit"
	readonly property bool busy: screen !== null
	// Where on the screen a picture from the shelf lies, to be drawn on again.
	property var laid: null

	// From a key: "shot", "shot save", "shot last". From the script: "shot kept FILE".
	function asked(words: var) {
		if (words[0] === "kept") kept(words.slice(1).join(" "));
		else open(words[0] ?? "edit");
	}
	// Asked for while the last editor is still closing.
	property string next: ""
	function open(what: string) {
		if (busy) { if (editor.item?.rise()) return; if (editor.item?.gone) next = what || "edit"; return; }
		way = ["save", "last"].includes(what) ? what : "edit";
		begin();
		// Close what the island has open, so that it is not in the picture.
		if (Desk.panel) { Desk.close(); calm.start(); } else look();
	}
	// Shows the window at once, so that it is there when the picture is.
	function begin() {
		again.stop();
		const on = here;
		// A window cannot move to another screen, so make a new one if the screen has changed.
		if (meant !== on) { editor.active = false; meant = on; }
		screen = on;
		editor.active = true;
	}
	function look() {
		camera.to = Desk.runtime + "/shot-" + Date.now() + ".ppm";
		camera.command = ["sh", "-c", 'umask 077; exec grim -t ppm -o "$1" "$2"', "shot", screen.name, camera.to];
		camera.running = true;
	}
	// Draws on a saved picture. It lies in the middle of the screen, pixel for pixel, and the result
	// is a new picture. `dense` is the screen pixels per unit.
	function edit(path: string, dense: real) {
		if (busy) return;
		way = "edit";
		begin();
		Desk.close();
		table.dense = dense;
		table.to = Desk.runtime + "/shot-" + Date.now() + ".png";
		table.command = [
			"watari", "shelf", "sheet", path, Math.round(screen.width * dense) + "x" + Math.round(screen.height * dense), table.to
		];
		table.running = true;
	}
	function close() {
		laid = null; edges = null;
		if (file) Quickshell.execDetached(["rm", "-f", "--", file]);
		file = ""; screen = null;
		editor.active = false;
		if (next) { const what = next; next = ""; open(what); } else again.restart();
	}
	// The file the finished picture is written to, before the script copies or saves it.
	function done(of: string): string { return of.replace(/\.[a-z]+$/, "-done.ppm"); }
	function give(picture: string, where: string, dots: size) {
		keeper.createObject(
			root,
			{
				where: where, size: Math.round(dots.width) + " × " + Math.round(dots.height),
				command: [script, where, picture, dots.width, dots.height]
			}
		);
		if (editor.item) editor.item.kept = true;
	}
	function fail(why: string) {
		tell.createObject(root, { app: "Screenshot", title: "No screenshot", body: why, icon: "dialog-error" });
		close();
	}
	// The script has saved a picture of every screen. It flies into the island from the screen in use.
	function kept(path: string) {
		const all = Quickshell.screens, x = Math.min(...all.map(s => s.x)), y = Math.min(...all.map(s => s.y)),
			on = all.find(s => Desk.isHere(s)) ?? all[0];
		Sounds.play("take");
		fly(
			on, path, Qt.rect(0, 0, on.width, on.height),
			Qt.rect(x, y, Math.max(...all.map(s => s.x + s.width)) - x, Math.max(...all.map(s => s.y + s.height)) - y)
		);
		say("save", path, all.length > 1 ? "Every screen" : "The whole screen");
	}
	// Flies a picture into the island. `gone` is called when it has arrived.
	property var flying: null
	function fly(on: var, path: string, part: rect, whole: rect, gone) {
		flown();
		flying = { screen: on, file: path, part: part, whole: whole, gone: gone };
	}
	function flown() { const f = flying; flying = null; if (f?.gone) f.gone(); }
	LazyLoader {
		activeAsync: root.flying !== null
		Flight {
			screen: root.flying?.screen ?? Quickshell.screens[0]
			file: root.flying?.file ?? ""
			part: root.flying?.part ?? Qt.rect(0, 0, 1, 1)
			whole: root.flying?.whole ?? Qt.rect(0, 0, 1, 1)
			onOver: Qt.callLater(root.flown)
		}
	}

	// The part of last time, on this screen, for "as last time".
	function keep(on: var, p: var) {
		Memory.put("shotPart", { screen: on.name, x: p.x, y: p.y, width: p.width, height: p.height, of: [on.width, on.height] });
	}
	function last(on: var): var {
		const p = Memory.data.shotPart;
		return p && on && p.screen === on.name && p.of[0] === on.width && p.of[1] === on.height ? p : null;
	}

	// Waits until the island has closed, at most 0.42 seconds.
	FrameAnimation {
		id: calm
		onTriggered: if (currentFrame > 2 && (Water.moving === 0 || elapsedTime > 0.42)) { stop(); root.look(); }
	}
	Process {
		id: camera
		property string to: ""
		onExited: code => {
			// Half a file is still a picture of the screen: delete it.
			if (code || !root.busy) { Quickshell.execDetached(["rm", "-f", "--", to]); if (code) root.fail("The screen could not be read."); return; }
			root.file = to;
			seeker.command = ["watari", "shot", "lines", to];
			seeker.running = true;
		}
	}
	// The straight edges in the picture, found a moment later, before you can drag.
	property var edges: null
	Process {
		id: seeker
		stdout: StdioCollector { onStreamFinished: { try { root.edges = JSON.parse(text); } catch (e) { root.edges = null; } } }
	}
	function found(dense: real): var {
		const all = edges, units = l => [l[0] / dense, l[1] / dense, l[2] / dense];
		return all ? { x: all.x.map(units), y: all.y.map(units) } : { x: [], y: [] };
	}
	Process {
		id: table
		property string to: ""
		property real dense: 1
		stdout: StdioCollector { id: place; waitForEnd: true }
		stderr: StdioCollector { id: wrong; waitForEnd: true }
		onExited: code => {
			if (/\/copied-\d+\.png$/.test(table.command[3])) Quickshell.execDetached(["rm", "-f", "--", table.command[3]]);
			if (code) { root.fail(wrong.text.trim().replace(/^watari: /, "") || "The picture could not be read."); return; }
			if (!root.busy) { Quickshell.execDetached(["rm", "-f", "--", to]); return; }
			const p = JSON.parse(place.text);
			root.laid = { x: p.x / dense, y: p.y / dense, width: p.w / dense, height: p.h / dense };
			root.file = to;
		}
	}
	// The next window is made ahead of time for the screen in use, bit by bit while nothing moves,
	// so that the key only has to show it. Every picture gets a new one.
	readonly property var here: Quickshell.screens.find(s => Desk.isHere(s)) ?? Quickshell.screens[0]
	property var meant: null
	onHereChanged: if (!busy) again.restart()
	Timer {
		id: again
		interval: 1500
		running: true
		repeat: true
		onTriggered: if (Water.moving === 0 && !Desk.panel) {
			stop();
			if (root.busy) return;
			if (root.meant !== root.here) { editor.active = false; root.meant = root.here; }
			editor.loading = true;
		}
	}
	// The screen it is open on has gone.
	Connections {
		target: Quickshell
		function onScreensChanged() { if (root.busy && !Quickshell.screens.includes(root.screen)) root.close(); }
	}
	LazyLoader {
		id: editor
		ShotEditor { screen: root.meant; visible: root.screen !== null; file: root.file; way: root.way; laid: root.laid }
	}

	// --- Afterwards.
	// Watari makes the PNG, and a notice says how it went.
	Component {
		id: keeper
		Process {
			property string where
			property string size
			running: true
			stdout: StdioCollector { id: path; waitForEnd: true }
			stderr: StdioCollector { id: failed; waitForEnd: true }
			onExited: code => {
				if (code)
					tell.createObject(
						root,
						{
							app: "Screenshot", title: code === 3 ? "Copied, but not saved" : "No screenshot",
							body: failed.text.trim().split("\n").pop() || "It could not be saved.", icon: "dialog-error"
						}
					);
				else root.say(where, path.text.trim(), size);
				destroy();
			}
		}
	}
	function say(where: string, path: string, size: string) {
		(where === "save" ? tell : loan).createObject(root, {
			app: "Screenshot", title: where === "save" ? "Saved and copied" : "Copied", body: size, icon: path,
			actions: where === "save" ? [["open", "Open it"], ["draw", "Draw on it"], ["show", "On the shelf"]]
				: [["save", "Save it too"], ["draw", "Draw on it"]] })
			.chosen.connect(what => root.answered(what, path));
	}
	function answered(what: string, path: string) {
		if (what === "open") Desk.start(["xdg-open", path]);
		else if (what === "show") Kept.show(path);
		else if (what === "save") keeper.createObject(root, { where: "save", size: "", command: [script, "keep", path] });
		else if (what === "draw") edit(path, Quickshell.screens.find(s => Desk.isHere(s))?.devicePixelRatio ?? 1);
	}
	Component { id: tell; Tell { } }
	// A copied picture is deleted with its notice, unless "Save it too" or "Draw on it" was chosen.
	Component {
		id: loan
		Tell {
			id: lent
			Component.onDestruction: if (!["save", "draw"].includes(lent.answer)) Quickshell.execDetached(["rm", "-f", "--", lent.icon])
		}
	}

	// For the check: qs ipc -c island call shots state
	IpcHandler { target: "shots"; function state(): string { return root.busy ? editor.item?.says() ?? "" : ""; } }
}
