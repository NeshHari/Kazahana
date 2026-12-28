import QtQuick
import qs.seseragi
import qs.door

// The bird of the lock (door/Bird.qml) at rest in its pose. `high` is how tall it is, in pixels.
Bird {
	id: bird
	property real high: 800
	size: high / 162
	lit: 1; strength: 1; ground: false
	Component.onCompleted: { still(); if (mood === "open") springs.wide.from(0); }
}
