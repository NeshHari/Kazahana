import QtQuick
import qs
import "said.mjs" as Said

// A text of at most `lines` lines, cut after a whole word. "name" is set like a Title, in
// "size" if that is not a card's, "marked" knows <b>, <i> and <u>.
//   Words { width: 300; full: notice.body; lines: 2; marked: true }
Text {
	id: root
	property string full: ""
	property int lines: 2
	property bool marked: false
	property bool name: false
	property int size: name ? Theme.type.head : Theme.type.body
	// It was cut.
	property bool more: false
	color: Theme.text
	font {
		family: name ? Theme.display : Theme.font
		pixelSize: name ? Math.round(size * Theme.grow) : size
		weight: name ? Theme.displayWeight : Theme.fontWeight
		variableAxes: name ? Theme.axes : Theme.fontAxes
		features: name ? ({}) : Theme.features
		letterSpacing: name ? size * Theme.displaySpacing : Theme.fontSpacing
	}
	wrapMode: Text.Wrap
	textFormat: marked ? Text.StyledText : Text.PlainText
	lineHeight: name ? 1 : 1.12

	// The display face of some themes hangs its "…" halfway up, as Japanese does.
	readonly property string dots: name ? "..." : "…"
	function fit() {
		if (width <= 0) return;
		maximumLineCount = lines;
		text = full; more = truncated;
		if (!truncated) return;
		const p = Said.places(full, marked);
		let low = 0, high = p.ends.length;
		while (low < high) {
			const mid = Math.ceil((low + high) / 2);
			text = Said.cut(p, mid, marked, dots);
			if (truncated) high = mid - 1; else low = mid;
		}
		// A single word that does not fit, mostly an address: cut it anywhere.
		if (!low) {
			const word = Said.signs(Said.plain(full));
			high = word.length;
			while (low < high) {
				const mid = Math.ceil((low + high) / 2);
				text = word.slice(0, mid).join("") + dots;
				if (truncated) high = mid - 1;
				else low = mid;
			}
			text = word.slice(0, low).join("") + dots;
		} else text = Said.cut(p, low, marked, dots);
	}
	onFullChanged: fit()
	onLinesChanged: fit()
	onWidthChanged: fit()
	onFontChanged: fit()
	Component.onCompleted: fit()
}
