pragma Singleton

import QtQuick
import Quickshell

// How the island's own units map to the pixels of the screen. A picture, a symbol or a thin line
// is only sharp if it is drawn pixel for pixel, so it needs the exact scale. An item that scales
// its contents gives the factor in a property "drawnAt" (the panels in Bar.qml).
Singleton {
	// The scale of a panel on a screen this high: 1 from 1170, 0.92 at 1080, and never
	// less than 0.88, where the smallest text is still ten pixels high. A screen on its side may be
	// too narrow for that: there the widest widgets (788) just fit, with a little air beside them.
	function panel(high: real, wide: real): real { return Math.min(Math.max(0.88, Math.min(1, high / 1170)), (wide - air) / 788); }
	readonly property int air: 24
	// How high the island's window is on a screen this high, where the bar is on top: all that it opens has to end in
	// it. The most that a panel may be high in its own units: from below the bar's edge, with a little air at the end.
	function window(high: real): real { return Math.min(high - 12, 940); }
	function tallest(item: Item): real {
		const high = item.QsWindow.window?.screen?.height ?? 1080;
		return Math.floor((window(high) - 16) / panel(high, item.QsWindow.window?.screen?.width ?? 1920));
	}
	// The same from side to side.
	function broadest(item: Item): real {
		const at = item.QsWindow.window?.screen, wide = at?.width ?? 1920;
		return Math.floor((wide - air) / panel(at?.height ?? 1080, wide));
	}
	// The scale of everything around the item: 0.92 in a panel at 1080p, else 1.
	function part(item: Item): real {
		let p = 1;
		for (let i = item; i; i = i.parent) p *= i.drawnAt ?? 1;
		return p;
	}
	// Pixels to one of the island's units. The window gives a scale like 1.5, where the screen only
	// gives 2. The lock is no Quickshell window, so the screen's value is used there.
	function of(item: Item): real { return (item.QsWindow.window?.devicePixelRatio ?? item.Screen.devicePixelRatio) * part(item); }
}
