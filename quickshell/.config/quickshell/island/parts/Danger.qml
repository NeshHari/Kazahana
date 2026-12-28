import QtQuick
import QtQuick.Shapes
import qs

// The background of what waits for its second press before it ends, deletes or forgets something:
// red with slanting stripes, like barrier tape. No accent looks like that, not even a red one, and
// nothing else may. On it go the symbol `warning` and words that begin with "Again to", in
// Theme.base. A Button does all of that with `armed`; a Press draws the ground with `warns`.
//   Danger { anchors.fill: parent; opacity: sure ? 1 : 0; visible: opacity > 0 }
Shape {
	id: root
	property real radius: Theme.round.inner
	// Moved away from the colour of the words, so that they read equally well on both stripes.
	readonly property color deep: Theme.mix(Theme.red, Theme.text, Theme.lightTheme ? 0.34 : 0.3)
	preferredRendererType: Shape.CurveRenderer
	ShapePath {
		strokeColor: "transparent"
		fillGradient: LinearGradient {
			x1: 0; y1: 0; x2: 10; y2: 10; spread: ShapeGradient.RepeatSpread
			GradientStop { position: 0; color: Theme.red }
			GradientStop { position: 0.47; color: Theme.red }
			GradientStop { position: 0.53; color: root.deep }
			GradientStop { position: 0.94; color: root.deep }
			GradientStop { position: 1; color: Theme.red }
		}
		PathRectangle { width: root.width; height: root.height; radius: Math.min(root.radius, root.height / 2) }
	}
}
