import QtQuick
import Quickshell

// The browser's stand-in and the window for typing (w-hyper): a colour, and a field that writes each letter into ~/said,
// and what the lock would say of Caps Lock by the same keys into ~/sign.
ShellRoot {
	FloatingWindow {
		id: root
		title: Quickshell.shellDir.split("/").pop()
		color: "#89b4fa"
		function put(file: string, what: string) { Quickshell.execDetached(["sh", "-c", "echo \"$1\" >>~/$2", "sh", what, file]); }
		readonly property bool sign: DoorKeys.capitals
		Component.onCompleted: put("sign", "false")
		onSignChanged: put("sign", sign ? "true" : "false")
		TextInput {
			anchors.fill: parent; focus: true
			onTextChanged: root.put("said", text.slice(-1))
			Keys.onPressed: event => {
				root.put("pressed", "down " + event.key.toString(16));
				DoorKeys.pressed(event);
				event.accepted = false;
			}
			Keys.onReleased: event => {
				root.put("pressed", "up " + event.key.toString(16));
				DoorKeys.released(event);
				event.accepted = false;
			}
		}
	}
}
