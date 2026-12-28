import QtQuick
import qs

// The light on the upper edge of a panel or a pill: a hairline that begins in the accent, goes
// over to the companion and runs out.
//   Catch { x: 16; width: parent.width - 32 }
Hairline {
	id: root
	property real strength: Theme.lightTheme ? 0.6 : 0.75
	color: "transparent"
	gradient: Gradient {
		orientation: Gradient.Horizontal
		GradientStop { position: 0; color: Theme.alpha(Theme.accent, 0) }
		GradientStop { position: 0.26; color: Theme.alpha(Theme.accent, root.strength) }
		GradientStop { position: 0.52; color: Theme.alpha(Theme.companion, root.strength * 0.5) }
		GradientStop { position: 0.86; color: Theme.alpha(Theme.companion, 0) }
	}
}
