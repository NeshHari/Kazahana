import QtQuick

// The dark over the lock when nobody is there. Black in every theme, because a black pixel
// gives no light.
Rectangle {
	property real part: 0
	color: "#000000"
	opacity: part; visible: part > 0.002
}
