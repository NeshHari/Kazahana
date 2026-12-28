//@ pragma UseQApplication
import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi

// The liquid of the song in every accent, for tests/check/w-music, which puts this beside the
// island's files. It is fed by hand, LINES lines of a made-up tune, and gives one picture.
// OUT is the picture, LARGE how large it is drawn.
FloatingWindow {
	id: win
	implicitWidth: 860; implicitHeight: 660
	color: Theme.mix(Theme.base, Theme.accent, 0.35)
	readonly property real large: Number(Quickshell.env("LARGE") || 1)
	readonly property var brims: []
	readonly property var titles: ["Rain on the glass, quietly", "Low Tide", "Yggdrasil, a gypsy jig", "Window Seat"]
	component Pill: Item {
		id: pill
		property color accent
		property real part: 0.4
		property bool endless: false
		property bool upright: false
		property string title: ""
		width: upright ? 34 : 36 + words.implicitWidth + 14; height: upright ? 72 : 34
		Rectangle {
			anchors.fill: parent; radius: 17
			color: Theme.alpha(Theme.base, 0.95)
			border { width: 1; color: Theme.alpha(Theme.text, 0.16) }
		}
		SongWater {
			anchors.fill: parent; anchors.margins: 1
			value: pill.part; endless: pill.endless; still: false; upright: pill.upright; dots: win.large
			tone: pill.accent;
			Component.onCompleted: win.brims.push(this)
		}
		Rectangle {
			x: 7; y: 7; width: 20; height: 20; radius: 10
			gradient: Gradient { GradientStop { position: 0; color: "#d3523f" } GradientStop { position: 1; color: "#f2cf9d" } }
		}
		Label { id: words; visible: !pill.upright; x: 36; height: 34; text: pill.title }
	}
	Item {
		id: all
		width: win.width; height: win.height
		Rectangle { anchors.fill: parent; color: win.color }
		Repeater {
			model: Theme.accents.length
			Row {
				required property int index
				readonly property color accent: Theme.accents[index]
				x: 14; y: 10 + index * 42; spacing: 12
				Pill { accent: parent.accent; part: 0.03 + parent.index * 0.01; title: win.titles[0] }
				Pill { accent: parent.accent; part: 0.42; title: win.titles[2] }
				Pill { accent: parent.accent; part: 0.96; title: win.titles[1] }
				Pill { accent: parent.accent; endless: true; title: win.titles[3] }
			}
		}
		Row {
			x: 14; y: 520; spacing: 12
			Repeater { model: Theme.accents.length; Pill { required property int index; accent: Theme.accents[index]; upright: true; part: index / 11 } }
		}
		Row {
			x: 14; y: 604; spacing: 12
			Repeater {
				model: 4
				Pill { required property int index; accent: Theme.accents[index]; upright: true; height: 34; part: 0.1 + index / 4 }
			}
			Pill { accent: Theme.accent; upright: true; endless: true }
		}
	}
	// Four notes a second, a drum on every second one, and a little that rustles.
	function line(t: real): string {
		const kick = Math.exp(-7 * (t * 2 % 1)), note = Math.exp(-4 * (t * 4 % 1)) * (0.6 + 0.4 * Math.sin(t * 1.7)),
			at = 9 + [0, 3, 5, 8, 6, 5, 3, 1][Math.floor(t * 4) % 8];
		const b = [];
		for (let i = 0; i < 32; i++)
			b.push(
				Math.round(
					999 * Math.min(
						1,
						(i < 6 ? kick * (1 - i / 9) : 0) + note * Math.exp(-Math.pow((i - at) / 2.2, 2))
							+ 0.12 * Math.abs(Math.sin(t * 31 + i)) * (i > 18 ? 1 : 0.3)
					)
				)
			);
		return JSON.stringify([400, Math.round(kick * 900), 0, ...b]);
	}
	property int n: 0
	Timer {
		interval: 700; running: true
		onTriggered: {
			for (win.n = 0; win.n < Number(Quickshell.env("LINES") || 230); win.n++)
				for (const b of win.brims) b.hear(win.line(win.n / 60));
			shoot.start();
		}
	}
	Timer {
		id: shoot
		interval: 200
		onTriggered: all.grabToImage(r => {
			r.saveToFile(Quickshell.env("OUT"));
			console.log("music END", win.brims[0].at);
			Qt.quit();
		}, Qt.size(all.width * win.large, all.height * win.large))
	}
	Component.onCompleted: Water.speed = 6
}
