import QtQuick
import qs
import qs.parts
import qs.seseragi
import qs.seseragi.effects
import "../shelf.mjs" as Said

// Asks what to record: the screen, the focused window or a part, each shown on a small
// screen with the windows where they really are, and with which sound. The last choice is
// preselected.
Item {
	id: root
	readonly property int at: Recorder.kinds.indexOf(Recorder.kind)
	function step(by: int) { Recorder.choose(Recorder.kinds[(at + by + 3) % 3]); }
	function sound(by: int) { Recorder.hear(Recorder.sounds[(Recorder.sounds.indexOf(Recorder.sound) + by + 3) % 3]); }
	readonly property var mine: Desk.here
	readonly property var wins: (Desk.ws[mine?.ws]?.wins ?? []).map(
		w => ({ part: Said.within(w, mine), focus: w.focus ?? false })
	).filter(w => w.part)
	readonly property var used: Desk.ws[mine?.ws]?.wins.find(w => w.focus) ?? null
	readonly property var ways: [
		{ kind: "screen", title: "The whole screen", about: mine ? mine.w + " × " + mine.h : "" },
		{ kind: "window", title: "The window", about: Recorder.window ? used?.title || "The one in use" : "No window here" },
		{ kind: "part", title: "A part", about: "Choose it on the screen" }
	]

	Title { height: 34; text: "What do you want to record?"; size: Theme.type.title }
	Honey { id: wayNear; anchors.fill: parent }
	Honey { id: wayLit; anchors.fill: parent }
	Row {
		y: 48; spacing: 12
		Repeater {
			model: root.ways
			Press {
				id: way
				aloud: modelData.title
				required property var modelData
				required property int index
				readonly property bool chosen: root.at === index
				readonly property color lead: chosen ? Theme.accent : Theme.text
				readonly property bool can: modelData.kind !== "window" || Recorder.window !== null
				width: (root.width - 24) / 3; height: 226; radius: Theme.round.card
				honey: wayNear; rest: Theme.raised; lit: chosen ? "transparent" : Theme.surface
				Lies {
					of: wayLit
					radius: way.radius
					on: way.chosen
					colour: Theme.mix(Theme.raised, Theme.accent, Theme.tint)
					name: way.modelData.kind
				}
				onPressed: { if (chosen) Recorder.begin(); else Recorder.choose(modelData.kind); }
				border { width: 1; color: Theme.alpha(Theme.text, chosen ? 0 : 0.06) }
				Rim { visible: way.chosen; anchors.fill: parent; radius: way.radius; thick: 2; color: Theme.accent; end: Theme.companion }

				// The small screen.
				Item {
					id: small
					readonly property real by: Math.min((way.width - 32) / (root.mine?.w ?? 1920), 126 / (root.mine?.h ?? 1080))
					width: (root.mine?.w ?? 1920) * by; height: (root.mine?.h ?? 1080) * by
					x: (way.width - width) / 2; y: 16 + (126 - height) / 2
					opacity: way.can ? 1 : 0.4
					Rectangle {
						anchors.fill: parent; radius: 7
						color: way.modelData.kind === "screen" ? Theme.alpha(way.lead, 0.24) : Theme.surface
						border {
							width: way.modelData.kind === "screen" ? 2 : 1
							color: way.modelData.kind === "screen" ? Theme.alpha(way.lead, way.chosen ? 1 : 0.5) : Theme.line
						}
					}
					Repeater {
						model: root.wins
						Rectangle {
							required property var modelData
							readonly property bool it: way.modelData.kind === "window" && modelData.focus
							x: (modelData.part.x - (root.mine?.x ?? 0)) * small.by + 2; y: (modelData.part.y - (root.mine?.y ?? 0)) * small.by + 2
							width: Math.max(4, modelData.part.w * small.by - 4)
							height: Math.max(4, modelData.part.h * small.by - 4); radius: 4
							color: it ? Theme.alpha(way.lead, 0.24) : Theme.alpha(Theme.text, 0.09)
							border {
								width: it ? 2 : 1
								color: it ? Theme.alpha(way.lead, way.chosen ? 1 : 0.5) : Theme.alpha(Theme.text, 0.16)
							}
						}
					}
					// The part chosen last time.
					Rectangle {
						visible: way.modelData.kind === "part"
						readonly property var p: {
							const p = Memory.data.recordPart, m = root.mine;
							return p && m && p.x + p.w <= m.w && p.y + p.h <= m.h ? p
								: { x: (m?.w ?? 1920) * 0.2, y: (m?.h ?? 1080) * 0.2, w: (m?.w ?? 1920) * 0.6, h: (m?.h ?? 1080) * 0.6 };
						}
						x: p.x * small.by; y: p.y * small.by; width: p.w * small.by; height: p.h * small.by; radius: 3
						color: Theme.alpha(way.lead, 0.24); border { width: 2; color: Theme.alpha(way.lead, way.chosen ? 1 : 0.5) }
					}
				}
				Title { x: 16; y: 156; height: 24; width: parent.width - 60; text: way.modelData.title }
				Label {
					x: 16; y: 182; width: parent.width - 32
					text: way.modelData.about
					color: Theme.soft
					font.pixelSize: Theme.type.small
				}
			}
		}
	}
	Card {
		y: 288; width: root.width; height: 58; pad: 12
		Honey { id: near; anchors.fill: parent }
		Honey { id: soundLit; anchors.fill: parent }
		Row {
			height: 34; spacing: 8
			Symbol {
				height: 34; width: 26
				text: Recorder.sound === "none" ? "volume_off" : Recorder.sound === "computer" ? "volume_up" : "mic"
				size: 20
				color: Theme.soft
			}
			Label { height: 34; width: 64; text: "Sound"; font.weight: Font.Medium }
			Repeater {
				model: [["none", "None"], ["computer", "What you hear"], ["microphone", "Microphone"]]
				Button {
					required property var modelData
					text: modelData[1]
					honey: near
					choice: soundLit
					chosen: Recorder.sound === modelData[0]
					onPressed: Recorder.hear(modelData[0])
				}
			}
		}
		KeyCap { anchors { right: parent.right; verticalCenter: parent.verticalCenter } text: "S"; ink: Theme.soft }
	}
	Label { y: 366; height: 34; width: root.width - 260; text: "Three, two, one, and it runs. Super+Print stops it."; color: Theme.soft }
	Button { anchors { right: goes.left; rightMargin: 7 } y: 366; text: "Back"; key: "Esc"; onPressed: Recorder.asking = false }
	Button {
		id: goes; anchors.right: parent.right; y: 366
		text: "Record"
		symbol: "fiber_manual_record"
		key: "Enter"
		primary: true
		enabled: root.at !== 1 || Recorder.window !== null
		onPressed: Recorder.begin()
	}
}
