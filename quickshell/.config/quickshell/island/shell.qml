//@ pragma UseQApplication
//@ pragma IconTheme Papirus-Dark
//@ pragma Env QT_QUICK_CONTROLS_STYLE=Basic
//@ pragma Env QT_WAYLAND_FRAME_CALLBACK_TIMEOUT=2000
// The island: a small pill at the top of the screen that turns into whatever is
// asked for. Started by ~/scripts/shell.sh; its other half is
// ~/.config/xmonad/lib/Custom/MyIsland.hs.
//
// FRAME_CALLBACK_TIMEOUT is how long Qt waits for the frame callback, in ms. After that it takes the
// window for hidden, and when the callback does come it draws the same frame again. The default of
// 100 ms is too short for a slow or busy desktop: every callback comes late, and the island redraws
// without end while nothing moves.

import Quickshell
import Quickshell.Io
import qs.seseragi
import QtQuick

ShellRoot {
	id: shell
	// Singletons start when something names them, and these have to run from the start:
	// the password prompt for polkit, the idle monitors, the fluid in the terminals (Typing),
	// less motion for the windows (Calm), the sounds, the pointer, ::todo in a note (Utakata)
	// and the widgets.
	readonly property var asking: Guard.flow
	readonly property var idling: Idle
	readonly property bool typing: Typing.on
	readonly property string calm: Calm.on
	readonly property var sounding: Sounds
	readonly property string pointing: Pointers.on
	readonly property bool noting: Utakata.ready
	readonly property var stream: Stream
	// ISLAND_MOTION_SPEED=0.1 is slow motion, to look closely at how it moves.
	Component.onCompleted: { Desk.hears = true; Arrival.step("island_loaded"); Water.speed = Number(Quickshell.env("ISLAND_MOTION_SPEED") || 1); Own.begin(); }
	// No popup when the island reloads after an edit to these files.
	Connections {
		target: Quickshell
		function onReloadCompleted() { Quickshell.inhibitReloadPopup(); }
	}

	// For scripts: qs ipc -c island call island panel
	IpcHandler {
		target: "island"
		function panel(): string { return Desk.panel; }
		function hyper(): bool { return Desk.hyper; }
		function weather(): string { return Desk.weatherView; }
		function network(): string { return Desk.interfaceName; }
		function countdown(): string { return Day.badge; }
		function speed(share: real): void { Water.speed = share; }
		function stream(): string { return Stream.state(); }
		function own(): string { return Own.state(); }
		// Quits, and shell.sh starts it again: that picks up what is new in ~/.config/island/own.
		function again(): void { Qt.quit(); }
		function moving(): int { return Water.moving; }
		// Which springs those are, for a check that finds something moving at rest.
		function movers(): string { return Water.springs.map(s => s + " " + s.value + " to " + s.to + " in " + s.parent).join("; "); }
		function covered(): int { return Desk.covered; }
		function carried(): bool { return Carry.held; }
		function notices(): string { return Notices.groups.map(g => g.app + ":" + g.list.length).join(" "); }
		function accent(): string { return Theme.choice + " " + Theme.aim; }
		function pointer(): string { return Pointers.choice + " " + Pointers.pictures; }
		function wallpaper(): string { return Wallpaper.current; }
		function wallpapers(): string { return Wallpaper.choices.join("\n"); }
		function typing(): string { return Typing.waits || (Typing.on ? "on" : "off"); }
		function typingStrength(): string { return Typing.strength; }
		function living(): bool { return Living.enabled; }
		function backdropFrames(): int { return Living.frameCount(); }
		function backdropState(): string {
			return JSON.stringify({
				enabled: Living.enabled,
				scene: Living.sceneFor(Wallpaper.current)?.name ?? "",
				light: Living.sceneFor(Wallpaper.current)?.light ?? false,
				moving: Water.moving,
				frames: Living.frameCount(),
				warmed: Living.warmed,
				locked: Idle.locked,
				dark: Idle.dark,
				reduced: Water.reduced,
				quality: Living.quality,
				wind: WeatherState.wind
			});
		}
		function livingEvent(kind: string, dir: real, ox: real, oy: real): void { Living.trigger(kind, dir, ox, oy); }
		function open(name: string): void { Desk.open(name); }
		function close(): void { Desk.close(); }
		// For menu.sh: `file` has the lines, `reply` is a pipe for the answer.
		function dmenu(file: string, prompt: string, reply: string): void { Desk.choices(file, prompt, reply); }
	}

	// The island's end of the lock, and what the login screen may show.
	Opening { }
	Greeting { }

	// What the very first login says, once.
	Welcome { }

	// The splash of a new accent, over every screen.
	Shibuki { }

	// A screen that is plugged in, or changes its resolution, gets a scale that suits it
	// (watari/src/screens.rs).
	function fit(): void { Quickshell.execDetached(["watari", "screens", "changed"]); }
	Connections { target: Quickshell; function onScreensChanged() { Qt.callLater(shell.fit); } }

	// The wallpaper chooser, over the whole of one screen.
	Shabon { }

	Variants {
		model: Quickshell.screens
		Scope {
			id: screen
			required property ShellScreen modelData
			Connections {
				target: screen.modelData
				function onWidthChanged() { Qt.callLater(shell.fit); }
				function onHeightChanged() { Qt.callLater(shell.fit); }
			}
			Backdrop { screen: screen.modelData }
			Bar { screen: screen.modelData }
			Bubble { screen: screen.modelData }
			FocusDock { place: screen.modelData }
			Moves { screen: screen.modelData }
			Curtain { screen: screen.modelData }
		}
	}
}
