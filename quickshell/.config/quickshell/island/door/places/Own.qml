import QtQuick
import qs.seseragi
import "ukiyo.mjs" as Ukiyo

// Any other picture: the bare branch of Yoake in front of it, and behind the text a veil that makes
// the picture dark or light enough to read on. Buds open as letters are typed.
Place {
	id: root
	readonly property var plan: Ukiyo.yoake(Math.max(1, width), Math.max(1, height), false)
	big: plan.size / size
	function roost(t: real): var { return branch.roost(t); }

	function box(r: var): rect { return Qt.rect(r.x, r.y, r.width, r.height); }
	timeRoom: box(plan.timeRoom)
	fieldRoom: box(plan.fieldRoom)
	edgeRoom: box(plan.edgeRoom)
	ink: day ? "#2b2830" : "#f4ecdc"

	light: {
		const o = roost(0), dx = disc.x - o.x, dy = disc.y - o.y + 70 * size * big, l = Math.hypot(dx, dy) || 1;
		return {
			from: Qt.point(dx / l, dy / l), strength: 1, key: "#fff8ee", fill: day ? "#e0dde6" : "#b4bcd8", rim: "#fff0d8",
			shadow: day ? "#991a121f" : "#99050814"
		};
	}

	function answer(way: int) { branch.answer(way); }
	function refuse(hard: real) { branch.refuse(hard); }
	function land(push: real) { branch.land(push); }
	function leave() { branch.leave(); }
	function come() { branch.come(); }
	springs: branch.springs
	function state(): var { return { felt: branch.felt.state() }; }
	function take(s: var) { if (s.felt) branch.felt.take(s.felt); }

	// The veil samples the wallpaper, so that has to be a layer.
	Binding { target: root.wall; property: "whole"; value: true; when: root.wall !== null }
	ShaderEffect {
		anchors.fill: parent
		visible: root.wall?.ready ?? false
		readonly property var source: root.wall?.picture ?? null
		readonly property real day: root.day ? 1 : 0
		// Gives the text a contrast of 5 to 1.
		readonly property real limit: root.day ? 0.31 : 0.13
		readonly property real soft: root.unit * 0.3
		readonly property vector2d area: Qt.vector2d(width, height)
		function room(r: rect): vector4d { return Qt.vector4d(r.x, r.y, r.width, r.height); }
		readonly property vector4d one: room(root.timeRoom)
		readonly property vector4d two: room(root.fieldRoom)
		readonly property vector4d three: room(root.edgeRoom)
		readonly property color paper: "#fbf6ec"
		vertexShader: Qt.resolvedUrl("../../seseragi/shaders/plain.vert.qsb")
		fragmentShader: Qt.resolvedUrl("../shaders/veil.frag.qsb")
	}

	back: Branch {
		id: branch
		anchors.fill: parent
		place: root; plan: root.plan; buds: Ukiyo.BUDS
		ink: root.day ? "#2e2934" : "#0b0d16"
		wash: root.day ? "#645d6a" : "#2a3040"
		glow: root.day ? "#ec6b54" : "#f2e8cf"
		petal: Water.mix(root.accent, root.day ? "#fff6ea" : "#f7f0de", root.day ? 0.42 : 0.55)
		deep: Water.mix(petal, root.day ? "#c23a22" : "#8f86a4", root.day ? 0.55 : 0.50)
		heart: root.day ? "#fbeecd" : "#ecd386"
	}
}
