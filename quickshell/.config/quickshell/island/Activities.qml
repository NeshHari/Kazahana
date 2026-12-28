pragma Singleton

import Quickshell
import Quickshell.Io
import Quickshell.Services.Pipewire
import Quickshell.Networking
import QtQuick

// For the bar: the live activities, two of which show as drops beside the island, and the
// state behind the icons on the right.
// The data comes from the other singletons (Music, Day, Session, Recorder, Agenda and so on),
// and a press on a drop is passed on to them.
Singleton {
	id: root

	// Most important first; no more than two are shown.
	readonly property var going: [
		recording ? "recording" : "",
		// Not while its notice is on show, which has Stop on it.
		timer?.over && Notices.current?.appName !== "Clock" ? "timer" : "",
		low ? "low" : "",
		event && minutes <= 5 ? "event" : "",
		listening ? "mic" : "",
		plugged ? "charging" : "",
		timer && !timer.over && (!timer.still || timer.id === held) ? "timer" : "",
		session.on ? "session" : "",
		event && minutes > 5 ? "event" : "",
		music ? "music" : "",
		timer?.still && timer.id !== held ? "timer" : ""
	// What leads to a widget that is left out goes with it, but not what warns: a microphone, the battery.
	].filter(n => n && (["recording", "low", "mic", "charging"].includes(n) || Stream.has(opens[n])))
	// A drop keeps its side while it is shown: `first` is after the clock (right of it, or
	// below), `second` before it. A drop that follows a single one takes the same side.
	property string first: ""
	property string second: ""
	// Coming from another desktop, whose island had them on these sides: there they stay. Each is found
	// again at its own time, the timer at once and the music after its player.
	property var before: null
	readonly property string sides: going.slice(0, 2).join(" ")
	// Later, once everything has settled: as one ends and another begins, both may be there
	// for a moment, and the new one would get the wrong side.
	onSidesChanged: Qt.callLater(place)
	Component.onCompleted: { if (Arrival.coming) before = Memory.data.beside ?? null; place(); }
	function place() {
		const want = sides.split(" ").filter(n => n);
		let a = want.includes(first) ? first : "", b = want.includes(second) ? second : "";
		const behind = !first && second !== "";
		for (const w of want) if (w !== a && w !== b) {
			if (!b && before?.second === w) b = w; else if (!a && (b || !behind || before?.first === w)) a = w; else b = w;
		}
		if (a && b) before = null;
		if (a === first && b === second) return;
		first = a; second = b;
		if (a || b) Memory.put("beside", { first: a, second: b });
	}

	readonly property var opens: ({
		recording: "shelf", timer: "clock", low: "monitor", charging: "monitor", event: "calendar", mic: "sound", session: "session",
		music: "music"
	})
	function press(name: string) { if (name === "recording") Recorder.stop(); else if (opens[name]) Desk.open(opens[name]); }
	// The right button: the most common action, without opening the widget.
	function quick(name: string) {
		switch (name) {
		case "music": Music.toggle(); break;
		case "timer": hold(true); hold(false); Day.toggle(held); break;
		case "session": Session.toggle(); break;
		case "mic": Audio.toggleSource(); break;
		case "recording": Desk.open("shelf"); break;
		default: press(name);
		}
	}

	// --- Music. It stays for a while after a pause, so that you can go on from there.
	readonly property bool playing: Music.playing !== null
	readonly property bool music: playing || lingers.running && Music.player !== null
	onPlayingChanged: { if (playing) lingers.stop(); else lingers.restart(); tell(); }
	Timer { id: lingers; interval: 25000 }
	readonly property bool shows: first === "music" || second === "music"
	onShowsChanged: tell()
	// The progress of the song. Updated as often as its liquid (parts/SongWater.qml) gets two pixels
	// further, but at most once a second. While it is fed it goes on by itself, at `pace`.
	property real part: 0
	readonly property real length: Music.player?.lengthSupported ? Music.player.length : 0
	// How much of it goes by in a second.
	readonly property real pace: playing && length > 0 ? (Music.player.rate || 1) / length : 0
	function tell() { part = length > 0 ? Math.max(0, Math.min(1, Music.player.position / length)) : 0; }
	Timer {
		interval: Math.max(1000, root.length / 74 * 1000)
		repeat: true
		running: root.shows && root.playing && root.length > 0 && !Idle.dark && !Idle.locked
		onTriggered: root.tell()
	}
	Connections { target: Music.player; function onPositionChanged() { root.tell(); } function onTrackTitleChanged() { root.tell(); } }

	// --- Time.
	SystemClock { id: clock; precision: SystemClock.Minutes; enabled: Agenda.steady }
	readonly property date time: trial.time ? new Date(trial.time) : clock.date
	// The timer its drop shows: one that is over, else the one last pointed at, else the one
	// that ends first, else a paused one. { id, left, total, over, still }
	readonly property var timer: {
		const all = Day.timers.filter(t => t.end || t.left < t.total)
			.map(t => {
				const left = Day.leftOf(t);
				return { id: t.id, left, total: t.total, over: left === 0, still: !t.end && left > 0 };
			});
		return all.find(t => t.over) ?? all.find(t => t.id === held) ?? all.find(
			t => t.id === Day.running[0]?.id
		) ?? all.find(t => t.still) ?? null;
	}
	// It runs, and is in its last minute.
	readonly property bool last: timer !== null && !timer.over && !timer.still && timer.left <= 60
	// The pointer on the drop keeps it on that timer, and for a while after, so that pausing
	// and starting act on the same one even if another ends sooner.
	property double held: 0
	function hold(on: bool) { if (on) { held = timer?.id ?? 0; holds.stop(); } else holds.restart(); }
	Timer { id: holds; interval: 20000; onTriggered: root.held = 0 }
	readonly property var session: trial.session ?? Session
	readonly property bool recording: trial.recording ?? Recorder.on
	property double now: Date.now()
	onRecordingChanged: now = Date.now()
	readonly property string recorded: {
		const s = Math.max(0, Math.floor((now - (trial.since ?? Recorder.since)) / 1000));
		return Day.format(s);
	}
	Timer { interval: 1000; repeat: true; running: root.recording && !Idle.dark; onTriggered: root.now = Date.now() }

	// From half an hour before an event until five minutes after its start.
	readonly property var coming: trial.event ?? Agenda.next
	readonly property real minutes: { clock.minutes; return coming ? Math.ceil((coming.start - Date.now()) / 60000) : 1e9; }
	readonly property var event: coming && !coming.allDay && minutes <= 30 && minutes > -5 ? coming : null

	// --- A program is listening to a microphone. One linked to what a speaker plays, as
	// visualisers are, does not count.
	readonly property bool listening: trial.mic ?? Pipewire.linkGroups.values.some(
		l => l.source && !l.source.isStream && !l.source.isSink && l.source.audio && l.target?.isStream
	)

	// --- Battery.
	readonly property var battery: trial.battery ?? Charge.now
	readonly property bool charging: battery.there && battery.charging
	readonly property bool low: battery.there && !battery.charging && battery.part <= 0.15
	readonly property bool plugged: charging && plug.running
	property bool ready: false
	Timer { running: true; interval: 3000; onTriggered: root.ready = true }
	onChargingChanged: if (charging && ready) plug.restart(); else plug.stop()
	Timer { id: plug; interval: 7000 }

	// --- The icons.
	readonly property string link: {
		if (trial.link !== undefined) return trial.link;
		const all = Networking.devices.values, up = all.filter(d => d.connected);
		return up.some(d => d.type === DeviceType.Wired) ? "lan" : up.length ? "wifi"
			: Radio.other ? Radio.other.wifi ? "wifi" : "lan" : all.length ? "wifi_off" : "";
	}
	readonly property bool bluetooth: trial.bluetooth ?? Radio.blueUsed
	// The keyboard layout in use ("de"), where there are several.
	readonly property string keyboard: trial.keyboard ?? Desk.keyboard ?? ""
	readonly property bool awake: trial.awake ?? Idle.awake
	readonly property bool silenced: trial.silenced ?? Audio.silenced
	readonly property real volume: trial.volume ?? Audio.volume
	readonly property bool muted: trial.muted ?? Audio.muted
	readonly property bool sound: trial.volume !== undefined || Audio.ready

	readonly property var weather: trial.weather ?? WeatherState.weather
	readonly property string degrees: weather?.temperature === undefined ? "" : WeatherState.degrees(weather.temperature)
	readonly property string sky: {
		const code = weather?.code ?? 0, night = weather?.night ?? false;
		if (code === 0) return night ? "bedtime" : "sunny";
		if (code < 3) return night ? "partly_cloudy_night" : "partly_cloudy_day";
		if (code === 3) return "cloud";
		if (code <= 48) return "foggy";
		if (code >= 95) return "thunderstorm";
		if ([56, 57, 66, 67].includes(code) || code >= 71 && code <= 77 || code === 85 || code === 86) return "ac_unit";
		return "rainy";
	}
	// refresh() fetches at most every half hour. Not while the screen is dark or locked.
	readonly property int minute: clock.minutes
	onMinuteChanged: if (!Idle.dark && !Idle.locked) { WeatherState.refresh(); Radio.seekWay(); }

	// --- For tests/check/w-bar: qs ipc -c island call activities state. With ISLAND_TRIAL=1
	// a check can pretend that there is a battery or a recording.
	property var trial: ({})
	property var bar: null
	IpcHandler {
		target: "activities"
		function state(): string {
			return JSON.stringify(
				Object.assign({ first: root.first, second: root.second, going: root.going, timer: root.timer, link: root.link }, root.bar?.said() ?? {})
			);
		}
		function keys(): string { return JSON.stringify(root.bar?.keys() ?? {}); }
		function frames(): int { return root.bar?.counted.frames ?? 0; }
		function set(values: string): void { if (Quickshell.env("ISLAND_TRIAL") === "1") root.trial = JSON.parse(values); }
	}
}
