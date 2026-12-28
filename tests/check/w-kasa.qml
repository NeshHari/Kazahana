import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import qs
import qs.bar
import qs.parts
import qs.seseragi

// Every bar that is filled with a liquid (parts/Fill.qml), at its real size, for tests/check/w-kasa,
// which copies this beside the island's own files.
ShellRoot {
	PanelWindow {
		id: win
		anchors { top: true; left: true }
		margins { top: 80; left: 80 }
		implicitWidth: 760; implicitHeight: 420
		exclusionMode: ExclusionMode.Ignore
		WlrLayershell.layer: WlrLayer.Overlay
		color: Theme.raised
		property real value: 0.4
		property bool dull: false
		property bool charging: false
		property var core: [0.1, 0.3, 0.55, 0.8, 1, 0.2, 0.05, 0.6]
		property real cell: 0.52
		property int drawn: 0
		// The frames this window has shown.
		Connections { target: volume.Window.window; function onFrameSwapped() { win.drawn++; } }
		IpcHandler {
			target: "kasa"
			function set(v: real): void { win.value = v; }
			function dull(on: bool): void { win.dull = on; }
			function charge(on: bool): void { win.charging = on; }
			function work(v: real): void {
				win.core = win.core.map((c, i) => Math.max(0, Math.min(1, v * (0.5 + 0.5 * Math.sin(i * 2.4) ** 2))));
			}
			function drop(): void { win.cell = win.cell + 0.01; }
			function speed(v: real): void { Water.speed = v; }
			function calm(on: bool): void { Water.reduced = on; }
			function bye(): void { Qt.quit(); }
			function moving(): int { return Water.moving; }
			function drawn(): int { return win.drawn; }
			function ends(): string { return JSON.stringify([volume, light, plain, colour, over].map(s => s.filled / s.width)); }
		}
		Column {
			x: 20; y: 16; spacing: 12
			Slide { id: volume; width: 340; height: 42; symbol: "volume_up"; hero: true; stuff: "water"; value: win.value; dull: win.dull }
			Slide { id: light; width: 340; height: 42; symbol: "light_mode"; stuff: "light"; value: win.value }
			Slide { id: plain; width: 340; height: 38; symbol: "blur_on"; value: win.value; said: Math.round(value * 100) + "%" }
			Slide {
				id: colour; width: 176; height: 34
				symbol: "volume_up"
				of: "Only this player"
				stuff: "water"
				colour: Theme.hue("peach")
				value: win.value
				dull: win.dull
			}
			Slide {
				id: over; width: 340; height: 40
				symbol: "volume_up"
				said: ""
				most: 1.5
				stuff: "water"
				value: win.value * 1.5
				dull: win.dull
			}
			Slide { width: 300; height: 24; most: 1.5; stuff: "water"; value: win.value; dull: win.dull }
		}
		// As in panels/Level.qml.
		component Thin: Rectangle {
			property alias fill: inner
			color: Theme.alpha(Theme.text, 0.12); radius: 5
			Fill {
				id: inner; anchors.fill: parent; radius: 5
				least: 10
				value: win.value
				tone: win.dull ? Theme.faint : Theme.accent
				far: win.dull ? tone : Theme.companion
				ground: Theme.mix(Theme.base, Theme.text, 0.12)
			}
		}
		Thin { id: thinVolume; x: 390; y: 24; width: 170; height: 10 }
		Thin { id: thinLight; x: 390; y: 48; width: 170; height: 10; fill.stuff: "light" }
		Thin { id: tallVolume; x: 600; y: 20; width: 10; height: 124; fill.upright: true }
		Thin { id: tallLight; x: 624; y: 20; width: 10; height: 124; fill { upright: true; stuff: "light" } }
		// A download, memory and a disk; batteries; a processor's cores as in stream/System.qml.
		Meter { x: 390; y: 80; width: 200; value: win.value; stuff: "stream" }
		Meter { x: 390; y: 100; width: 200; value: win.value; stuff: "thick" }
		Meter { x: 390; y: 120; width: 200; value: win.value; colour: Theme.alpha(Theme.text, 0.42) }
		Battery { x: 392; y: 146; part: win.cell; charging: true }
		Battery { x: 430; y: 146; part: win.value }
		Battery { x: 468; y: 146; part: 0.12 }
		Battery { x: 506; y: 140; part: win.cell; charging: true; upright: true }
		Row {
			x: 390; y: 180; spacing: 4
			Repeater {
				model: win.core.length
				Rectangle {
					id: core
					required property int index
					readonly property real to: win.core[index]
					width: 16; height: 56; radius: 4; color: Theme.alpha(Theme.text, 0.07)
					Fill {
						id: inside; anchors.fill: parent
						upright: true
						radius: 4
						least: 3
						value: core.to
						stuff: "choppy"
						opacity: 0.55 + 0.45 * core.to
						tone: core.to > 0.9 ? Theme.hue("red") : Theme.accent
						ground: Theme.raised
					}
					onToChanged: inside.stir(to, index % 2 ? 1 : -1)
				}
			}
		}
	}
}
