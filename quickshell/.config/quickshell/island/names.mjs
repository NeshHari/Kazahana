// Readable names for speakers, microphones, screens and Bluetooth devices, in place of what the
// hardware calls itself, and the words for what is missing. Every widget uses these, so a thing
// has the same name everywhere. A name never says more than the device itself tells.
// Something this machine does not have is said once, under its name (say.absent) or in place of
// it (lacks). It has no switch and no key hint, and cannot be chosen.
// Without Qt, so that node can test it: tests/names.test.mjs.

export const say = {
	absent: "Not in this computer",
	blocked: "Switched off on the computer",
	off: "Off",
	none: "Nothing yet",
	looking: "Looking…",
	wait: "One moment…",
	wired: "Wired",
	// Something else than NetworkManager made the connection.
	other: "Looked after by another program",
};
/** "No Bluetooth in this computer", where there is room for a title. */
export function lacks(what) { return "No " + what + " in this computer"; }

const has = (text, what) => what.test(text);
/** Drops how a device is wired: "Analog Stereo", "Digital Stereo (IEC958)", "Pro 1". */
function bare(said, profile) {
	let t = (said || "").replace(/_/g, " ").trim();
	if (profile && t.length > profile.length && t.endsWith(profile)) t = t.slice(0, -profile.length);
	return t.replace(/\s+(Analog|Digital|IEC958)?\s*(Stereo|Mono|Surround [\d.]+|Multichannel|Pro \d+)( Duplex)?(\s*\([^)]*\))?$/i, "")
		.replace(/\s*\((HDMI|DisplayPort|DP)[^)]*\)$/i, "").replace(/,? (Inc|Ltd|Corp|GmbH|Co)\b\.?,?/gi, "").replace(/\s+/g, " ").trim();
}
/** True for a name that only describes the chip and tells nobody which device it is. */
function dull(t) {
	return !t || has(
		t,
		/controller|smart sound|\bhda\b|\bsof\b|sof-|\balc\d+|\bac'?97|hdmi|displayport|\bdp ?\d|\bpcm\b|built-?in|high definition|\bcodec\b|^card \d/i
	)
		|| t.toLowerCase().split(/[\s\-/]+/).every(
			w => /^(usb|audio|sound|device|pnp|generic|advanced|adapter|card|class|interface|hd|analog|digital|stereo|mono|output|input|speakers?|headphones?|headset|microphone|mic|\d[\d.]*|)$/.test(w)
		);
}
const address = /^([0-9a-f]{2}[-:_ ]){5}[0-9a-f]{2}$/i;

/** The sound cards from `pw-dump` by device number: { 47: { form, product, ports: [{ out, device, said, screen }] } }. */
export function cards(text) {
	const all = {};
	let list = [];
	try { list = JSON.parse(text); } catch (e) { return all; }
	for (const o of list) {
		if (!o || o.type !== "PipeWire:Interface:Device" || !o.info) continue;
		const p = o.info.props ?? {};
		all[o.id] = { form: p["device.form-factor"] ?? "", product: p["device.product.name"] ?? "",
			ports: (o.info.params?.Route ?? []).map(r => {
				const more = r.info ?? [], of = key => { const i = more.indexOf(key); return i < 0 ? "" : more[i + 1]; };
				return {
					out: r.direction === "Output", device: r.device, said: [r.name, r.description, of("port.type")].join(" "),
					screen: of("device.product.name")
				};
			}) };
	}
	return all;
}

/**
 * Names one speaker or microphone. node: { sink, name, description, nick, props } from PipeWire;
 * card: its entry from cards(). Gives { name, sign, chip }: its name, its symbol, and the
 * hardware's own name, to tell two apart that would have the same.
 */
export function sound(node, card) {
	const p = node.props ?? {}, sink = node.sink, id = node.name || "";
	const port = card?.ports.find(r => r.out === sink && String(r.device) === String(p["card.profile.device"]));
	const own = bare(node.description, p["device.profile.description"]), nick = bare(node.nick),
		product = bare(card?.product || p["device.product.name"]);
	const form = [card?.form, p["device.form-factor"], p["device.icon-name"]].join(" ");
	const all = [id, node.description, node.nick, product, form].join(" ").toLowerCase();
	const blue = has(id, /^bluez/), usb = has(id, /\.usb-/) || p["device.bus"] === "usb";
	const headset = has(all, /head-?set|airpods|buds/), phones = has(all, /head-?phone|earphone/),
		camera = has(all, /webcam|camera|\bc9\d\d/);
	const chip = own || nick || id;
	const give = (name, sign) => ({ name: name, sign: sign, chip: chip === name ? "" : chip });

	if (id === "auto_null") return give("No speaker", "volume_off");
	const sign = sink ? headset || phones ? "headphones" : "speaker" : headset ? "headset_mic" : camera ? "videocam" : "mic";
	if (blue) {
		const named = [own, product, nick].find(t => t && !address.test(t));
		return give(
			named || (headset ? "Headset" : phones ? "Headphones" : sink ? "Bluetooth speaker" : "Bluetooth microphone"),
			sign === "speaker" ? "bluetooth" : sign
		);
	}
	if (sink && has([id, node.description, port?.said].join(" "), /hdmi|display-?port/i))
		return give([bare(port?.screen), nick, own].find(t => !dull(t)) || "Screen", "tv");
	if (usb)
		return give(
			[own, product, nick].find(t => !dull(t))
				|| (
					camera ? "Camera microphone" : headset ? "USB headset" : sink ? phones ? "USB headphones" : "USB speakers"
					: "USB microphone"
				),
			sign
		);
	const inside = has(id, /\.(pci|platform)-/) && !has(id, /aloop/) || has(form, /internal/) || has(own, /^built-?in audio$/i);
	if (!inside) return give(own || nick || id, sink && has(all, /\btv\b/) ? "tv" : sign);
	// For the built-in card only the port tells what is plugged in. A port for both
	// ("Speaker + Headphones") does not.
	const at = port ? port.said : [id, own].join(" ");
	const both = has(at, /speaker/i) && has(at, /head-?phone/i);
	if (sink)
		return has(at, /iec958|s\/?pdif/i) ? give("Digital out", "speaker")
			: !both && has(at, /head-?(phone|set)/i) ? give("Headphones", "headphones") : give("Speakers", "speaker");
	return has(at, /head-?(phone|set)/i) ? give("Headset microphone", "headset_mic")
		: has(at, /line-?_?in|linein/i) ? give("Line in", "mic") : give("Microphone", "mic");
}
/**
 * All of them by id: { 52: { name, sign, tells } }. Two of the same name are numbered, always in the
 * same order, and get `tells`, the hardware's own name for the small print.
 */
export function sounds(nodes, known) {
	const all = nodes.map(n => ({ id: n.id, key: n.name || "", sink: n.sink, is: sound(n, known?.[n.props?.["device.id"]]) }));
	const out = {};
	for (const sink of [true, false])
		apart(all.filter(n => n.sink === sink), n => n.is.name, n => n.key).forEach(
			({ it, name, twin }) => out[it.id] = { name: name, sign: it.is.sign, tells: twin ? it.is.chip : "" }
		);
	return out;
}
/** Numbers equal names: the first keeps its name, the next is "Mouse 2". */
function apart(list, name, key) {
	const count = {}, had = {};
	for (const it of list) count[name(it)] = (count[name(it)] ?? 0) + 1;
	return list.slice().sort((a, b) => key(a) < key(b) ? -1 : key(a) > key(b) ? 1 : 0).map(it => {
		const n = name(it), nth = had[n] = (had[n] ?? 0) + 1;
		return { it: it, name: nth > 1 ? n + " " + nth : n, twin: count[n] > 1 };
	});
}

const NEEDED = new Map([
	["quickshell", "Island"], ["qs", "Island"], ["pipewire", "PipeWire"], ["pipewire-pulse", "PipeWire Pulse"],
	["wireplumber", "WirePlumber"], ["gnome-keyring-daemon", "Keyring"]
]);
/** The name of a program the desktop consists of or stands on, in place of its file's. "" for any other. */
export function program(file) {
	const own = /^(minato|watari|utakata|suikin|uneri|yutori)$/.exec(file);
	if (own) return file[0].toUpperCase() + file.slice(1);
	const portal = /^xdg-desktop-portal(?:-(.+))?$/.exec(file);
	if (portal) return "Desktop portal" + (portal[1] ? " " + portal[1] : "");
	return /^xmonad-/.test(file) ? "xmonad" : /^dbus-/.test(file) ? "D-Bus"
		: NEEDED.get(file) ?? "";
}

/** True for a Bluetooth device without a name: BlueZ gives its address instead. */
export function nameless(name, at) {
	return !name || name.replace(/[-:_]/g, "").toLowerCase() === (at ?? "").replace(/:/g, "").toLowerCase();
}
/** What kind of device it is, from the icon name BlueZ gives, or "". */
export function kind(icon) {
	return ({
		"audio-headset": "Headset", "audio-headphones": "Headphones", "audio-card": "Speaker", "input-mouse": "Mouse",
		"input-keyboard": "Keyboard", "input-gaming": "Game controller", "input-tablet": "Drawing tablet",
		"phone": "Phone", "computer": "Computer", "camera-video": "Camera", "camera-photo": "Camera", "video-display": "Screen", "printer": "Printer", "scanner": "Scanner", "multimedia-player": "Music player", "network-wireless": "Network" })[icon] ?? "";
}
/**
 * The connected devices, [{ name, icon }], where there is room for one: "WH-1000XM5 and 1 more". Audio
 * comes first. With several, a long name is replaced by its kind: "Headphones and 1 more".
 */
export function brief(list) {
	if (list.length < 2) return list[0]?.name ?? "";
	const first = list.find(d => /^audio-/.test(d.icon ?? "")) ?? list[0], is = kind(first.icon);
	return (first.name.length > 12 && is && is.length < first.name.length ? is : first.name) + " and " + (list.length - 1) + " more";
}
/** The name of each Bluetooth device by address: its own, or its kind. */
export function devices(list) {
	const out = {};
	for (const d of list) if (!nameless(d.name, d.address)) out[d.address] = d.name;
	apart(
		list.filter(d => nameless(d.name, d.address)), d => kind(d.icon) || "Bluetooth device", d => d.address ?? ""
	).forEach(({ it, name }) => out[it.address] = name);
	return out;
}
