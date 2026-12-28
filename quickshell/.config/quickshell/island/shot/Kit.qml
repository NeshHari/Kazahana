pragma Singleton

import QtQuick
import Quickshell

// The tools of the screenshot editor, in the order of the row: one line each, and a file in
// kit/. docs/WIDGETS.md says how to add one.
//
//   kind     its name in a mark
//   file     the file in kit/: a Mark, or with `by: "hand"` an Item that takes the pointer and
//            the keys while the tool is chosen, and leaves no mark
//   key      its letter; the same letter again goes to the next of its `styles`
//   by       how it is drawn: "box" from corner to corner, "line" from end to end, "path" along
//            the pointer, "point" where it is clicked
//   layer    0 part of the picture, 1 the marker, 2 the spotlight's shade, 3 above everything
Singleton {
	readonly property var tools: [
		{
			kind: "arrow", file: "Arrow", key: "A", name: "Arrow", symbol: "north_east", by: "line", layer: 3,
			says: "Drag it to where it points. Pull its middle to bend it.",
			styles: [["arrow", "Arrow"], ["both", "Both ends"], ["line", "Line"]]
		},
		{
			kind: "box", file: "Box", key: "B", name: "Box", symbol: "crop_square", by: "box", layer: 3,
			says: "Drag it round something. Shift keeps it square.", styles: [["box", "Box"], ["oval", "Oval"], ["full", "Filled"]]
		},
		{
			kind: "pen", file: "Pen", key: "P", name: "Pen", symbol: "draw", by: "path", layer: 3,
			says: "Draw. The line is smoothed as you go."
		},
		{
			kind: "marker", file: "Marker", key: "M", name: "Marker", symbol: "ink_highlighter", by: "line", layer: 1,
			says: "Drag it over text. It keeps to the lines and lies under the letters."
		},
		{
			kind: "text", file: "Words", key: "T", name: "Text", symbol: "title", by: "point", layer: 3,
			says: "Click where it goes, and write.", styles: [["plain", "Plain"], ["ground", "On a background"]]
		},
		{
			kind: "number", file: "Number", key: "N", name: "Number", symbol: "counter_1", by: "point", layer: 3,
			says: "Click for each step, and it counts on. Drag, and it points.", styles: [["numbers", "1 2 3"], ["letters", "A B C"]]
		},
		{
			kind: "hide", file: "Hide", key: "H", name: "Hide", symbol: "blur_on", by: "box", layer: 0,
			says: "Drag it over what nobody should see. It is not in the saved picture.",
			styles: [["dots", "Dots"], ["blur", "Blur"], ["solid", "Solid"]]
		},
		{
			kind: "light", file: "Light", key: "S", name: "Spotlight", symbol: "highlight", by: "box", layer: 2,
			says: "Drag it round what counts. The rest goes dim.", styles: [["box", "Box"], ["oval", "Oval"]]
		},
		{
			kind: "lens", file: "Lens", key: "L", name: "Magnifier", symbol: "zoom_in", by: "box", layer: 3,
			says: "Drag it round something small to show it large beside it.",
			styles: [["2", "2 times"], ["3", "3 times"], ["4", "4 times"]]
		},
		{
			kind: "ruler", file: "Ruler", key: "R", name: "Ruler", symbol: "straighten", by: "line", layer: 3,
			says: "Drag it from edge to edge to measure in pixels."
		},
		{
			kind: "ink", file: "Ink", key: "I", name: "Colour", symbol: "colorize", by: "hand",
			says: "Point at a colour. Enter or a click copies it and draws with it."
		},
		{
			kind: "words", file: "Reader", key: "W", name: "Words", symbol: "document_scanner", by: "hand",
			says: "Drag round some text, or press Enter for all of it. The words are copied."
		},
		{
			kind: "ground", file: "Ground", key: "G", name: "Background", symbol: "wallpaper", by: "hand",
			says: "Puts the picture on a background. + and − change the room round it.",
			styles: [["none", "None"], ["theme", "Theme"], ["accent", "Accent"], ["wall", "Wallpaper"]]
		}
	]
	function of(kind: string): var { return tools.find(t => t.kind === kind) ?? tools[0]; }
	function byKey(key: int): var { return tools.find(t => key === t.key.charCodeAt(0)) ?? null; }
	function layer(m: var): int { return of(m.kind).layer; }
	function url(kind: string): url { return Qt.resolvedUrl("kit/" + of(kind).file + ".qml"); }
}
