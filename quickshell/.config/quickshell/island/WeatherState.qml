pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick
import "sky.mjs" as Sky

// The weather at the chosen places. The last answer for each is saved on disk, so it is
// there from the first frame and without a network. A new one is fetched when something
// shows the weather and the last answer is old: there is no timer, and without a chosen
// place nothing is sent.
//
//   WeatherState.weather   the answer for the chosen place, as "watari weather" gives it, or null
//   WeatherState.now       the weather this hour: symbol, words, temperature, wind …, or null
//   WeatherState.refresh() fetch it again if it is older than half an hour
Singleton {
	id: root
	// None without the widget: then nothing is fetched, and nobody else shows it either.
	readonly property var place: Without.out("widget-weather") ? null : Memory.data.weather ?? null
	// The chosen one is always among them, or keep() would throw its answer away.
	readonly property var places: {
		const list = Memory.data.places ?? [];
		return !place || list.some(p => Sky.key(p) === Sky.key(place)) ? list : [place, ...list];
	}
	readonly property var answer: kept[Sky.key(place)] ?? null
	readonly property var weather: answer?.weather ?? null
	readonly property var now: Sky.present(weather, beat)
	readonly property real wind: Number(weather?.wind ?? 0)
	// Until it is chosen, as the region has it.
	readonly property bool fahrenheit: Memory.data.fahrenheit ?? (Qt.locale().measurementSystem === Locale.ImperialUSSystem)
	// Where °F is read the wind is in mph and rain in inches; in Britain only the wind.
	readonly property bool miles: fahrenheit || Qt.locale().measurementSystem === Locale.ImperialUKSystem
	readonly property string pace: miles ? "mph" : "km/h"
	function speed(kmh: real): int { return Math.round(miles ? kmh / 1.609344 : kmh); }
	function fallen(mm: real): string { return fahrenheit ? (mm / 25.4).toFixed(2) + " in" : mm.toFixed(1) + " mm"; }
	function degrees(t: real): string { return String(Math.round(fahrenheit ? t * 1.8 + 32 : t)).replace("-", "−") + "°"; }

	// The last answer for each place, by its coordinates: { got: when it came, weather }.
	property var kept: ({})
	readonly property double got: answer?.got ?? 0
	readonly property bool old: !!answer && beat - got > 2 * 3600000
	readonly property bool busy: job.running
	property bool failed: false
	// Why, in Watari's words.
	property string why: ""
	property double tried: 0
	// The time that "now" is for.
	property double beat: Date.now()
	SystemClock { precision: SystemClock.Hours; enabled: Agenda.steady; onDateChanged: root.beat = Date.now() }

	function refresh() { ask(1800000); }
	// Fetches if the answer is older than `within` ms. After a failure it waits five minutes; 0 always fetches.
	function ask(within: real) {
		beat = Date.now();
		if (!place || job.running || beat - got < within) return;
		if (within > 0 && failed && beat - tried < 300000) return;
		tried = beat;
		job.where = Sky.key(place);
		job.command = ["watari", "weather", String(place.lat), String(place.lon)];
		job.running = true;
	}
	// For the widget: choose, add, remove and step through the places.
	function choose(p: var) {
		if (!p) return;
		if (!places.some(x => Sky.key(x) === Sky.key(p))) Memory.put("places", [...places, p].slice(-9));
		else if (Memory.data.places?.length !== places.length) Memory.put("places", places);
		failed = false;
		Memory.put("weather", p);
		ask(1800000);
	}
	function step(by: int) {
		const i = places.findIndex(p => Sky.key(p) === Sky.key(place));
		if (places.length > 1) choose(places[(i + by + places.length) % places.length]);
	}
	function remove(p: var) {
		const rest = places.filter(x => Sky.key(x) !== Sky.key(p)), was = Sky.key(p) === Sky.key(place);
		Memory.put("places", rest);
		if (was) { failed = false; Memory.put("weather", rest[0] ?? null); }
		keep(Object.assign({}, kept));
		if (was) ask(1800000);
	}
	function keep(all: var) {
		const known = places.map(Sky.key);
		for (const k in all) if (!known.includes(k)) delete all[k];
		kept = all;
		file.setText(JSON.stringify(all));
	}
	Process {
		id: job
		property string where: ""
		stdout: StdioCollector { id: reply; waitForEnd: true }
		stderr: StdioCollector { id: wrong; waitForEnd: true }
		onExited: code => {
			let w = null;
			if (code === 0) try { w = JSON.parse(reply.text); } catch (e) {}
			// A failure for another place does not count for this one.
			root.failed = !w && where === Sky.key(root.place);
			if (root.failed) root.why = root.reason(wrong.text);
			if (w) root.keep(Object.assign({}, root.kept, { [where]: { got: Date.now(), weather: w } }));
			root.beat = Date.now();
			// Another place was chosen in the meantime.
			if (where !== Sky.key(root.place)) root.ask(1800000);
		}
	}
	FileView {
		id: file
		path: Memory.state + "/weather.json"
		blockLoading: true
		printErrors: false
		atomicWrites: true
		// It holds where your places are, so only you may read it.
		onSaved: Quickshell.execDetached(["chmod", "600", path])
		Component.onCompleted: try { root.kept = JSON.parse(text()) ?? {}; } catch (e) {}
	}

	// Search for places by name. "found" is null until a search has answered.
	property var found: null
	property bool lost: false
	property string lostBy: ""
	function reason(said: string): string { return said.trim().split("\n")[0].replace(/^watari: /, "") || "The weather could not be read."; }
	readonly property bool finding: search.running
	function find(name: string) {
		if (search.running) return;
		found = null; lost = false;
		search.command = ["watari", "weather", "find", name];
		search.running = true;
	}
	function forget() { found = null; lost = false; }
	Process {
		id: search
		stdout: StdioCollector { id: list; waitForEnd: true }
		stderr: StdioCollector { id: wrongly; waitForEnd: true }
		onExited: code => {
			root.lostBy = root.reason(wrongly.text);
			root.lost = code !== 0;
			if (code === 0) try { root.found = JSON.parse(list.text).places; } catch (e) { root.lost = true; }
		}
	}
}
