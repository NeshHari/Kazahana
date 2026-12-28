pragma Singleton

import Quickshell
import Quickshell.Io
import Quickshell.Services.Pipewire
import QtQuick
import "names.mjs" as Names

// Sound: the speaker and the microphone in use, the other devices, and every program that
// plays.
Singleton {
	id: root
	// Loads Click, and so its IPC, together with this singleton.
	readonly property var clicks: Click

	readonly property PwNode sink: Pipewire.defaultAudioSink
	readonly property PwNode source: Pipewire.defaultAudioSource
	readonly property bool ready: sink?.ready ?? false
	readonly property real volume: sink?.audio?.volume ?? 0
	readonly property bool muted: sink?.audio?.muted ?? false
	readonly property bool silenced: source?.audio?.muted ?? false
	readonly property string symbol: symbolFor(volume, muted)
	// The speaker and the microphone, as a symbol and in words.
	readonly property string outputSymbol: sink ? deviceSymbol(sink) : "volume_off"
	readonly property string outputName: sink ? deviceName(sink) : ""
	readonly property string inputSymbol: !source || silenced ? "mic_off" : deviceSymbol(source)
	readonly property string inputName: source ? deviceName(source) : ""

	readonly property bool there: Pipewire.ready
	readonly property var sounding: Pipewire.nodes.values.filter(n => n.audio)
	readonly property var outputs: sounding.filter(n => !n.isStream && n.isSink)
	// A source made by a program (Audio/Source/Virtual) has no volume, but may be the one in use.
	readonly property var inputs: Pipewire.nodes.values.filter(n => n === source || n.audio && !n.isStream && !n.isSink)
	readonly property var programs: sounding.filter(n => n.type === PwNodeType.AudioOutStream && n.name !== "suikin")
	// The programs that listen to the microphone in use, without the island's own meter.
	readonly property var listeners: source
		? Pipewire.linkGroups.values.filter(
			l => l.source === source && l.target?.isStream
			&& !/quickshell/i.test([l.target.name, l.target.description, programName(l.target)].join())
		).map(l => l.target)
		: []

	// A volume key was pressed, even at the end of the range.
	signal pressed()

	function symbolFor(v: real, off: bool): string { return off || v < 0.005 ? "volume_off" : v < 0.5 ? "volume_down" : "volume_up"; }
	// Sets the volume of any node, up to `most`.
	function put(node: PwNode, v: real, most: real) {
		if (!node?.ready || !node.audio) return;
		const to = Math.max(0, Math.min(most, v));
		if (hand.of !== node.id || !hand.running) heard[node.id] = node.audio.volume > 0.005 ? node.audio.volume : heard[node.id];
		hand.of = node.id; hand.restart();
		// Turning up something muted unmutes it.
		if (to > 0.005) node.audio.muted = false;
		node.audio.volume = to;
	}
	// Mutes or unmutes. Something turned down to 0 gets its former volume back.
	function flip(node: PwNode) {
		if (!node?.ready || !node.audio) return;
		if (node.audio.volume > 0.005) { node.audio.muted = !node.audio.muted; return; }
		node.audio.volume = heard[node.id] ?? 0.4;
		node.audio.muted = false;
	}
	// The volume of each node before the user began to turn it, by id.
	readonly property var heard: ({})
	Timer { id: hand; property int of: -1; interval: 600 }

	// The keys and the bar stop at 100 %, but do not pull down a volume above it.
	function set(v: real) { if (ready) put(sink, v, Math.max(1, volume)); }
	function change(by: real) {
		pressed();
		// Without PipeWire, over pactl.
		if (ready) set(volume + by);
		else Quickshell.execDetached(["pactl", "set-sink-volume", "@DEFAULT_SINK@", (by > 0 ? "+" : "") + Math.round(by * 100) + "%"]);
	}
	function toggle() {
		if (ready) flip(sink);
		else Quickshell.execDetached(["pactl", "set-sink-mute", "@DEFAULT_SINK@", "toggle"]);
	}
	function toggleSource() { flip(source); }

	// Makes it the default speaker or microphone.
	function choose(node: PwNode) {
		if (node.isSink) Pipewire.preferredDefaultAudioSink = node;
		else Pipewire.preferredDefaultAudioSource = node;
	}
	// The speaker a program plays on, and moving it to another.
	function outputOf(program: PwNode): PwNode {
		return Pipewire.linkGroups.values.find(l => l.source === program && l.target?.isSink && !l.target.isStream)?.target ?? null;
	}
	function move(program: PwNode, to: PwNode) { Quickshell.execDetached(["pw-metadata", String(program.id), "target.object", to.name]); }

	// The name and symbol of each device: names.mjs. What is plugged into the machine's own
	// sound card is known only from its port, and only pw-dump gives that. It runs when a
	// device comes or goes, when a widget that shows the name comes into sight, and when the
	// volume jumps by itself, as it does when something is plugged in.
	property var cards: ({})
	readonly property var called: Names.sounds(
		[...outputs, ...inputs].map(
			n => ({ id: n.id, sink: n.isSink, name: n.name, description: n.description, nick: n.nickname, props: n.properties })
		),
		cards
	)
	function deviceName(node: PwNode): string { return called[node.id]?.name ?? node.description; }
	function deviceSymbol(node: PwNode): string { return called[node.id]?.sign ?? "speaker"; }
	// The hardware's name, where two devices have the same name.
	function deviceTells(node: PwNode): string { return called[node.id]?.tells ?? ""; }
	readonly property string present: [...outputs, ...inputs].map(n => n.id).join(" ")
	onPresentChanged: plug.restart()
	onVolumeChanged: if (!hand.running) plug.restart()
	function look(on: bool) { if (on) plug.restart(); }
	// Before a widget that shows the name is seen.
	function foresee() { if (!dump.running) dump.running = true; }
	Timer { id: plug; interval: 450; onTriggered: dump.running = true }
	Process { id: dump; command: ["pw-dump"]; stdout: StdioCollector { onStreamFinished: if (text) root.cards = Names.cards(text) } }
	function programName(node: PwNode): string { return node.properties?.["application.name"] || node.description || node.name; }
	// The best guess at the program's id, for its icon.
	function programId(node: PwNode): string {
		const p = node.properties ?? {};
		return p["application.id"] || p["application.icon-name"] || p["application.process.binary"] || programName(node);
	}
	// What it plays, unless that is only "audio stream" or the like.
	function programAbout(node: PwNode): string {
		const said = node.properties?.["media.name"] ?? "";
		return said === programName(node) || /^(playback|audio|audio-?stream|audio-src|playback stream|output|stream|null)$/i.test(said)
			? ""
			: said;
	}

	PwObjectTracker { objects: [...root.outputs, ...root.inputs, ...root.programs, ...root.listeners] }
}
