import QtQuick
import Quickshell.Io
import qs
import qs.picker
import qs.seseragi
import "../picker/kinds.mjs" as Kinds
import "../shelf.mjs" as Said

// What is in the selected file: the picture, the first page, a frame of the film or its first
// lines, and below that its type and when it was changed. What cannot be shown has its symbol.
Rectangle {
	id: root
	required property var file
	readonly property string path: file?.path ?? ""
	// The file that is shown, with its name and all: the one before stays until this one has been read.
	property var shown: null
	readonly property string name: shown?.name ?? (shown?.path ?? "").split("/").pop()
	function extOf(f: var): string { return f?.ext ?? (/\.([^./]+)$/.exec(f?.path ?? "")?.[1] ?? "").toLowerCase(); }
	readonly property var type: Kinds.file(extOf(shown))
	readonly property string look: Kinds.look(extOf(shown))
	function draws(f: var): bool { return ["picture", "page", "film"].includes(Kinds.look(extOf(f))); }
	readonly property bool drawn: draws(shown)
	property string content: ""
	property double changed: 0
	property bool there: false
	// The path that `content` belongs to, and whether that is the one shown.
	property string of: ""
	readonly property bool done: shown !== null && of === shown.path
	radius: Theme.round.card; color: Theme.raised
	border { width: 1; color: Theme.mix(Theme.raised, Theme.text, Theme.lightTheme ? 0.06 : 0.045) }
	onPathChanged: {
		if (!path) { bare(); shown = null; return; }
		wait.restart();
		// One that takes long is shown by its name alone.
		if (of && !slow.running) slow.start();
		else if (!of) shown = file;
	}
	// The same one, known anew: its size may be another.
	readonly property var known: file
	onKnownChanged: if (shown && path === shown.path) shown = known
	function bare() { there = false; content = ""; changed = 0; of = ""; slow.stop(); }
	Timer { id: slow; interval: 700; onTriggered: { root.bare(); root.shown = root.file; } }
	Component.onCompleted: { shown = file; wait.restart(); }
	Timer {
		id: wait
		interval: 90
		onTriggered: {
			if (!root.path || read.running) return;
			read.request = root.path;
			// Prints the time of the last change, then the content. A page or a film is opened by a program
			// with a limit on its memory and its time, and with one thread, as each takes memory. Of a film
			// the most typical of its first 25 frames: films often begin in black.
			const w = Math.ceil(stage.width * root.dots), h = Math.ceil(stage.height * root.dots);
			const small = ` | watari thumbnail ${w}x${h} | base64 -w0`, held = "ulimit -v 1572864; timeout 6 ";
			read.command = ["bash", "-o", "pipefail", "-c", 'stat -Lc %Y -- "$1" || exit 1; ' + ({
				picture: `timeout 6 watari thumbnail ${w}x${h} < "$1" | base64 -w0`,
				page: "(" + held + 'pdftoppm -png -f 1 -l 1 -scale-to ' + Math.max(w, h) + ' -- "$1" 2>/dev/null)' + small,
				film: "(" + held + 'ffmpeg -v error -threads 1 -filter_threads 1 -i "file:$1" -frames:v 1 -vf "thumbnail=25,scale=' + w
					+ ':-2" -f image2pipe -c:v png - 2>/dev/null)' + small,
				none: "true"
			}[Kinds.look(root.extOf(root.file))] ?? 'watari preview "$1"'), "preview", root.path];
			read.running = true;
		}
	}
	Process {
		id: read
		property string request
		stdout: StdioCollector { id: result; waitForEnd: true }
		onExited: {
			if (request !== root.path) { wait.restart(); return; }
			const end = result.text.indexOf("\n");
			slow.stop();
			// From one picture to the next nothing is empty in between, not for one frame.
			if (!root.drawn || !root.draws(root.file)) root.content = "";
			root.shown = root.file;
			root.changed = Number(result.text.slice(0, end)) * 1000;
			root.content = result.text.slice(end + 1);
			root.of = request;
			root.there = root.content !== "";
		}
	}

	readonly property real dots: Dots.of(root)
	readonly property real footY: height - 62
	Item {
		id: stage
		x: 12; y: 12; width: parent.width - 24; height: root.footY - 24
		Clip {
			// Pixel for pixel, as Watari made it for this screen.
			readonly property real part: made.implicitWidth > 0
				? Math.min(1 / root.dots, stage.width / made.implicitWidth, stage.height / made.implicitHeight)
				: 0
			anchors.centerIn: parent
			width: made.implicitWidth * part; height: made.implicitHeight * part
			Image {
				id: made; anchors.fill: parent
				source: root.drawn && root.content ? "data:image/png;base64," + root.content : ""
				cache: false; retainWhileLoading: true
			}
			opacity: appear.value
			Spring { id: appear; to: root.there ? 1 : 0; feel: Water.still; epsilon: 0.003 }
		}
		Label {
			anchors.fill: parent
			visible: !root.drawn && root.content !== ""
			verticalAlignment: Text.AlignTop; clip: true; elide: Text.ElideNone
			wrapMode: root.look === "code" ? Text.WrapAnywhere : Text.Wrap; lineHeight: root.look === "code" ? 1.2 : 1.3
			font {
				family: root.look === "code" ? Theme.mono : Theme.font
				pixelSize: root.look === "code" ? Theme.type.note : Theme.type.small
			}
			text: root.drawn ? "" : root.content
		}
		// Fades out where the text goes on.
		Rectangle {
			visible: !root.drawn && root.content !== ""
			y: parent.height - height; width: parent.width; height: 26
			gradient: Gradient {
				GradientStop { position: 0; color: Theme.alpha(Theme.raised, 0) }
				GradientStop { position: 1; color: Theme.raised }
			}
		}
		Column {
			anchors.centerIn: parent; spacing: 10
			visible: root.done && !root.content
			Token { anchors.horizontalCenter: parent.horizontalCenter; width: 72; height: 72; row: root.type }
			Label {
				anchors.horizontalCenter: parent.horizontalCenter
				text: root.shown?.bytes === 0 ? "This file is empty" : root.look === "none" ? "No preview. Enter opens it." : "No preview"
				color: Theme.soft
			}
		}
	}
	Hairline { x: 12; y: root.footY - 4; width: parent.width - 24; color: Theme.alpha(Theme.text, 0.08) }
	Title { x: 14; y: root.footY + 6; width: parent.width - 28; height: 22; text: root.name; elide: Text.ElideMiddle }
	Label {
		x: 14; y: root.footY + 30; width: parent.width - 28; height: 18; color: Theme.soft; font.pixelSize: Theme.type.small
		text: [
			root.type.word, root.shown ? Said.size(root.shown.bytes ?? root.shown.size ?? 0) : "",
			root.changed ? Said.when(root.changed, Date.now()) : ""
		].filter(s => s).join("   ·   ")
	}
}
