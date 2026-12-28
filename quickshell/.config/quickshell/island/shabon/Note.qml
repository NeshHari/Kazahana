import QtQuick
import qs

// Some wallpapers have a soap bubble painted in them. PICTURE.bubble, a small file beside the picture, says where:
// x and y of its middle as shares of the picture, and its radius as a share of the height ("0.5 0.44 0.29"). The
// chooser then shows that painted bubble without drawing a skin over it. `painted` is those numbers, or null.
Watched {
	id: root
	property string picture: ""
	path: picture ? picture + ".bubble" : ""
	watchChanges: false; blockLoading: true
	readonly property var painted: {
		const n = picture ? (text() ?? "").trim().split(/\s+/).map(Number) : [];
		return n.length === 3 && n.every(Number.isFinite) && n[2] > 0.02 && n[2] <= 0.5 ? { x: n[0], y: n[1], r: n[2], close: 0.5 / n[2] }
			: null;
	}
}
