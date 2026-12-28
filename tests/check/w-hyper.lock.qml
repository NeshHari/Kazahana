import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

// The lock's stand-in (w-hyper): one colour, and a field that writes what it holds into ~/at-door, and Caps Lock as DoorKeys has it into ~/sign.
ShellRoot {
	id: root
	function put(file: string, what: string) { Quickshell.execDetached(["sh", "-c", "echo \"$1\" >>~/$2", "sh", what, file]); }
	readonly property bool sign: DoorKeys.capitals
	onSignChanged: put("sign", sign ? "true" : "false")
	IpcHandler { target: "door"; function open(): void { lock.locked = false; root.put("at-door", "open"); gone.start(); } }
	WlSessionLock {
		id: lock
		locked: true
		onSecureChanged: if (secure) root.put("at-door", "shut")
		WlSessionLockSurface {
			color: "#cba6f7"
			TextInput {
				anchors.fill: parent; focus: true
				onTextChanged: root.put("at-door", "\"" + text + "\"")
				Keys.onPressed: event => { DoorKeys.pressed(event); event.accepted = false; }
				Keys.onReleased: event => { DoorKeys.released(event); event.accepted = false; }
			}
		}
	}
	Timer { id: gone; interval: 300; onTriggered: Qt.quit() }
}
