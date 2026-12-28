import QtQuick
import qs
import qs.parts
import qs.seseragi

// What polkit wants a password for, and the field to type it in. A wrong password shakes the field
// and clears it.
Item {
	id: root
	readonly property Item wants: field.input
	readonly property Item chosen: null
	readonly property var flow: Guard.flow
	property string said: ""
	// The question, kept while the panel closes. A new question never shows the last one's text.
	readonly property string asks: flow?.message ?? ""
	property string asked: ""
	function hear() { if (flow) asked = asks; }
	// Sent, and not answered yet: a wrong password takes a moment or two.
	property bool sent: false
	onFlowChanged: {
		sent = false;
		// The error and a half-typed password belong to the last question.
		if (flow) { said = ""; field.text = ""; }
		hear();
	}
	onAsksChanged: hear()
	Component.onCompleted: hear()
	readonly property real side: Theme.room.edge + 6
	implicitWidth: 560
	implicitHeight: 200

	Connections {
		target: root.flow
		// It may want a second word, such as a code.
		function onIsResponseRequiredChanged() { if (root.flow?.isResponseRequired) root.sent = false; }
		// Any message after that is new, such as to touch a key or that the account is locked for a while.
		function onSupplementaryMessageChanged() { if (root.flow?.supplementaryMessage) root.sent = false; }
		function onAuthenticationFailed() {
			root.sent = false;
			root.said = "That was not it. Once more";
			field.text = "";
			shake.push(2600);
		}
	}
	Spring { id: shake; to: 0; feel: [0.6, 0.53] }

	Item {
		y: 18; width: root.width; height: 68
		Rectangle {
			x: root.side; anchors.verticalCenter: parent.verticalCenter; width: 48; height: 48
			radius: 24
			color: Theme.alpha(Theme.accent, 0.14)
			Symbol { anchors.centerIn: parent; size: 26; text: "shield_lock"; color: Theme.mark }
		}
		Column {
			x: root.side + 64; anchors.verticalCenter: parent.verticalCenter; width: root.width - x - root.side
			Title {
				width: parent.width; wrapMode: Text.Wrap; maximumLineCount: 2
				text: root.asked || "A program wants administrator rights"
			}
			// Opens its own room, and keeps its text while it closes.
			Item {
				id: more
				readonly property string now: root.said || (root.sent ? "One moment…" : root.flow?.supplementaryMessage) || ""
				readonly property bool bad: root.said !== "" || !root.sent && (root.flow?.supplementaryIsError ?? false)
				property string last: ""
				property bool red: false
				function keep() { if (now) { last = now; red = bad; } }
				onNowChanged: keep()
				onBadChanged: keep()
				Component.onCompleted: keep()
				Spring { id: comes; to: more.now ? 1 : 0; feel: Water.calm; epsilon: 0.004 }
				width: parent.width; height: (line.implicitHeight + 3) * comes.value
				visible: comes.value > 0; opacity: Math.max(0, 2 * comes.value - 1)
				Label { id: line; y: 3; width: parent.width; text: more.last; color: more.red ? Theme.red : Theme.soft }
			}
		}
	}
	Field {
		id: field
		x: root.side + shake.value; y: 98; width: root.width - 2 * root.side; height: 44
		symbol: "key"
		secret: !root.flow?.responseVisible
		wrong: root.said !== ""
		hint: (root.flow?.inputPrompt || "Password").replace(/:\s*$/, "")
		onDone: root.allow()
		onLeave: Desk.close()
		Connections { target: field.input; function onTextEdited() { root.said = ""; } }
	}
	function allow() {
		if (field.text && root.flow?.isResponseRequired) { said = ""; sent = true; root.flow.submit(field.text); field.text = ""; }
	}
	Hints {
		anchors.horizontalCenter: parent.horizontalCenter; y: root.height - 20 - Theme.room.edge
		keys: [["Enter", "Allow it", root.allow], ["Esc", "Say no", () => Desk.close()]]
	}
}
