import Quickshell.Io
import QtQuick

// Sends a notification from the island, with notify-send as any program would, and signals
// which button was pressed. It deletes itself once the notification is answered or put away.
//   tell.createObject(root, { app: "Clock", title: "Tea", actions: [["more", "One more minute"]] })
Process {
	id: root
	property string app: ""
	property string title: ""
	property string body: ""
	property string icon: ""
	property bool urgent: false
	// Each is [name, label]. With any, notify-send waits for an answer.
	property var actions: []
	property string answer: ""
	signal chosen(string what)
	command: ["notify-send", "-a", app, "-u", urgent ? "critical" : "normal", ...(icon ? ["-i", icon] : []),
		...[].concat(...actions.map(a => ["-A", a[0] + "=" + a[1]])), "--", title, body]
	stdout: SplitParser { onRead: line => root.answer = line.trim() }
	// If it could not be sent, nobody answered it.
	onExited: code => { if (code === 0 && actions.length) chosen(answer); destroy(); }
	Component.onCompleted: running = true
}
