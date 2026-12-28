import QtQuick

// Whether the pointer really moved. Rows that come, go or scroll under a resting pointer report a
// move as well, and would take the selection from the keys: the next key would open or forget the
// wrong row. One for each panel, in the panel itself and not in its list, as it has to follow the
// pointer everywhere:
//   Resting { id: pointer }
//   MouseArea { id: row; hoverEnabled: true; onPositionChanged: e => { if (pointer.moved(row, e)) list.currentIndex = index; } }
HoverHandler {
	id: root
	function moved(area: Item, e: var): bool { return stirred(area.mapToItem(null, e.x, e.y)); }
	// The same for a point in the window. Items above this one get a move first, so scenePosition is
	// still where the pointer was. When it enters, the first event only gives its position.
	function stirred(at: point): bool {
		const was = point.scenePosition;
		return hovered && (Math.abs(at.x - was.x) >= 0.5 || Math.abs(at.y - was.y) >= 0.5);
	}
}
