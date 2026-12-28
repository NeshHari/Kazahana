import Quickshell
import Quickshell.Io
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "kinds.mjs" as Kinds

// The chosen copy in full: all of the text, the picture, the colour as a swatch, where a link
// goes, which files. Only the chosen row is read, into memory and never onto the disk. An answer
// that comes after another row was chosen is dropped.
Card {
	id: root
	// A row of the clipboard list: { copy, name, about, text, format, colour, kind }.
	property var row: null
	property bool live: false
	readonly property string copy: live ? row?.copy ?? "" : ""
	readonly property string kind: row?.kind ?? "text"
	readonly property bool picture: kind === "picture"
	signal finished()

	// The last row there was, still shown while the card fades out.
	property var last: null
	readonly property var look: Kinds.CLIPS[last?.kind] ?? Kinds.CLIPS.text
	title: look[2]; symbol: look[0]; tone: ["text", "code", "colour"].includes(last?.kind ?? "text") ? "transparent" : Theme.hue(look[1])
	gradient: Gradient {
		GradientStop { position: 0; color: washed.value }
		GradientStop { position: 1; color: Theme.raised }
	}
	Tint { id: washed; to: root.lit; enabled: root.live }
	// Each kind has its own face. The old one keeps its content until it has faded out.
	component Face: Item {
		id: face
		required property var kinds
		property var row: null
		readonly property bool on: kinds.includes(root.last?.kind)
		readonly property real here: Math.max(0, Math.min(1, (seen.value - 0.25) / 0.75))
		readonly property Spring seen: Spring {
			to: face.on ? 1 : 0
			feel: face.on ? Water.still : [0.12, 0]
			epsilon: 0.004
			enabled: root.live
		}
		readonly property string text: root.wholeOf !== "" && root.wholeOf === String(row?.copy) ? root.whole : row?.text ?? ""
		width: parent.width; height: parent.height
		visible: here > 0; enabled: on; opacity: here
	}
	onRowChanged: {
		if (!row) return;
		const first = last === null;
		for (const f of [pictures, colours, links, files, writing]) if (f.kinds.includes(row.kind)) {
			f.row = row;
			if (first) f.seen.from(1);
		}
		last = row;
	}
	// Nothing of a copy stays in memory once it is out of sight.
	onVisibleChanged: if (!visible) {
		for (const f of [pictures, colours, links, files, writing]) f.row = null;
		last = null; whole = ""; wholeOf = ""; image = ""; imageOf = "";
	}

	// The list only has the beginning of a text; that is shown until the whole is read.
	property string whole: ""
	property string wholeOf: ""
	// Its letters, words and lines. A long one is counted over some pictures, and said at the end.
	property var tally: Kinds.tally("")
	onWholeChanged: tally = Kinds.tally(whole)
	FrameAnimation { running: root.live && root.tally.at < root.whole.length; onTriggered: root.tally = Kinds.tally(root.whole, root.tally) }
	readonly property string text: wholeOf === copy ? whole : row?.text ?? ""
	readonly property string address: kind === "link" ? text.trim().replace(/^www\./i, "https://www.")
		: kind === "files" ? Kinds.paths(text)[0] ?? "" : ""
	// Opened instead of copied.
	function open(): bool {
		// A copied path may come from anywhere, and opening a .desktop file runs the command in it.
		if (!address || kind === "files" && /\.desktop\/*$/i.test(address)) return false;
		Desk.start(["xdg-open", address.replace(/^~/, Desk.home)]);
		return true;
	}

	onCopyChanged: {
		// Clear the request first, so that ending the encoder is not reported as a failure.
		if (encoder.running) { encoder.request = ""; encoder.running = false; }
		if (!copy) { soon.stop(); return; }
		saving = ""; prepared = false;
		if (scroll.moving) scroll.jump(0);
		page.contentY = 0;
		soon.restart();
	}
	// Rows the selection only passes over are not read.
	Timer { id: soon; interval: 40; onTriggered: root.read() }
	function read() {
		if (!copy || reader.running) return;
		reader.request = copy; reader.drawn = picture;
		reader.command = picture
			? [
				"bash", "-o", "pipefail", "-c", 'cliphist decode "$1" | watari thumbnail "$2" | base64 -w0', "preview", copy,
				Math.ceil(frame.width * dots) + "x" + Math.ceil(frame.height * dots)
			]
			: ["sh", "-c", 'cliphist decode "$1" | head -c 200000', "whole", copy];
		reader.running = true;
	}
	property string image: ""
	property string imageOf: ""
	readonly property real dots: Dots.of(root)
	Process {
		id: reader
		property string request
		property bool drawn
		stdout: StdioCollector { id: got; waitForEnd: true }
		onExited: code => {
			if (request !== root.copy) { if (root.copy) soon.restart(); return; }
			if (code) return;
			if (drawn) {
				if (got.text) {
					if (root.imageOf !== request) fade.from(0);
					root.image = "data:image/png;base64," + got.text;
					root.imageOf = request;
				}
			}
			else { root.whole = got.text; root.wholeOf = request; }
		}
	}

	// --- A smaller copy of a picture: Ctrl O measures it, Ctrl O again copies it.
	property string saving: ""
	property bool prepared: false
	function smaller(row: var): bool { return row?.kind === "picture" && /^(png|jpe?g|bmp|webp)$/i.test(row.format ?? ""); }
	readonly property bool compactable: smaller(row)
	function compact() {
		if (!compactable || !copy) return;
		if (prepared && encoder.request === copy && encoder.running) {
			prepared = false;
			encoder.write("copy\n");
			saving = "Copying…";
		} else if (!encoder.running) {
			encoder.request = copy;
			encoder.command = ["watari", "compact-copy", copy];
			saving = "Measuring…";
			encoder.running = true;
		}
	}
	Process {
		id: encoder
		property string request
		stdinEnabled: true
		stdout: SplitParser {
			onRead: line => {
				if (encoder.request !== root.copy) return;
				const r = JSON.parse(line);
				root.prepared = r.after < r.before;
				root.saving = root.prepared ? "Copy as WebP, " + Math.max(1, Math.round(100 * (1 - r.after / r.before))) + "% smaller"
					: "Already as small as it gets";
			}
		}
		onExited: code => {
			if (!request || request !== root.copy) return;
			root.prepared = false;
			if (code) root.saving = "Could not copy";
			else if (root.saving === "Copying…") root.finished();
		}
	}

	// --- How it looks.
	Label {
		anchors.right: parent.right; y: -28; height: 22
		text: [
			root.row?.from ? "from " + Copies.called(root.row.from) : "",
			...(
				root.picture ? [root.row?.about ?? ""]
				: root.wholeOf === root.copy && root.tally.at === root.whole.length && ["text", "code"].includes(root.kind)
					? Kinds.measure(root.tally) : []
			)
		].filter(t => t).join("   ·   ")
		color: Theme.soft; font.pixelSize: Theme.type.small
	}

	Face {
		id: pictures
		kinds: ["picture"]
		readonly property bool compactable: root.smaller(row)
		Item {
			id: frame
			width: parent.width; height: parent.height - (pictures.compactable ? 44 : 0)
			// As large as fits, but never enlarged. Watari made it for this screen, pixel for pixel.
			Clip {
				readonly property real part: made.implicitWidth > 0
					? Math.min(1 / root.dots, frame.width / made.implicitWidth, frame.height / made.implicitHeight)
					: 0
				anchors.centerIn: parent
				width: made.implicitWidth * part; height: made.implicitHeight * part
				Image { id: made; anchors.fill: parent; source: root.image; cache: false }
				opacity: fade.value
				Spring {
					id: fade
					to: root.image && root.imageOf === String(pictures.row?.copy) ? 1 : 0
					feel: to ? Water.still : [0.12, 0]
					epsilon: 0.002
				}
			}
			Label {
				opacity: 1 - fade.value; visible: opacity > 0; anchors.centerIn: parent
				text: soon.running || reader.running || root.image && root.imageOf === String(pictures.row?.copy) ? "Loading the picture…"
					: "No preview"
				color: Theme.soft
			}
		}
		Button {
			visible: pictures.compactable
			anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter }
			text: root.saving || "Make it smaller"; symbol: "compress"; key: root.saving && !root.prepared ? "" : "Ctrl O"
			primary: root.prepared; onPressed: root.compact()
		}
	}

	Face {
		id: colours
		kinds: ["colour"]
		Column {
			width: parent.width; spacing: 6
			Rectangle {
				id: plate
				readonly property var c: colours.row?.colour ?? { r: 0, g: 0, b: 0, a: 0 }
				width: parent.width; height: 190; radius: Theme.round.inner
				color: dye.value; border { width: 1; color: Theme.alpha(Theme.text, 0.14) }
				Tint { id: dye; to: Qt.rgba(plate.c.r, plate.c.g, plate.c.b, plate.c.a); enabled: colours.here > 0.5 }
			}
			Item { width: 1; height: 4 }
			Repeater {
				model: colours.row?.colour ? Kinds.written(colours.row.colour) : []
				Item {
					id: way
					required property var modelData
					width: parent.width; height: 30
					Label { x: 2; height: parent.height; text: way.modelData[0]; color: Theme.soft; font.pixelSize: Theme.type.small }
					Label {
						x: 52; height: parent.height; width: parent.width - 52
						text: way.modelData[1]
						font { family: Theme.mono; pixelSize: Theme.type.lead }
					}
				}
			}
		}
	}

	Face {
		id: links
		kinds: ["link"]
		readonly property color tone: Theme.hue(Kinds.CLIPS.link[1])
		Column {
			width: parent.width; spacing: 12
			Item { width: 1; height: 24 }
			Rectangle {
				anchors.horizontalCenter: parent.horizontalCenter
				width: 72; height: 72; radius: 36; color: Theme.alpha(links.tone, 0.13)
				Symbol { anchors.centerIn: parent; text: "public"; size: 34; color: Theme.readable(links.tone, 4.5) }
			}
			Title { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: links.row?.name ?? ""; size: Theme.type.title }
			Label {
				width: parent.width
				horizontalAlignment: Text.AlignHCenter
				wrapMode: Text.WrapAnywhere
				maximumLineCount: 6
				text: links.text
				color: Theme.soft
			}
		}
	}

	Face {
		id: files
		kinds: ["files"]
		Column {
			width: parent.width; spacing: 4
			Repeater {
				model: files.row ? Kinds.paths(files.text).slice(0, 7) : []
				Item {
					id: one
					required property string modelData
					readonly property string name: modelData.replace(/\/+$/, "").split("/").pop()
					readonly property var type: Kinds.file(/\.([^.]+)$/.exec(name)?.[1] ?? "")
					width: parent.width; height: 44
					Token { y: 4; width: 36; height: 36; row: one.type }
					Label { x: 48; y: 3; height: 20; width: parent.width - 48; text: one.name; font.weight: Font.Medium }
					Label {
						x: 48; y: 23; height: 17; width: parent.width - 48
						text: Kinds.folderOf(one.modelData)
						color: Theme.soft
						font.pixelSize: Theme.type.small
					}
				}
			}
		}
	}

	Face {
		id: writing
		kinds: ["text", "code"]
		readonly property bool code: row?.kind === "code"
		Flickable {
			id: page
			y: 6; width: parent.width; height: parent.height - y
			contentHeight: words.height; clip: true
			// Laying out a long text takes longer than a picture may: it is there a piece at a time, always some pages ahead.
			readonly property var pieces: Kinds.pieces(writing.text)
			property int laid: 1
			readonly property bool wanting: laid < pieces.length && words.height < contentY + 4 * height
			onPiecesChanged: laid = 1
			FrameAnimation { running: page.wanting && root.live; onTriggered: page.laid++ }
			boundsBehavior: Flickable.StopAtBounds; flickableDirection: Flickable.VerticalFlick
			onMovementStarted: scroll.jump(contentY)
			Spring { id: scroll; feel: Water.flow; onValueChanged: if (moving) page.contentY = value }
			Column {
				id: words
				width: page.width
				Repeater {
					model: Math.min(page.laid, page.pieces.length)
					Label {
						required property int index
						width: page.width
						text: page.pieces[index] ?? ""
						wrapMode: writing.code ? Text.WrapAnywhere : Text.Wrap; elide: Text.ElideNone
						verticalAlignment: Text.AlignTop; lineHeight: writing.code ? 1.15 : 1.3
						font { family: writing.code ? Theme.mono : Theme.font; pixelSize: writing.code ? Theme.type.small : Theme.type.body }
					}
				}
			}
		}
	}
	readonly property bool longer: writing.on && words.height > page.height + 4
	function scrollBy(by: int) {
		const now = scroll.moving ? scroll.to : page.contentY;
		if (!scroll.moving) scroll.jump(page.contentY);
		scroll.to = Math.max(0, Math.min(words.height - page.height, now + by * (page.height - 40)));
	}
	// A fade at the bottom while there is more below.
	Rectangle {
		visible: root.longer && page.contentY < words.height - page.height - 2
		opacity: writing.here
		y: parent.height - height; width: parent.width; height: 28
		gradient: Gradient {
			GradientStop { position: 0; color: Theme.alpha(Theme.raised, 0) }
			GradientStop { position: 1; color: Theme.raised }
		}
	}
}
