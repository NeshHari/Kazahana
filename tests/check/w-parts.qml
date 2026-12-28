import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import qs
import qs.parts

// The buttons, sliders and the text field from parts/, for tests/check/w-parts, which copies
// this beside the island's own files and uses them with a real pointer. They are in an area
// that can be swiped and scrolled, like the widgets in the stream.
ShellRoot {
	PanelWindow {
		id: win
		anchors { top: true; left: true }
		margins { top: 100; left: 100 }
		implicitWidth: 640; implicitHeight: 620
		exclusionMode: ExclusionMode.Ignore
		WlrLayershell.layer: WlrLayer.Overlay
		WlrLayershell.keyboardFocus: WlrKeyboardFocus.OnDemand
		color: Theme.base
		property var did: ({})
		function count(what: string) { const d = Object.assign({}, did); d[what] = (d[what] ?? 0) + 1; did = d; }
		property var wheels: []
		property bool on: false
		property bool armed: false
		property real loud: 0.5
		property var many: [0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5]
		IpcHandler {
			target: "parts"
			function state(): string {
				return JSON.stringify(
					Object.assign(
						{
							wheels: win.wheels, on: win.on, armed: win.armed, loud: Math.round(win.loud * 1000) / 1000, many: win.many,
							list: Math.round(list.contentY), text: field.text, picked: field.input.selectedText,
							focus: field.input.activeFocus, held: plain.held, late: late.found
						},
						win.did
					)
				);
			}
			function peek(path: string): void { glance.file = { path: path }; }
			function looked(): string { return JSON.stringify({ name: glance.name, wide: frames.made?.implicitWidth ?? 0, empty: frames.empty }); }
			function reset(): void {
				win.did = {};
				win.wheels = [];
				win.on = false;
				win.armed = false;
				win.loud = 0.5;
				win.many = win.many.map(() => 0.5);
				field.text = "";
				list.contentY = 0;
			}
		}
		Item {
			anchors.fill: parent
			DragHandler { target: null; yAxis.enabled: false; dragThreshold: 14; onActiveChanged: if (active) win.count("swiped") }
			WheelHandler {
				orientation: Qt.Horizontal
				acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
				onWheel: win.count("sideways")
			}
			Press {
				id: plain; x: 20; y: 20; width: 120; height: 40
				rest: Theme.surface
				onPressed: win.count("pressed")
				onOther: win.count("other")
			}
			Button {
				x: 20; y: 80; width: 120
				text: "Mute"
				symbol: win.on ? "volume_off" : "volume_up"
				onPressed: { win.on = !win.on; win.count("turned"); }
			}
			// How often it was empty once it had shown a picture.
			FilePreview { id: glance; x: 20; y: 430; width: 240; height: 180; file: null }
			Item {
				id: frames
				property int empty: 0
				readonly property var made: picture(glance)
				function picture(o: var): var {
					if (o.retainWhileLoading !== undefined) return o;
					for (const c of o.children) { const p = picture(c); if (p) return p; }
					return null;
				}
				property bool shown: false
				Connections { target: frames.made; function onImplicitWidthChanged() { if (frames.made.implicitWidth > 0) frames.shown = true; else if (frames.shown) frames.empty++; } }
			}
			Button { x: 20; y: 140; width: 120; text: "More"; symbol: "add"; onPressed: win.count("more") }
			Button {
				x: 20; y: 200; width: 120
				text: win.armed ? "Really?" : "Clear"
				armed: win.armed
				onPressed: if (win.armed) win.count("cleared")
				else win.armed = true
			}
			Slide {
				x: 220; y: 20; width: 400; height: 40
				symbol: "volume_up"
				value: win.loud
				onMoved: v => { win.loud = v; win.count("moved"); }
				onTapped: win.count("tapped")
			}
			Flickable {
				id: list
				x: 220; y: 80; width: 400; height: 180; contentHeight: 8 * 60; clip: true; boundsBehavior: Flickable.StopAtBounds
				Repeater {
					model: 8
					Slide {
						required property int index
						y: index * 60 + 30; width: 400; height: 24
						value: win.many[index]
						onMoved: v => win.many = win.many.map((x, i) => i === index ? v : x)
					}
				}
			}
			// The icon of a program that is not installed yet.
			AppIcon { id: late; x: 20; y: 270; app: "org.example.Late" }
			Field { id: field; x: 220; y: 290; width: 400; hint: "Write"; symbol: "search" }
			// Over them all: records every wheel event before anything handles it.
			MouseArea {
				anchors.fill: parent; z: 9
				acceptedButtons: Qt.NoButton
				onWheel: e => { win.wheels = [...win.wheels, [e.pixelDelta.y, e.angleDelta.y, e.phase]]; e.accepted = false; }
			}
		}
	}
}
