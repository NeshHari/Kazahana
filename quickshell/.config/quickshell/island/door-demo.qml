//@ pragma UseQApplication
//@ pragma Env QT_QUICK_CONTROLS_STYLE=Basic
// The lock's picture without locking anything. By default it is a window with the bird in it and
// a key for every mood: qs -p …/island/door-demo.qml
// With DOOR_DEMO it plays the whole lock over the desktop, in and out: see DoorShow.qml.
// It is here and not in door/ because Quickshell finds imports only below the folder of the main file.
import Quickshell
import QtQuick
import qs.door

ShellRoot {
	readonly property bool show: !!Quickshell.env("DOOR_DEMO")
	LazyLoader { active: show; component: Component { DoorShow {} } }
	LazyLoader { active: !show; component: Component { Demo {} } }
}
