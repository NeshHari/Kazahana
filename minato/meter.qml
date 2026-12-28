// A window that draws on every frame callback and logs the time between them:
// how smooth the screen is from a program's point of view.
import Quickshell
import QtQuick

ShellRoot {
	FloatingWindow {
		title: "meter"
		color: "#1e1e2e"
		implicitWidth: 400
		implicitHeight: 300
		Rectangle {
			id: bar
			width: 40; height: parent.height; color: "#cba6f7"
			x: 0
		}
		FrameAnimation {
			running: true
			onTriggered: {
				bar.x = (bar.x + 4) % 300;
				console.log("frame", (frameTime * 1000).toFixed(2));
			}
		}
	}
}
