import QtQuick
import qs
import qs.parts
import qs.seseragi

// The first time a window uses a shader, the driver compiles it, which would freeze the very first
// bubbles for a third of a second. So everything the strand draws with is drawn once ahead, in the
// window it will hang in: one thing at a time, while nothing else goes on, and so faint that no
// pixel changes. Shabon.qml decides when.
Item {
	id: root
	// The window (Bar.qml, veil).
	property var host: null
	property bool may: false
	property int step: 0
	readonly property bool done: step >= things.length
	readonly property bool seen: host?.backingWindowVisible ?? false
	// A window that closes loses its compiled shaders. On xmonad it stays open. Elsewhere it is opened only for this and closed
	// again, and what helps later is the driver's own shader cache.
	readonly property bool stays: Desk.kind === "xmonad"
	onSeenChanged: if (!seen && (stays || !done)) step = 0
	Binding { target: root.host; property: "warms"; value: !root.stays && root.may && !root.done }
	readonly property var things: [soap, spout, words, boxes, drops, ...Living.supported.map(() => scene)]
	// Below 0.001 Qt would not draw it at all.
	opacity: 0.0015; enabled: false
	width: 16; height: 16
	Loader {
		id: one
		active: root.may && root.seen && !root.done && !root.rests
		sourceComponent: root.things[root.step] ?? null
		onLoaded: root.shown = 0
	}
	// Wait for two frames: the first one reported may have been drawn before this was there.
	property int shown: 0
	Connections { target: one.item ? root.Window.window : null; function onFrameSwapped() { if (++root.shown < 2) target.update(); } }
	// A pause after each, with nothing loaded, so that other things can move in between.
	property bool rests: false
	Timer {
		interval: 60; repeat: true; running: root.may && root.seen && !root.done
		onTriggered: if (root.rests) { root.step++; root.rests = false; } else if (root.shown >= 2) { root.shown = 0; root.rests = true; }
	}

	Foam { id: strand; count: 1; area: Qt.size(16, 16); large: 5; small: 2; stands: 0; out: true; Component.onCompleted: jump() }
	Component { id: soap; Soap { foam: strand } }
	Component {
		id: spout
		Pool {
			width: 16; height: 16
			a: Qt.rect(0, 0, 12, 4)
			radiusA: 2
			b: Qt.rect(2, 6, 6, 6)
			radiusB: 3
			color: Theme.base
			edge: Theme.text
		}
	}
	Component {
		id: words
		Item { Title { size: Theme.type.large; text: "Aa" } Label { text: "Aa"; font.pixelSize: Theme.type.lead } Symbol { text: "check" } }
	}
	Component {
		id: boxes
		Item {
			Rectangle {
				width: 16; height: 16
				gradient: Gradient {
					GradientStop { position: 0; color: Theme.alpha(Theme.base, 0.5) }
					GradientStop { position: 1; color: Theme.base }
				}
			}
			Rectangle { width: 16; height: 16; radius: 6; color: Theme.raised; border { width: 1; color: Theme.text } }
		}
	}
	// A bubble that bursts.
	Component { id: drops; Soap { id: torn; foam: strand; Component.onCompleted: Qt.callLater(() => { if (torn) torn.tear = 0.1; }) } }
	// A living wallpaper in its bubble. A new one for each scene: a hidden LivingScene does not change its sceneName.
	Component {
		id: scene
		Item {
			LivingScene {
				id: world
				width: 16; height: 16; visible: false; frozen: true
				layer { enabled: true; smooth: true; mipmap: true; textureSize: Qt.size(16, 16) }
				Component.onCompleted: sceneName = Living.supported[root.step - (root.things.length - Living.supported.length)] ?? ""
			}
			Soap { foam: strand; picture: world }
		}
	}
}
