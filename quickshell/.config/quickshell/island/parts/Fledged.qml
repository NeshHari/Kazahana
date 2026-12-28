import QtQuick
import qs
import qs.door

// Enaga and its twig, very small, for an Ahead: not to be seen, but the graphics system compiles their shaders as they are
// first drawn, and the bird's is the largest of all. Without this that falls into the first opening of a widget where it sits.
// All as Roost.qml has it: a layer that is scaled down is another shader, and so is a twig drawn straight into the window.
//   Ahead { name: "notifications"; Fledged { } }
Item {
	width: 16; height: 16
	Loader {
		active: Enaga.on
		sourceComponent: Item {
			Item {
				width: 48; height: 48
				scale: 1 / 3; transformOrigin: Item.TopLeft
				layer { enabled: true; smooth: true; mipmap: true }
				Item { id: tail }
				Bird { x: 24; y: 42; size: 0.15; lit: 1; rear: tail }
			}
			Item { width: 1; height: 1; Limb { curve: [0, 14, 5, 14, 10, 14, 16, 14]; thick: 1; bark: Theme.line } }
		}
	}
}
