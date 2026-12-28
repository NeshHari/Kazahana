import QtQuick
import qs
import qs.seseragi.effects

// A line to write in. Enter emits done(), Escape leave(); `hint` shows while it is empty.
// (Not `left`: every Item has that already, as an anchor line.)
//   Field { hint: "A town"; symbol: "search"; onDone: look(text); onLeave: root.forceActiveFocus() }
Rectangle {
	id: root
	property alias text: input.text
	property alias input: input
	property string hint: ""
	property string symbol: ""
	property bool secret: false
	property bool wrong: false
	signal done()
	signal leave()
	implicitHeight: 40
	height: implicitHeight
	radius: Theme.round.inner
	color: Theme.surface
	border {
		width: wrong && input.activeFocus ? 1.5 : 1
		color: wrong ? Theme.red : Theme.alpha(Theme.text, input.activeFocus ? 0 : near.hovered ? 0.22 : 0.07)
	}
	Rim { visible: input.activeFocus && !root.wrong; anchors.fill: parent; radius: root.radius; color: Theme.accent; end: Theme.companion }
	// The whole field takes the click, not only the text in it.
	MouseArea {
		anchors.fill: parent
		cursorShape: Qt.IBeamCursor
		onPressed: e => { input.forceActiveFocus(); input.cursorPosition = e.x < input.x ? 0 : input.length; }
	}
	HoverHandler { id: near; cursorShape: Qt.IBeamCursor }
	Symbol { x: 12; height: parent.height; visible: root.symbol !== ""; text: root.symbol; color: Theme.soft }
	Label {
		x: input.x + 3; height: parent.height; width: input.width - 3
		visible: !input.text && !input.preeditText
		text: root.hint
		color: Theme.faint
		font.pixelSize: Theme.type.lead
	}
	TextInput {
		id: input
		Accessible.role: Accessible.EditableText
		Accessible.name: root.hint
		Accessible.passwordEdit: root.secret
		x: root.symbol ? 40 : 14; width: parent.width - x - 12; height: parent.height
		verticalAlignment: TextInput.AlignVCenter; clip: true; maximumLength: 400
		color: Theme.text; selectionColor: Theme.accent; selectedTextColor: Theme.overAccent
		font {
			family: Theme.font
			pixelSize: Theme.type.lead
			weight: Theme.fontWeight
			variableAxes: Theme.fontAxes
			letterSpacing: Theme.fontSpacing
		}
		echoMode: root.secret ? TextInput.Password : TextInput.Normal
		Keys.onReturnPressed: e => { if (!e.isAutoRepeat) root.done(); }
		Keys.onEnterPressed: e => { if (!e.isAutoRepeat) root.done(); }
		Keys.onEscapePressed: root.leave()
	}
}
