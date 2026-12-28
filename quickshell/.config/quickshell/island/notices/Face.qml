import QtQuick
import Quickshell
import qs
import qs.parts
import "said.mjs" as Said

// The icon of the program a notification is from. The island's own parts have a symbol; a
// program whose icon is missing or cannot be read gets its first letter.
//   Face { width: 40; app: notice.appName; entry: notice.desktopEntry; icon: notice.appIcon }
Item {
	id: root
	property string app: ""
	property string entry: ""
	property string icon: ""
	property bool urgent: false
	readonly property var own: Said.own(app)
	readonly property string found: {
		if (own) return "";
		const e = (entry ? Programs.byId(entry) : null) ?? (app ? Programs.of(app) : null);
		for (const name of [e?.icon, Said.icon(icon), entry, app.toLowerCase()]) {
			const p = !name ? "" : name.startsWith("/") ? Said.uri(name) : Quickshell.iconPath(name, true);
			if (p) return p;
		}
		return Said.uri(icon);
	}
	readonly property bool shown: found !== "" && picture.status !== Image.Error
	// Each program without an icon always gets the same colour.
	readonly property color tone: urgent ? Theme.red
		: Theme.hue(
			own?.hue ?? ["blue", "teal", "mauve", "peach", "green", "sapphire", "pink"][
				[...app].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 9973, 7) % 7
			]
		)
	readonly property color sheet: Theme.mix(Theme.surface, tone, Theme.lightTheme ? 0.36 : 0.3)
	readonly property color sign: Theme.readable(tone, 4.5, [sheet])
	implicitWidth: 40
	implicitHeight: width
	height: width
	Clip {
		anchors.fill: parent; visible: root.shown
		Photo { id: picture; anchors.fill: parent; fillMode: Image.PreserveAspectFit; source: root.found }
	}
	Rectangle {
		anchors.fill: parent; visible: !root.shown
		radius: width * 0.28
		gradient: Gradient {
			GradientStop { position: 0; color: root.sheet }
			GradientStop { position: 1; color: Theme.mix(Theme.surface, root.tone, Theme.lightTheme ? 0.2 : 0.14) }
		}
		Symbol {
			anchors.centerIn: parent; visible: root.own !== null
			text: root.own?.symbol ?? ""
			size: Math.round(root.width * 0.56)
			color: root.sign
		}
		Title {
			anchors.centerIn: parent; visible: root.own === null
			text: Said.signs(Said.called(root.app))[0] ?? ""
			size: root.width > 30 ? Theme.type.title : Theme.type.small
			color: root.sign
		}
	}
}
