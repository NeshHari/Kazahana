import QtQuick
import qs
import qs.parts

// The song and its cover: small beside the title, or filling the card where it is tall.
Place {
	id: root
	property bool live: false
	readonly property bool plays: Music.playing !== null
	readonly property color hue_: Music.tint
	tone: hue_

	// On a narrow card the cover is smaller, to leave more room for the title.
	readonly property real big: at.w < 260 ? 62 : 76
	Cover {
		id: cover; x: root.tall ? 1 : 12; y: root.tall ? 1 : 12
		width: root.tall ? root.width - 2 : root.big; height: root.tall ? root.height - 2 : root.big
		radius: root.tall ? Theme.round.card - 1 : Theme.round.inner
		source: Music.art
	}
	Rectangle {
		visible: root.tall; anchors.fill: cover; radius: cover.radius
		gradient: Gradient {
			GradientStop { position: 0.25; color: Theme.alpha(Theme.base, 0) }
			GradientStop { position: 0.6; color: Theme.alpha(Theme.base, 0.8) }
			GradientStop { position: 0.8; color: Theme.alpha(Theme.base, 0.94) }
			GradientStop { position: 1; color: Theme.base }
		}
	}
	readonly property real side: tall ? 14 : big + (big < 70 ? 22 : 26)
	readonly property bool whole: !called.truncated && !by.truncated
	Title {
		id: called; x: root.side; y: root.tall ? root.height - 84 : 13; width: root.width - x - 12
		height: 22
		text: Music.title || Music.name
	}
	Label {
		id: by; x: root.side; y: root.tall ? root.height - 63 : 34; width: root.width - x - 12
		height: 18
		text: Music.artist || Music.album
		color: root.tall ? Theme.text : Theme.soft
		font.pixelSize: Theme.type.small
	}
	// A near miss counts as the button, not the card.
	MouseArea {
		x: root.side - 6; y: root.height - 48; width: 42; height: 42
		cursorShape: Qt.PointingHandCursor
		onClicked: Music.toggle()
		onDoubleClicked: { }
	}
	Press {
		area.onDoubleClicked: { }
		x: root.side; y: root.height - 42; width: 30; height: 30
		aloud: root.plays ? "Pause" : "Play"
		rest: Theme.alpha(Theme.text, 0.12); lit: Theme.alpha(Theme.text, 0.2)
		onPressed: Music.toggle()
		Symbol { anchors.centerIn: parent; text: root.plays ? "pause" : "play_arrow"; size: 19; color: Theme.text }
	}
	// How far it is, and how it sounds: the liquid of the bar, in a glass of its own.
	SongWater {
		objectName: "card"
		visible: Music.length > 0 || Music.playing !== null || moving
		x: root.side + 42; y: root.height - 36; width: Math.max(0, root.width - x - 14); height: 18
		value: Music.progress; pace: Music.playing && Music.length > 0 ? (Music.player.rate || 1) / Music.length : 0
		tone: root.hue_; ground: root.tall ? Theme.base : Theme.surface; film: Theme.alpha(Theme.text, 0.12)
		depth: 6; lift: 8; clear: 99
		live: root.live && root.had
	}
}
