import QtQuick
import qs
import qs.seseragi

// ISLAND_FRAMES=1: how smoothly the last motion ran in this window: the frames a second, and the
// longest wait between two. The eye can catch a wait of more than one and a half frames. `clock`
// is the longest the springs' own clock stood still: every window waits for that.
// Only waits between two frames of a motion count: the bar has nothing to draw while only the
// wallpaper moves, and that is not a late frame. This cannot tell how hard the graphics card
// worked, as no window shows more frames than the screen does. For that see tests/dev/shader-cost.
Label {
	id: root
	property string what: "frames"
	// Something moves that this window shows.
	property bool moving: Water.moving > Water.behind
	property bool going: false
	// The pause before the next motion is not a late frame.
	onMovingChanged: if (!moving) going = false
	property real last: 0
	property real stood: 0
	property var gaps: []
	property string said: what + ": nothing has moved yet"
	text: said
	color: Theme.yellow
	font { pixelSize: 11; features: ({ tnum: 1 }) }

	Connections {
		target: root.Window.window
		function onFrameSwapped() {
			const now = Date.now();
			if (root.moving && root.going) root.gaps.push(now - root.last);
			root.going = root.moving;
			root.last = now;
		}
	}
	Connections {
		target: Water.clock
		// The first tick has nothing before it.
		function onTriggered() {
			if (root.moving && Water.clock.currentFrame > 1) root.stood = Math.max(root.stood, Water.clock.frameTime * 1000);
		}
	}
	// Once all is still, sum up what moved.
	Timer {
		interval: 300; repeat: true; running: true
		onTriggered: {
			if (root.moving || root.gaps.length < 8) return;
			const g = root.gaps.slice().sort((a, b) => a - b), mid = g[g.length >> 1], sum = g.reduce((a, b) => a + b, 0);
			const late = g.filter(x => x > mid * 1.5).length;
			root.said = `${root.what}: ${Math.round(1000 * g.length / sum)}/s · worst ${g[g.length - 1]} ms · ${late} of ${g.length} late · clock ${Math.round(root.stood)} ms`;
			console.log("island", root.said);
			root.gaps = []; root.stood = 0; root.going = false;
		}
	}
}
