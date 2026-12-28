import QtQuick
import qs.shot
import "../marks.mjs" as Marks

// A spotlight. All of them share one shade, which Sheet.qml draws; this only answers the pointer.
Mark {
	function hits(p: point): string { return Marks.onBox(p, { x: 0, y: 0, w: width, h: height }, 8, mark.style === "oval"); }
}
