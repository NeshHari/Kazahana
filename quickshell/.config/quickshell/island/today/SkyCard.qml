import QtQuick
import qs
import qs.parts
import "../sky.mjs" as Sky

// The weather now, what is worth knowing about it, and the next twelve hours.
Place {
	id: root
	property double time: 0
	readonly property var weather: WeatherState.weather
	readonly property var now: WeatherState.now
	readonly property bool whole: Sky.whole(weather)
	readonly property var hours: whole ? Sky.hours(weather, Math.floor(Sky.hourOf(weather, Sky.there(weather, time))), 13) : []
	readonly property string says: Sky.say(weather, time, WeatherState.miles)[0] ?? (now ? "Feels like " + WeatherState.degrees(now.feels) : "")
	readonly property string where: WeatherState.place?.name ?? WeatherState.place?.label?.split(",")[0] ?? ""
	readonly property int code: now?.code ?? 3
	function lit(code: int, night: bool): color {
		return code >= 51 ? Theme.write("sapphire") : code < 3 ? Theme.write(night ? "lavender" : "yellow") : Theme.soft;
	}

	Figure {
		x: 14; y: root.tall ? 10 : 11; height: root.tall ? 48 : 34
		text: root.now ? WeatherState.degrees(root.now.temperature) : ""
		size: root.tall ? Theme.type.large : Theme.type.figure
		still: true
	}
	Symbol {
		x: (root.wide ? 232 : root.width) - width - 14; y: root.tall ? 14 : 12
		height: root.tall ? 40 : 32
		text: root.now?.symbol ?? ""
		size: root.tall ? 38 : 30
		color: root.lit(root.code, root.now?.night ?? false)
	}
	Title { x: 14; y: root.tall ? 60 : 47; height: 20; width: (root.wide ? 232 : root.width) - 28; text: root.now?.words ?? "" }
	Label {
		x: 14; y: root.tall ? 80 : 68; height: 18; width: (root.wide ? 232 : root.width) - 28
		text: root.says
		color: Theme.soft
		font.pixelSize: Theme.type.small
	}

	// The hours as a curve, with the chance of rain as bars below it.
	Item {
		id: plot
		visible: root.tall && root.hours.length > 6
		x: 18; y: 126; width: root.width - 36; height: 46
		readonly property var warmth: root.hours.map(h => h.temperature)
		readonly property real step: width / Math.max(1, warmth.length - 1)
		Repeater {
			model: plot.visible ? root.hours.slice(0, -1) : []
			Rectangle {
				required property var modelData
				required property int index
				height: Math.max(0, (modelData.rain ?? 0) / 100 * 40); y: 46 - height
				x: index * plot.step + 2; width: plot.step - 4; radius: 2.5
				visible: height > 1.5; color: Theme.alpha(Theme.hue("sapphire"), 0.32)
			}
		}
		Hairline { y: 46; width: parent.width; color: Theme.alpha(Theme.text, 0.08) }
		Curve {
			anchors.fill: parent
			values: plot.warmth; colour: Theme.hue("peach"); thick: 2.2
			readonly property real least: Math.min(...plot.warmth, 99)
			readonly property real most: Math.max(...plot.warmth, -99)
			readonly property real spread: Math.max(6, most - least)
			low: (most + least - spread) / 2 - spread * 0.35; high: low + spread * 1.4
		}
	}
	// Labels for some of the hours: four round the curve, or eight in a row on a wide card.
	Repeater {
		model: root.tall ? [0, 4, 8, 12] : root.wide ? [1, 2, 3, 4, 6, 8, 10, 12] : []
		Item {
			id: mark
			required property int modelData
			required property int index
			readonly property var h: root.hours[modelData] ?? null
			visible: h !== null
			x: root.tall ? Math.max(12 + width / 2, Math.min(root.width - 12 - width / 2, plot.x + plot.step * modelData)) - width / 2
				: 256 + index * (root.width - 270) / 8
			width: root.tall ? 40 : (root.width - 270) / 8
			readonly property int side: root.wide ? Text.AlignHCenter : index === 0 ? Text.AlignLeft : index === 3 ? Text.AlignRight
				: Text.AlignHCenter
			Label {
				y: root.tall ? 105 : 14; width: parent.width
				horizontalAlignment: mark.side
				height: 16
				text: root.wide ? Sky.clock(mark.h?.at ?? 0) : WeatherState.degrees(mark.h?.temperature ?? 0)
				font { pixelSize: Theme.type.small; weight: root.wide ? Font.Normal : Font.Medium }
				color: root.wide ? Theme.soft : Theme.text
			}
			Symbol {
				visible: root.wide; y: 34; width: parent.width; height: 26
				text: mark.h ? Sky.look(mark.h.code, mark.h.night).symbol : ""
				size: 20
				color: root.lit(mark.h?.code ?? 3, mark.h?.night ?? false)
			}
			Label {
				y: root.tall ? 178 : 66; width: parent.width
				horizontalAlignment: mark.side
				height: 18
				text: root.wide ? WeatherState.degrees(mark.h?.temperature ?? 0) : mark.index === 0 ? "Now" : Sky.clock(mark.h?.at ?? 0)
				font.pixelSize: root.wide ? Theme.type.body : Theme.type.note
				color: root.wide ? Theme.text : Theme.soft
			}
		}
	}
}
