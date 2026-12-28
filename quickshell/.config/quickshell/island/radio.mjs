// Reads what nmcli prints, and puts signal strength into words. No Qt in it, so that node
// can test it: tests/radio.test.mjs.

/** The fields of one line of "nmcli -t", split at colons. "\:" is a colon in a field. */
export function fields(line) {
	const out = [""];
	for (let i = 0; i < line.length; i++) {
		if (line[i] === "\\" && i + 1 < line.length) out[out.length - 1] += line[++i];
		else if (line[i] === ":") out.push("");
		else out[out.length - 1] += line[i];
	}
	return out;
}
/** "nmcli -t -f … device show": { wlan0: { type, speed, address, gateway } }. */
export function devices(text) {
	const all = {};
	let at = null;
	for (const line of text.split("\n")) {
		const colon = line.indexOf(":");
		if (colon < 0) continue;
		const key = line.slice(0, colon).replace(/\[\d+\]$/, ""), value = line.slice(colon + 1).replace(/\\(.)/g, "$1").trim(),
			said = value === "--" || value === "unknown" ? "" : value;
		if (key === "GENERAL.DEVICE") { at = { type: "", speed: "", address: "", gateway: "" }; all[said] = at; }
		else if (!at) continue;
		else if (key === "GENERAL.TYPE") at.type = said;
		else if (key === "CAPABILITIES.SPEED") at.speed = speed(said);
		else if (key === "IP4.ADDRESS" && !at.address) at.address = said.split("/")[0];
		else if (key === "IP4.GATEWAY") at.gateway = said;
	}
	return all;
}
/** "866 Mb/s" → "866 Mbit/s"; from 1000 on in Gbit/s. */
export function speed(said) {
	const n = parseInt(said);
	return !(n > 0) ? "" : n >= 1000 ? (n % 1000 < 50 ? Math.floor(n / 1000) : (n / 1000).toFixed(1)) + " Gbit/s" : n + " Mbit/s";
}
/** "nmcli -t -f UUID,TYPE,ACTIVE,NAME connection show": only the VPNs, by name. */
export function vpns(text) {
	return text.split("\n").map(fields).filter(f => f.length >= 4 && (f[1] === "vpn" || f[1] === "wireguard"))
		.map(f => ({ uuid: f[0], on: f[2] === "yes", name: f.slice(3).join(":") })).sort((a, b) => a.name.localeCompare(b.name));
}
/**
 * "nmcli -t -f connection.uuid,802-11-wireless.ssid connection show uuid … uuid …": { uuid: ssid }. A profile can be
 * called anything, and the networks in reach go by their own name.
 */
export function ssids(text) {
	const all = {};
	let at = "";
	for (const line of text.split("\n")) {
		const colon = line.indexOf(":"), key = line.slice(0, colon), value = line.slice(colon + 1).replace(/\\(.)/g, "$1");
		if (key === "connection.uuid") at = value;
		else if (at && key === "802-11-wireless.ssid") all[at] = value;
	}
	return all;
}
/** The saved networks out of reach: none of `near`, the names of those in reach, is theirs. */
export function away(saved, ssids, near) {
	return saved.filter(s => !near.includes(ssids[s.uuid] || s.name)).sort((a, b) => a.name.localeCompare(b.name));
}
/**
 * What bluetoothctl says while it answers for us: "ready" once BlueZ knows it, "code" when a device wants something
 * typed or compared, which it cannot do for us.
 */
export function agent(line) {
	return /Agent registered/.test(line) ? "ready" : /(Enter|Confirm) (PIN code|passkey)/i.test(line) ? "code" : "";
}
/**
 * How to pair a device with a code by hand. "bluetoothctl pair ADDRESS" alone does not: BlueZ has forgotten the device
 * by then, and the pairing begins before bluetoothctl can answer. Short, as a notice shows two lines of it.
 */
export function byHand(address) {
	return 'start bluetoothctl in a terminal, type "scan on", then "pair ' + address + '".';
}
/** From the same lines, the saved Wi-Fi networks. */
export function saved(text) {
	return text.split("\n").map(fields).filter(f => f.length >= 4 && f[1] === "802-11-wireless").map(
		f => ({ uuid: f[0], name: f.slice(3).join(":"), known: true })
	);
}
/**
 * The kernel's way out of this machine, from /proc/net/route and /proc/net/ipv6_route: { name, wifi }, or null if there
 * is none. The tunnel of a VPN only if nothing else is there.
 */
export function route(four, six) {
	const all = [];
	for (const line of (four || "").split("\n").slice(1)) {
		const f = line.trim().split(/\s+/);
		// Up, and no refusal.
		if (f.length > 7 && f[1] === "00000000" && f[7] === "00000000" && (parseInt(f[3], 16) & 0x201) === 1)
			all.push({ name: f[0], far: Number(f[6]) });
	}
	for (const line of (six || "").split("\n")) {
		const f = line.trim().split(/\s+/);
		if (f.length > 9 && /^0+$/.test(f[0]) && f[1] === "00" && (parseInt(f[8], 16) & 0x201) === 1)
			all.push({ name: f[9], far: parseInt(f[5], 16) });
	}
	const tunnel = n => /^(lo|tun|tap|wg|ppp|tailscale|zt)/.test(n) ? 1 : 0;
	const best = all.filter(r => r.name !== "lo").sort((a, b) => tunnel(a.name) - tunnel(b.name) || a.far - b.far)[0];
	return best ? { name: best.name, wifi: /^wl/.test(best.name) } : null;
}
/** One to four bars; 0 is out of reach. */
export function bars(strength) { return !(strength > 0) ? 0 : strength < 0.3 ? 1 : strength < 0.55 ? 2 : strength < 0.75 ? 3 : 4; }
export function near(strength) { return ["Out of reach", "Weak", "Fair", "Good", "Strong"][bars(strength)]; }
/** The symbol for a Bluetooth device, from its kind in BlueZ and its name. */
export function sign(icon, name) {
	const all = ((icon || "") + " " + (name || "")).toLowerCase();
	if (/head(set|phone)|earbud|airpods|buds/.test(all)) return "headphones";
	if (/keyboard|keychron/.test(all)) return "keyboard";
	if (/mouse|trackball|tablet/.test(all)) return "mouse";
	if (/gaming|controller|gamepad/.test(all)) return "sports_esports";
	if (/phone/.test(all)) return "smartphone";
	if (/video|display|\btv\b/.test(all)) return "tv";
	if (/watch/.test(all)) return "watch";
	if (/audio|speaker/.test(all)) return "speaker";
	if (/computer|laptop/.test(all)) return "computer";
	if (/printer/.test(all)) return "print";
	return "bluetooth";
}
