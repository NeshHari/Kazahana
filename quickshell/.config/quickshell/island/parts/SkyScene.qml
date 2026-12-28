import QtQuick
import QtQuick.Shapes
import qs
import qs.seseragi

// A sky in the colours of the theme, with the weather and the sun or the moon. Every part
// follows a spring, so one kind of weather flows into another; once they have settled,
// nothing is redrawn.
//   SkyScene { cover: 0.5; rain: 0.7; part: 0.3; day: true; light: 1; wind: 20 }
Clip {
	id: root
	// Cloud, rain, snow and fog, 0 to 1 (look() in sky.mjs), and the wind in km/h.
	property real cover: 0
	property real rain: 0
	property real snow: 0
	property real fog: 0
	property bool bolt: false
	property real wind: 0
	// How far the sun or the moon has come, 0 at its rise and 1 at its set, whether it is the
	// sun, and how light it is (above() in sky.mjs).
	property real part: 0.5
	property bool day: true
	property real light: 1
	// The age of the moon, 0 to 1 (moon() in sky.mjs).
	property real moonAge: 0.5
	// The ends of the arc, in pixels.
	property real arcFrom: width * 0.5
	property real arcTo: width - 44
	readonly property real horizon: height - 38
	radius: Theme.round.card
	color: Theme.base

	// The position on the arc. The sun does not turn into the moon: it sinks where it is,
	// and the moon rises where it should be.
	Spring { id: sunIn; to: root.day ? 1 : 0; feel: Water.flow; epsilon: 0.003 }
	property real sunPart: 0.5
	property real moonPart: 0.5
	Binding { target: root; property: "sunPart"; value: root.part; when: root.day; restoreMode: Binding.RestoreNone }
	Binding { target: root; property: "moonPart"; value: root.part; when: !root.day; restoreMode: Binding.RestoreNone }
	Spring { id: sunWay; to: root.sunPart; feel: Water.flow; epsilon: 0.0008 }
	Spring { id: moonWay; to: root.moonPart; feel: Water.flow; epsilon: 0.0008 }
	Spring { id: lit; to: root.light; feel: Water.calm; epsilon: 0.003 }
	Spring { id: grey; to: root.cover; feel: Water.calm; epsilon: 0.003 }
	Spring { id: wet; to: root.rain; feel: Water.calm; epsilon: 0.003 }
	Spring { id: white; to: root.snow; feel: Water.calm; epsilon: 0.003 }
	Spring { id: mist; to: root.fog; feel: Water.calm; epsilon: 0.003 }
	Spring { id: flash; to: root.bolt ? 1 : 0; feel: Water.drop; epsilon: 0.003 }

	readonly property bool pale: Theme.lightTheme
	readonly property real glow: Math.max(0, 1 - Math.abs(2 * lit.value - 1)) * (1 - 0.6 * grey.value)
	readonly property color over: Theme.hue("overlay1")
	function tinted(night: color, noon: color, share: real): color {
		return Theme.mix(Theme.mix(night, noon, lit.value), over, share * grey.value);
	}
	readonly property color high: tinted(
		Theme.mix(Theme.base, Theme.hue(pale ? "lavender" : "blue"), pale ? 0.42 : 0.12),
		Theme.mix(Theme.base, Theme.hue("sapphire"), pale ? 0.36 : 0.36), 0.22
	)
	readonly property color low: Theme.mix(
		tinted(
			Theme.mix(Theme.base, Theme.hue("mauve"), pale ? 0.2 : 0.24), Theme.mix(Theme.base, Theme.hue("sky"), pale ? 0.16 : 0.24), 0.2
		),
		Theme.hue("peach"), 0.42 * glow
	)
	readonly property color far: Theme.mix(
		Theme.mix(low, Theme.mix(Theme.base, Theme.hue("teal"), pale ? 0.34 : 0.3), 0.72), pale ? Theme.surface : Theme.hue("text"),
		(pale ? 0.75 : 0.42) * white.value
	)
	readonly property color near: Theme.mix(
		Theme.mix(Theme.base, Theme.hue("teal"), (pale ? 0.26 : 0.13) + 0.05 * lit.value), pale ? Theme.surface : Theme.hue("text"),
		(pale ? 0.6 : 0.2) * white.value
	)
	// A text colour for this sky: shifted towards black or white until it has the contrast needed.
	function write(colour: color, need: real): color {
		const grounds = [high, Theme.mix(high, low, 0.6), far, near], to = Qt.color(pale ? "#000000" : "#ffffff");
		let c = colour;
		for (let s = 0.08; s <= 1 && grounds.some(g => Theme.contrast(c, g) < need); s += 0.08) c = Theme.mix(colour, to, s);
		return c;
	}

	Rectangle {
		anchors.fill: parent
		gradient: Gradient {
			GradientStop { position: 0; color: root.high }
			GradientStop { position: 0.86; color: root.low }
		}
	}

	// Scattered points, the same every time. Another "from" gives another set.
	function strewn(count: int, from: int): var {
		const out = [], part = x => x - Math.floor(x);
		for (let i = from; i < from + count; i++)
			out.push([part(i * 0.754877666 + 0.13), part(i * 0.569840291 + 0.37), part(i * 0.324717957)]);
		return out;
	}
	function dot(x: real, y: real, r: real): string {
		return `M ${(x - r).toFixed(1)} ${y.toFixed(1)} a ${r} ${r} 0 1 0 ${2 * r} 0 a ${r} ${r} 0 1 0 ${-2 * r} 0 Z `;
	}
	component Drawn: Shape {
		id: drawn
		property string path: ""
		property color colour: "white"
		anchors.fill: parent
		visible: opacity > 0.004 && path !== ""
		preferredRendererType: Shape.CurveRenderer
		ShapePath { strokeColor: "transparent"; fillColor: drawn.colour; fillRule: ShapePath.WindingFill; PathSvg { path: drawn.path } }
	}
	Drawn {
		colour: root.pale ? Theme.surface : Theme.hue("text")
		opacity: (1 - lit.value) * (1 - 0.85 * grey.value) * (root.pale ? 1 : 0.85)
		path: root.width > 0
			? root.strewn(60, 1).filter(p => p[0] > 0.44 || p[2] < 0.45).map(
				p => root.dot(p[0] * root.width, 6 + p[1] * (root.horizon - 26), p[2] > 0.86 ? 1.5 : p[2] > 0.5 ? 1 : 0.6)
			).join("")
			: ""
	}

	// The arc, and the sun and the moon on it.
	readonly property real rise: horizon - 30
	function wayX(p: real): real { return arcFrom + (arcTo - arcFrom) * p; }
	function wayY(p: real): real { return horizon - Math.sin(Math.PI * Math.max(0, Math.min(1, p))) * rise; }
	Shape {
		anchors.fill: parent
		preferredRendererType: Shape.CurveRenderer
		ShapePath {
			strokeColor: Theme.alpha(Theme.text, root.pale ? 0.26 : 0.22); strokeWidth: 1.5; fillColor: "transparent"
			strokeStyle: ShapePath.DashLine; dashPattern: [0.1, 4]; capStyle: ShapePath.RoundCap
			PathPolyline { path: Array.from({ length: 41 }, (_, i) => Qt.point(root.wayX(i / 40), root.wayY(i / 40))) }
		}
	}
	Item {
		id: sun
		// Ukiyo has the red sun of the prints.
		readonly property color colour: Theme.name.startsWith("ukiyo") ? Theme.mix(Theme.own, Theme.hue("peach"), 0.3)
			: Theme.shining(Theme.mix(Theme.hue("yellow"), Theme.hue("peach"), 0.25 + 0.6 * root.glow))
		x: root.wayX(sunWay.value); y: root.wayY(sunWay.value) + (1 - sunIn.value) * 46
		visible: sunIn.value > 0.004
		opacity: Math.min(1, sunIn.value) * (1 - 0.45 * grey.value)
		Repeater {
			model: [[132, 0.05], [92, 0.08], [60, 0.14]]
			Rectangle {
				required property var modelData
				anchors.centerIn: parent; width: modelData[0]; height: width; radius: width / 2
				color: Theme.alpha(sun.colour, modelData[1] * (1 - 0.5 * grey.value))
			}
		}
		Rectangle { anchors.centerIn: parent; width: 34; height: 34; radius: 17; color: sun.colour }
	}
	Item {
		id: moon
		readonly property real r: 14
		readonly property color colour: Theme.mix(
			root.pale ? Theme.surface : Theme.hue("text"), Theme.hue("yellow"), root.pale ? 0.12 : 0.3
		)
		x: root.wayX(moonWay.value); y: root.wayY(moonWay.value) + sunIn.value * 46
		visible: sunIn.value < 0.996
		opacity: Math.min(1, 1 - sunIn.value) * (1 - 0.45 * grey.value)
		Rectangle { anchors.centerIn: parent; width: 70; height: 70; radius: 35; color: Theme.alpha(moon.colour, root.pale ? 0.22 : 0.07) }
		Rectangle {
			anchors.centerIn: parent; width: 2 * moon.r; height: 2 * moon.r; radius: moon.r
			color: Theme.alpha(moon.colour, root.pale ? 0.35 : 0.16)
		}
		Shape {
			x: -moon.r; y: -moon.r; width: 2 * moon.r; height: 2 * moon.r
			preferredRendererType: Shape.CurveRenderer
			ShapePath {
				strokeColor: "transparent"; fillColor: moon.colour
				PathSvg {
					// Half the rim on the lit side, and half an ellipse where the shadow begins.
					path: {
						const r = moon.r, a = root.moonAge, k = Math.max(0.4, r * Math.abs(Math.cos(2 * Math.PI * a))).toFixed(2),
							more = a < 0.5 ? 1 : 0, half = a > 0.25 && a < 0.75;
						return `M ${r} 0 A ${r} ${r} 0 0 ${more} ${r} ${2 * r} A ${k} ${r} 0 0 ${half ? more : 1 - more} ${r} 0 Z`;
					}
				}
			}
		}
	}

	// Clouds: [x, y, scale, the cover from which it shows, the side it comes from].
	Repeater {
		model: [
			[0.52, 12, 0.9, 0.2, -1], [0.72, 30, 1.3, 0.34, 1], [0.6, 50, 0.85, 0.54, -1], [0.9, 8, 1, 0.62, 1], [0.66, 0, 0.8, 0.76, -1],
			[0.84, 58, 1.05, 0.84, 1]
		]
		Item {
			id: cloud
			required property var modelData
			Spring { id: here; to: root.cover >= cloud.modelData[3] ? 1 : 0; feel: Water.calm; epsilon: 0.003 }
			x: root.width * modelData[0] - 60 * modelData[2] + (1 - here.value) * 90 * modelData[4]
			y: modelData[1]
			scale: modelData[2]; transformOrigin: Item.TopLeft
			visible: opacity > 0.004
			opacity: Math.min(1, here.value) * (root.pale ? 0.92 : 0.86)
			width: 120; height: 50
			readonly property color body: Theme.mix(
				Theme.mix(root.high, root.pale ? Theme.surface : Theme.hue("text"), root.pale ? 0.85 : 0.2 + 0.14 * lit.value), root.over,
				(root.pale ? 0.34 : 0.1) * wet.value
			)
			Shape {
				anchors.fill: parent
				preferredRendererType: Shape.CurveRenderer
				ShapePath {
					strokeColor: "transparent"
					fillGradient: LinearGradient {
						x1: 0; y1: 0; x2: 0; y2: 50
						GradientStop { position: 0; color: cloud.body }
						GradientStop { position: 1; color: Theme.mix(cloud.body, root.low, 0.55) }
					}
					PathSvg { path: "M 18 48 A 17 17 0 0 1 17 14.5 A 25 25 0 0 1 62 8 A 19 19 0 0 1 97 17 A 16.2 16.2 0 0 1 104 48 Z" }
				}
			}
		}
	}
	Shape {
		x: root.width * 0.745; y: 74
		visible: flash.value > 0.004
		opacity: Math.min(1, flash.value); scale: 0.6 + 0.4 * flash.value; transformOrigin: Item.Top
		preferredRendererType: Shape.CurveRenderer
		ShapePath {
			strokeColor: "transparent"
			fillColor: Theme.hue(root.pale ? "peach" : "yellow")
			PathSvg { path: "M 13 0 L 0 25 L 9 25 L 4 46 L 23 17 L 13 17 L 20 0 Z" }
		}
	}

	// The land, with a house whose window is lit at night.
	readonly property var w: x => (x * width).toFixed(1)
	readonly property var h: y => (height - y).toFixed(1)
	Shape {
		anchors.fill: parent
		preferredRendererType: Shape.CurveRenderer
		ShapePath {
			strokeColor: "transparent"; fillColor: root.far
			PathSvg {
				path: `M 0 ${root.h(0)} L 0 ${root.h(30)} C ${root.w(0.14)} ${root.h(52)} ${root.w(0.24)} ${root.h(46)} ${root.w(0.36)} ${root.h(32)} S ${root.w(0.56)} ${root.h(24)} ${root.w(0.68)} ${root.h(38)} S ${root.w(0.9)} ${root.h(58)} ${root.w(1)} ${root.h(40)} L ${root.w(1)} ${root.h(0)} Z`
			}
		}
		ShapePath {
			strokeColor: "transparent"; fillColor: root.near
			PathSvg {
				path: `M 0 ${root.h(0)} L 0 ${root.h(15)} C ${root.w(0.2)} ${root.h(8)} ${root.w(0.34)} ${root.h(24)} ${root.w(0.52)} ${root.h(21)} S ${root.w(0.8)} ${root.h(14)} ${root.w(1)} ${root.h(23)} L ${root.w(1)} ${root.h(0)} Z`
			}
		}
	}
	Item {
		x: root.width * 0.625; y: root.height - 33
		readonly property color wall: Theme.mix(root.near, Theme.base, root.pale ? 0.1 : 0.45)
		Drawn {
			width: 60; height: 24; anchors.fill: undefined
			colour: Theme.mix(root.near, root.pale ? Theme.hue("text") : Theme.base, root.pale ? 0.5 : 0.62)
			path: "M 0 7.5 L 10 0 L 13 2.2 L 13 0.5 L 15.4 0.5 L 15.4 4 L 20 7.5 L 18 7.5 L 18 17 L 2 17 L 2 7.5 Z M 27 17 L 33 -1 L 39 17 Z M 36 17.5 L 41 4 L 46 17.5 Z"
		}
		Rectangle {
			x: 7.5; y: 9; width: 5; height: 5; radius: 0.8
			color: Theme.mix(root.near, Theme.hue("yellow"), 0.15 + 0.85 * (1 - lit.value))
		}
	}

	// Fog in bands. Rain and snow in three layers, the third only when there is a lot.
	readonly property color haze: pale ? Theme.surface : Theme.mix(high, Theme.hue("text"), 0.42)
	Repeater {
		model: [[0.42, 96, 0.5], [0.5, 74, 0.46], [0.34, 124, 0.6], [0.6, 110, 0.38]]
		Rectangle {
			required property var modelData
			required property int index
			x: root.width * modelData[0] + (1 - mist.value) * (index % 2 ? 80 : -80); y: root.height * modelData[1] / 178
			width: root.width * modelData[2]; height: 16; radius: 8
			visible: mist.value > 0.004; opacity: Math.min(1, mist.value)
			gradient: Gradient {
				orientation: Gradient.Horizontal
				GradientStop { position: 0; color: Theme.alpha(root.haze, 0) }
				GradientStop { position: 0.5; color: Theme.alpha(root.haze, root.pale ? 0.85 : 0.5) }
				GradientStop { position: 1; color: Theme.alpha(root.haze, 0) }
			}
		}
	}
	readonly property real slant: Math.min(9, 1.5 + Math.round(wind / 8) * 1.3)
	Repeater {
		model: 3
		Drawn {
			required property int index
			// Fewer drops on the left, behind the text.
			colour: Theme.mix(Theme.hue("sapphire"), Theme.hue("text"), root.pale ? 0.1 : 0.3)
			readonly property real much: Math.max(0, Math.min(1, wet.value * 3 - index))
			opacity: much * (root.pale ? 0.5 : 0.55)
			transform: Translate { y: -(1 - much) * 40; x: (1 - much) * root.slant * 2.6 }
			path: root.width > 0 ? root.strewn(26, 7 + index * 40).filter(p => p[0] > 0.44 || p[2] > 0.88).map(p => {
				const x = p[0] * root.width, y = 40 + p[1] * (root.height - 62), l = 9 + p[2] * 6, d = root.slant * l / 14;
				return `M ${x.toFixed(1)} ${y.toFixed(1)} l 1.5 0 l ${(-d).toFixed(1)} ${l.toFixed(1)} l -1.5 0 Z `;
			}).join("") : ""
		}
	}
	Repeater {
		model: 3
		Drawn {
			required property int index
			colour: root.pale ? Theme.surface : Theme.hue("text")
			readonly property real much: Math.max(0, Math.min(1, white.value * 3 - index))
			opacity: much * (root.pale ? 1 : 0.8)
			transform: Translate { y: -(1 - much) * 26; x: (1 - much) * 12 }
			path: root.width > 0
				? root.strewn(30, 11 + index * 40).filter(p => p[0] > 0.44 || p[2] > 0.88).map(
					p => root.dot(p[0] * root.width, 34 + p[1] * (root.height - 40), 1.2 + p[2] * 1.4)
				).join("")
				: ""
		}
	}
	Rectangle {
		anchors.fill: parent; radius: root.radius
		color: "transparent"
		border { width: 1; color: Theme.alpha(Theme.text, root.pale ? 0.07 : 0.06) }
	}
}
