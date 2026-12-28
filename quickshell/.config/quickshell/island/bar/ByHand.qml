import Quickshell.Io
import QtQuick
import qs
import qs.seseragi

// ISLAND_TRACE=1: the clock moved by hand, a sixtieth of a second at a time, so that a
// film or a check sees every step however busy the machine is (tests/check/w-detail).
//   qs ipc -c island call byhand stop; … open weather; … step 1; … go
IpcHandler {
	target: "byhand"
	function stop(): void { Water.speed = 0; }
	function step(times: int): int {
		Water.speed = 1;
		for (let i = 0; i < times; i++) Water.tick(1 / 60);
		Water.speed = 0;
		return Water.moving;
	}
	// Sends the bar to the other edge and steps as soon as it goes, before the desktop can have answered (tests/check/smooth).
	// It goes when its two ends are made for that edge, which takes a few pictures.
	property int soon: 0
	required property bool rail
	onRailChanged: if (soon) { Qt.callLater(step, soon); soon = 0; }
	function side(times: int): void { soon = times; Desk.toggleRail(); }
	function go(): void { Water.speed = 1; }
}
