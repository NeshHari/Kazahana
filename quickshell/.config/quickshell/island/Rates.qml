pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// What sums.mjs needs from outside: the European Central Bank's rates, which
// "watari rates" fetches at most once a day and keeps with their date, and the
// offsets of time zones from UTC, which this machine knows. Both are only looked up
// when a line needs them.
Singleton {
	id: root
	property var rates: null
	property string date: ""
	property double asked: 0
	readonly property bool busy: job.running
	property bool failed: false
	property double tried: 0
	readonly property var context: ({ rates: rates, date: date, mine: Money.code, zones: zones, here: -new Date().getTimezoneOffset(),
		comma: Qt.locale().decimalPoint === "," })

	function read(text: string): bool {
		try {
			const said = JSON.parse(text);
			if (!said.rates) return false;
			rates = said.rates; date = said.date; asked = said.asked;
			return true;
		} catch (e) { return false; }
	}
	// For a line with a currency in it. The kept rates are used until new ones come.
	function need() {
		const now = Date.now();
		if (job.running || (now >= asked && now - asked < 86400000) || (failed && now - tried < 60000)) return;
		tried = now;
		job.running = true;
	}
	// Asked for by hand: this does not wait out the minute after a failure.
	function again() { failed = false; need(); }
	Process {
		id: job
		command: ["watari", "rates"]
		stdout: StdioCollector { id: reply; waitForEnd: true }
		onExited: code => root.failed = code !== 0 || !root.read(reply.text)
	}
	FileView {
		path: Memory.state + "/watari/rates.json"
		blockLoading: true
		printErrors: false
		Component.onCompleted: root.read(text())
	}

	// Minutes from UTC by zone, null for a zone this machine does not know.
	property var zones: ({})
	function needZone(zone: string) {
		if (look.running || zones[zone] !== undefined) return;
		look.zone = zone;
		look.command = ["sh", "-c", '[ -e "${TZDIR:-/usr/share/zoneinfo}/$1" ] && TZ=":$1" date +%z', "sh", zone];
		look.running = true;
	}
	Process {
		id: look
		property string zone: ""
		stdout: StdioCollector { id: said; waitForEnd: true }
		onExited: code => {
			const m = /^([+-])(\d\d)(\d\d)/.exec(said.text);
			root.zones = Object.assign({}, root.zones, { [zone]: m ? (m[1] === "-" ? -1 : 1) * (Number(m[2]) * 60 + Number(m[3])) : null });
		}
	}
}
