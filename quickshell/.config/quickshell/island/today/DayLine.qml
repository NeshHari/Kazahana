import QtQuick
import qs
import qs.parts
import qs.seseragi
// Last, since qs.parts has its own Shape.
import QtQuick.Shapes
import "layout.mjs" as Layout

// The whole day from midnight to midnight, as a sky over the sea. Its colours are the
// light of each hour, and the sun, or by night the moon, stands at the time it is now.
// Events lie on the horizon. It is redrawn once a minute; the only animation is the sun
// coming up as it opens.
Clip {
	id: root
	property real hour: 12
	// { rise, set, known } in hours (layout.mjs), and the height of the sun at noon, in degrees.
	property var sun: ({ rise: 6.5, set: 18.5, known: false })
	property real noon: 40
	property real moonAge: 0.5
	// { from, to (hours), hue, name } and { at, hue }
	property var events: []
	property var dots: []
	// The depth of the sea in pixels.
	property real sea: 54
	property bool live: false
	// There is text on the left of the sea.
	property bool written: false
	// Where there is text in the sky: { x, y, w, h }.
	property var words: []
	radius: Theme.round.card
	color: Theme.base

	readonly property bool pale: Theme.lightTheme
	readonly property real horizon: height - sea
	readonly property real sunHigh: Math.min(
		Layout.clear(words, sun, width, horizon, true), Math.max(30, (horizon - 66) * (0.62 + 0.38 * Math.min(1, noon / 62)))
	)
	readonly property real moonHigh: Math.min(Layout.clear(words, sun, width, horizon, false), Math.max(20, (horizon - 66) * 0.42))
	function px(h: real): real { return width * h / 24; }
	function py(h: real): real { const l = Layout.height(h, sun); return horizon - l.up * (l.day ? sunHigh : moonHigh); }
	readonly property var now: Layout.height(hour, sun)

	readonly property color night: Theme.mix(Theme.base, Theme.hue(pale ? "lavender" : "blue"), pale ? 0.34 : 0.16)
	readonly property color noonday: Theme.mix(Theme.base, Theme.hue("sky"), pale ? 0.32 : 0.36)
	readonly property color between: Theme.mix(Theme.mix(night, noonday, 0.5), Theme.hue(pale ? "pink" : "mauve"), pale ? 0.12 : 0.18)
	readonly property bool dark: sun.set <= sun.rise
	readonly property bool bright: sun.set - sun.rise >= 24
	readonly property color first: bright ? noonday : night
	readonly property real half: Math.min(2.6, (sun.set - sun.rise) / 3)
	function stop(h: real): real { return Math.max(0, Math.min(1, h / 24)); }
	Rectangle {
		anchors.fill: parent
		gradient: Gradient {
			orientation: Gradient.Horizontal
			GradientStop { position: root.stop(root.sun.rise - 2.4); color: root.first }
			GradientStop { position: root.stop(root.sun.rise); color: root.dark || root.bright ? root.first : root.between }
			GradientStop { position: root.stop(root.sun.rise + root.half); color: root.dark ? root.night : root.noonday }
			GradientStop { position: root.stop(root.sun.set - root.half); color: root.dark ? root.night : root.noonday }
			GradientStop { position: root.stop(root.sun.set); color: root.dark || root.bright ? root.first : root.between }
			GradientStop { position: root.stop(root.sun.set + 2.4); color: root.first }
		}
	}
	component Drawn: Shape { anchors.fill: parent; preferredRendererType: Shape.CurveRenderer }
	// The glow of sunrise and sunset.
	readonly property color fire: pale ? Theme.mix(sunny, Theme.surface, 0.42) : Theme.hue("peach")
	component Fire: Shape {
		property real at: 0
		property string outer: "mauve"
		visible: !root.dark && !root.bright
		x: root.px(at) - 150; y: root.horizon - 150; width: 300; height: 300
		transform: Scale { origin.x: 150; origin.y: 150; yScale: 0.62 }
		preferredRendererType: Shape.CurveRenderer
		ShapePath {
			strokeColor: "transparent"
			fillGradient: RadialGradient {
				centerX: 150; centerY: 150; centerRadius: 150; focalX: 150; focalY: 150
				GradientStop { position: 0; color: Theme.alpha(root.fire, root.pale ? 0.85 : 0.72) }
				GradientStop { position: 0.28; color: Theme.alpha(root.fire, root.pale ? 0.5 : 0.4) }
				GradientStop { position: 0.6; color: Theme.alpha(Theme.hue(outer), root.pale ? 0.13 : 0.16) }
				GradientStop { position: 1; color: Theme.alpha(Theme.hue(outer), 0) }
			}
			PathAngleArc { centerX: 150; centerY: 150; radiusX: 150; radiusY: 150; startAngle: 0; sweepAngle: 360 }
		}
	}
	Fire { at: root.sun.rise; outer: "pink" }
	Fire { at: root.sun.set }
	// Colour gathers at the horizon; the sky above is dimmed for the text.
	Rectangle {
		width: parent.width; height: root.horizon
		gradient: Gradient {
			GradientStop { position: 0; color: Theme.alpha(Theme.base, root.pale ? 0.7 : 0.78) }
			GradientStop { position: 0.45; color: Theme.alpha(Theme.base, root.pale ? 0.42 : 0.5) }
			GradientStop { position: 1; color: Theme.alpha(Theme.base, 0) }
		}
	}
	// Stars in the hours of night, but not behind the text.
	Drawn {
		opacity: root.pale ? 0.9 : 0.6
		ShapePath {
			strokeColor: "transparent"; fillColor: root.pale ? Theme.surface : Theme.text
			PathSvg {
				path: {
					let d = "M 0 0";
					const part = x => x - Math.floor(x), top = Math.max(112, ...root.words.map(w => w.y + w.h + 4)),
						deep = root.horizon - 12 - top;
					for (let i = 1; i < 90 && deep > 0; i++) {
						const x = part(i * 0.754877666 + 0.13) * 24, y = top + part(i * 0.569840291 + 0.37) * deep,
							r = part(i * 0.324717957) > 0.75 ? 1.2 : 0.7;
						if (!root.bright && (x < root.sun.rise - 1.2 || x > root.sun.set + 1.2))
							d += ` M ${(root.px(x) - r).toFixed(1)} ${y.toFixed(1)} a ${r} ${r} 0 1 0 ${2 * r} 0 a ${r} ${r} 0 1 0 ${-2 * r} 0 Z`;
					}
					return d;
				}
			}
		}
	}

	// --- The path over the sky: solid as far as the sun has come, dotted from there on.
	readonly property color sunny: Theme.name.startsWith("ukiyo") ? Theme.mix(Theme.own, Theme.hue("peach"), 0.3)
		: Theme.shining(Theme.mix(Theme.hue("yellow"), Theme.hue("peach"), 0.35))
	readonly property color moony: Theme.mix(pale ? Theme.surface : Theme.hue("text"), Theme.hue("yellow"), pale ? 0.16 : 0.3)
	readonly property color light: now.day ? sunny : moony
	function way(from: real, to: real): var {
		const out = [], n = Math.max(2, Math.ceil((to - from) * 5));
		if (to - from < 0.02) return [Qt.point(-9, -9), Qt.point(-9, -9)];
		for (let i = 0; i <= n; i++) { const h = from + (to - from) * i / n; out.push(Qt.point(px(h), py(h))); }
		return out;
	}
	readonly property real seen: Math.max(sun.rise, Math.min(sun.set, hour))
	// The light under the solid part.
	Drawn {
		ShapePath {
			strokeColor: "transparent"
			fillGradient: LinearGradient {
				y1: root.horizon - root.sunHigh; y2: root.horizon
				GradientStop { position: 0; color: Theme.alpha(root.sunny, root.pale ? 0.26 : 0.22) }
				GradientStop { position: 1; color: Theme.alpha(root.sunny, 0.02) }
			}
			PathPolyline {
				path: [
					Qt.point(root.px(root.sun.rise), root.horizon), ...root.way(root.sun.rise, root.seen).filter(p => p.y > 0),
					Qt.point(root.px(root.seen), root.horizon)
				]
			}
		}
	}
	component Way: ShapePath {
		fillColor: "transparent"; strokeWidth: 1.6; strokeColor: Theme.alpha(Theme.text, root.pale ? 0.3 : 0.28)
		strokeStyle: ShapePath.DashLine; dashPattern: [0.1, 3.8]; capStyle: ShapePath.RoundCap
	}
	Drawn {
		Way { PathPolyline { path: root.way(0, root.dark ? 24 : root.sun.rise) } }
		Way { PathPolyline { path: root.way(root.seen, root.sun.set) } }
		Way { PathPolyline { path: root.way(root.sun.set, root.dark ? root.sun.set : 24) } }
		Way {
			strokeStyle: ShapePath.SolidLine
			strokeWidth: 2
			strokeColor: Theme.alpha(root.sunny, 0.85)
			PathPolyline { path: root.way(root.sun.rise, root.seen) }
		}
	}

	// --- The sun or the moon. It rises out of the sea as this opens.
	Spring { id: up; to: root.live ? 1 : 0; feel: Water.calm; epsilon: 0.002 }
	onLiveChanged: if (live) up.from(0)
	// Clipped at the horizon.
	Item {
		width: root.width; height: root.horizon; clip: true
		Item {
			id: body
			x: root.px(root.hour); y: root.horizon - (root.horizon - root.py(root.hour)) * up.value
			Repeater {
				model: root.now.day ? [[150, 0.06], [100, 0.09], [62, 0.16]] : [[96, 0.05], [58, 0.1]]
				Rectangle {
					required property var modelData
					anchors.centerIn: parent; width: modelData[0]; height: width; radius: width / 2
					color: Theme.alpha(root.light, modelData[1])
				}
			}
			Rectangle { visible: root.now.day; anchors.centerIn: parent; width: 32; height: 32; radius: 16; color: root.sunny }
			Rectangle {
				visible: !root.now.day; anchors.centerIn: parent; width: 26; height: 26; radius: 13
				color: Theme.mix(root.night, root.moony, root.pale ? 0.35 : 0.18)
			}
			Shape {
				visible: !root.now.day
				x: -13; y: -13; width: 26; height: 26
				preferredRendererType: Shape.CurveRenderer
				ShapePath {
					strokeColor: "transparent"; fillColor: root.moony
					PathSvg {
						// Half the rim on the lit side, and half an ellipse where the shadow begins.
						path: {
							const r = 13, a = root.moonAge, k = Math.max(0.4, r * Math.abs(Math.cos(2 * Math.PI * a))).toFixed(2),
								more = a < 0.5 ? 1 : 0, half = a > 0.25 && a < 0.75;
							return `M ${r} 0 A ${r} ${r} 0 0 ${more} ${r} ${2 * r} A ${k} ${r} 0 0 ${half ? more : 1 - more} ${r} 0 Z`;
						}
					}
				}
			}
		}
	}

	// --- The sea, and the sun's reflection on it.
	Rectangle {
		y: root.horizon; width: parent.width; height: root.sea
		color: Theme.alpha(
			Theme.mix(Theme.base, Theme.hue(root.pale ? "sapphire" : "crust"), root.pale ? 0.16 : 0.6), root.pale ? 0.62 : 0.66
		)
	}
	// No reflection through the name of an event.
	readonly property bool crossed: sea < 60
		&& events.some(e => px(e.from) < px(hour) + 26 && px(e.from) + e.name.length * 6 > px(hour) - 26)
	Repeater {
		model: root.crossed ? 0 : root.sea < 60 || root.written && root.px(root.hour) < 400 ? 3
			: Math.min(9, Math.floor((root.sea - 22) / 8))
		Rectangle {
			required property int index
			readonly property real long: (46 - index * (240 / root.sea)) * (index % 2 ? 0.72 : 1)
			x: body.x - long / 2 + (index % 3 - 1) * 4; y: root.horizon + 7 + index * 8
			width: Math.max(6, long); height: 2; radius: 1
			color: Theme.alpha(root.light, (root.pale ? 0.5 : 0.34) * (1 - index / 10) * Math.min(1, up.value))
		}
	}
	Hairline { y: root.horizon - 0.5; width: parent.width; color: Theme.alpha(Theme.text, 0.2) }

	// --- The events. Their names stand below, as wide as the gap to the next one.
	readonly property color ink: Theme.mix(Theme.text, Theme.soft, 0.4)
	Repeater {
		id: names
		model: root.events
		// itemAt() tells nobody when there is an item at last.
		property int made: 0
		onItemAdded: made++
		Item {
			id: one
			required property var modelData
			required property int index
			readonly property bool over: modelData.to <= root.hour
			readonly property bool on: !over && modelData.from <= root.hour
			readonly property real from: root.px(modelData.from)
			readonly property real next: index + 1 < root.events.length ? root.px(root.events[index + 1].from) : root.width - 4
			Rectangle {
				x: one.from - 2; y: root.horizon - 7; width: Math.max(10, root.px(one.modelData.to) - one.from) + 4; height: 14; radius: 7
				color: Theme.base; opacity: 0.8
			}
			Rectangle {
				x: one.from; y: root.horizon - 5; width: Math.max(10, root.px(one.modelData.to) - one.from); height: 10; radius: 5
				color: one.over ? Theme.mix(Theme.base, Theme.hue(one.modelData.hue), 0.45) : Theme.hue(one.modelData.hue)
			}
			// Where its name ends. With too little room up to the next event, the name ends there and begins earlier.
			// One without room for its name passes on where the last name ended.
			readonly property real before: names.made > 0 ? names.itemAt(index - 1)?.end ?? 0 : 0
			readonly property bool shows: called.width >= Math.min(called.implicitWidth, 40)
			readonly property real end: shows ? called.x + called.width : before
			readonly property bool tight: next - from - 8 < Math.min(called.implicitWidth, 40)
			Label {
				id: called
				x: one.tight ? Math.max(one.before + 10, one.next - 8 - implicitWidth) : one.from
				y: root.horizon + 9; height: 16
				width: Math.min(implicitWidth, one.next - x - 8); visible: one.shows
				text: one.modelData.name; font { pixelSize: Theme.type.note; weight: one.on ? Font.Medium : Font.Normal }
				color: root.ink; opacity: one.over ? 0.75 : 1
			}
		}
	}
	Repeater {
		model: root.dots
		Rectangle {
			required property var modelData
			x: root.px(modelData.at) - 5; y: root.horizon - 5; width: 10; height: 10; radius: 5
			color: Theme.base; border { width: 2.5; color: Theme.hue(modelData.hue) }
		}
	}
	// The time now.
	Rectangle { x: root.px(root.hour) - 1.5; y: root.horizon - 9; width: 3; height: 18; radius: 1.5; color: Theme.text }

	// When the sun rises and sets.
	component Edge: Row {
		property real at: 0
		property bool rises: false
		visible: root.sun.known
		x: Math.max(12, Math.min(root.width - width - 12, root.px(at) - width / 2)); y: root.height - 21; height: 14; spacing: 3
		Symbol { height: 14; size: 14; text: parent.rises ? "arrow_upward" : "arrow_downward"; color: root.ink }
		Label {
			height: 14
			text: {
				const m = Math.round(parent.at * 60);
				return String(Math.floor(m / 60) % 24).padStart(2, "0") + ":" + String(m % 60).padStart(2, "0");
			}
			font.pixelSize: Theme.type.note
			color: root.ink
		}
	}
	Edge { at: root.sun.rise; rises: true }
	Edge { at: root.sun.set }
	Rectangle { anchors.fill: parent; radius: root.radius; color: "transparent"; border { width: 1; color: Theme.alpha(Theme.text, 0.06) } }
}
