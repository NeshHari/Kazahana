import QtQuick

// What a window looks like, from its picture. A hidden window keeps the size it had until it is shown, so its
// picture may be smaller or larger than the place the window has now. It is never squeezed or blown up to fit: what
// is too large is cut off, and where it ends too early its own ground goes on.
Item {
	id: root
	property string source: ""
	// How many dots of the picture are one of the window's, and how large one of the window's is here.
	property real fine: 1
	property real part: 1
	// Stays true while the next picture loads: the last one is still there.
	property bool there: false
	// Of the picture that shows, not of the one that is loading.
	property real taken: 1
	onSourceChanged: if (!source) there = false
	readonly property size own: Qt.size(face.implicitWidth, face.implicitHeight)
	readonly property real drawn: part / taken
	readonly property bool fits: Math.abs(own.width * drawn - width) < 4 && Math.abs(own.height * drawn - height) < 4
	Image {
		id: face
		width: root.fits ? root.width : root.own.width * root.drawn; height: root.fits ? root.height : root.own.height * root.drawn
		source: root.source
		visible: root.there
		asynchronous: true; cache: false; retainWhileLoading: true
		smooth: true; mipmap: true
		onStatusChanged: if (status === Image.Ready) { root.taken = root.fine; root.there = true; }
	}
	// To the right each row goes on, as a title bar does. Below there may be a line of text just at the end, so there
	// it is all of the colour in the lower right corner. Both are taken a few dots in, past a line round the window.
	Repeater {
		model: root.there && !root.fits && (face.width < root.width - 1 || face.height < root.height - 1) ? 2 : 0
		Image {
			required property int index
			readonly property bool below: index > 0
			sourceClipRect: Qt.rect(root.own.width - 4, below ? root.own.height - 4 : 0, 1, below ? 1 : root.own.height)
			x: below ? 0 : face.width; y: below ? face.height : 0
			width: Math.max(0, root.width - x); height: below ? Math.max(0, root.height - y) : face.height
			source: root.source
			cache: false; retainWhileLoading: true
			smooth: false
		}
	}
}
