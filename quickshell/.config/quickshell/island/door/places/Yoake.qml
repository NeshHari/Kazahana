import QtQuick
import qs.seseragi
import "ukiyo.mjs" as Ukiyo

// Mountains and a lake at dawn. A bare branch comes in from the right, and the bird sits just below
// the moon or sun, never in front of it. Buds open as letters are typed.
Place {
	id: root
	readonly property var plan: Ukiyo.yoake(Math.max(1, width), Math.max(1, height), wall?.drawn ?? true)
	big: plan.size / size
	function roost(t: real): var { return branch.roost(t); }

	// A colour by night and by day, in the first set of colours (Ukiyo) and in the second (Gruvbox).
	function dye(night: color, day: color, night1: color, day1: color): color { return dress ? (root.day ? day1 : night1) : root.day ? day : night; }

	function box(r: var): rect { return Qt.rect(r.x, r.y, r.width, r.height); }
	timeRoom: box(plan.timeRoom)
	fieldRoom: box(plan.fieldRoom)
	edgeRoom: box(plan.edgeRoom)
	// All colours of the picture: the moon's or the nearest ridge's on the sky, the moon's or the paper's on the lake.
	ink: day ? "#38333f" : "#f2e8cf"
	groundInk: !day ? "#f2e8cf" : plan.wet ? (dress ? "#ffffff" : "#fdf8ef") : "#38333f"

	light: {
		const o = roost(0), dx = disc.x - o.x, dy = disc.y - o.y + 70 * size * big, l = Math.hypot(dx, dy) || 1;
		return {
			from: Qt.point(dx / l, dy / l), strength: 1, key: dye("#fff8e6", "#ffeedb", "#fff6d8", "#fff2cf"),
			fill: dye("#9cbbdc", "#d5c2cb", "#aebd9c", "#cdd0a8"), rim: dye("#fff6da", "#ff8a4e", "#ffeeb8", "#f58a3c"),
			shadow: dye("#99050814", "#991a121f", "#99080a08", "#99181c12")
		};
	}

	function answer(way: int) { branch.answer(way); }
	function refuse(hard: real) { branch.refuse(hard); }
	function land(push: real) { branch.land(push); }
	// The disc brightens as the bird flies to it. The desktop's wallpaper takes over from there.
	function leave() { branch.leave(); if (!Water.reduced && !(wall?.live?.frozen ?? true)) wall.springs.wake.push(5); }
	function come() { branch.come(); }
	springs: Object.assign({ calm: calm }, branch.springs)
	// While somebody is there, the lake is a little darker behind the field.
	Spring { id: calm; to: root.mood === "asleep" || root.mood === "open" ? 0 : 1; feel: [1.2, 0]; epsilon: 0.004 }
	function state(): var { return { felt: branch.felt.state() }; }
	function take(s: var) { if (s.felt) branch.felt.take(s.felt); }

	back: Item {
		anchors.fill: parent
		ShaderEffect {
			readonly property real dark: calm.value * (root.plan.tall ? 0.62 : root.day ? 0.40 : 0.25)
			readonly property real begins: Math.max(0.20, (root.plan.fieldRoom.y - y) / Math.max(1, height))
			readonly property real ends: root.plan.tall ? 1 : 0.70
			readonly property color tone: root.dye("#050c15", "#38333f", "#0b0f0f", "#263c39")
			readonly property size area: Qt.size(width * (Screen.devicePixelRatio || 1), height * (Screen.devicePixelRatio || 1))
			visible: root.plan.wet && calm.value > 0
			y: root.plan.shore
			width: root.plan.tall ? root.width : root.plan.fieldRoom.x + root.plan.fieldRoom.width * 1.3
			height: root.height - y
			vertexShader: Qt.resolvedUrl("../../seseragi/shaders/plain.vert.qsb")
			fragmentShader: Qt.resolvedUrl("../shaders/bokashi.frag.qsb")
		}
		Branch {
			id: branch
			anchors.fill: parent
			place: root; plan: root.plan; buds: Ukiyo.BUDS
			ink: root.dye("#050c16", "#2e2934", "#0d0f0e", "#33291f")
			wash: root.dye("#0e283f", "#645d6a", "#38301f", "#75624a")
			glow: root.dye("#f2e8cf", "#ec6b54", "#f2e5bc", "#dd6c35")
			petal: Water.mix(root.accent, root.dye("#f7f0de", "#fff6ea", "#f7edcb", "#fffbe6"), root.day ? 0.42 : 0.55)
			deep: Water.mix(petal, root.dye("#8f86a4", "#c23a22", "#b0604c", "#b8402c"), root.day ? 0.55 : 0.50)
			heart: root.dye("#ecd386", "#fbeecd", "#d8a657", "#fbf1c7")
		}
	}
}
