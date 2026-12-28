import test from "node:test";
import assert from "node:assert/strict";
import { fields, devices, speed, vpns, saved, bars, near, route, sign, ssids, away, agent, byHand } from "../radio.mjs";

test("nmcli's lines, with colons in names", () => {
	assert.deepEqual(fields("a:b\\:c:d\\\\"), ["a", "b:c", "d\\"]);
	assert.deepEqual(vpns("1:vpn:no:Work\n2:802-11-wireless:yes:Home\n3:wireguard:yes:Home\\: tunnel\n"),
		[{ uuid: "3", on: true, name: "Home: tunnel" }, { uuid: "1", on: false, name: "Work" }]);
	assert.deepEqual(saved("1:vpn:no:Work\n2:802-11-wireless:yes:Home\n"), [{ uuid: "2", name: "Home", known: true }]);
});
test("speed and address of each device", () => {
	const d = devices(
		"GENERAL.DEVICE:wlan0\nGENERAL.TYPE:wifi\nCAPABILITIES.SPEED:866 Mb/s\nIP4.ADDRESS[1]:192.168.1.23/24\nIP4.ADDRESS[2]:10.0.0.2/8\nIP4.GATEWAY:192.168.1.1\n\nGENERAL.DEVICE:eth0\nGENERAL.TYPE:ethernet\nCAPABILITIES.SPEED:unknown\nIP4.GATEWAY:--\n"
	);
	assert.deepEqual(d.wlan0, { type: "wifi", speed: "866 Mbit/s", address: "192.168.1.23", gateway: "192.168.1.1" });
	assert.deepEqual(d.eth0, { type: "ethernet", speed: "", address: "", gateway: "" });
	assert.equal(speed("1000 Mb/s"), "1 Gbit/s");
	assert.equal(speed("2500 Mb/s"), "2.5 Gbit/s");
});
test("near and far, names and signs", () => {
	assert.deepEqual([0, 0.17, 0.38, 0.64, 0.86].map(bars), [0, 1, 2, 3, 4]);
	assert.equal(near(0.86), "Strong");
	assert.equal(sign("audio-headset", "WH-1000XM5"), "headphones");
	assert.equal(sign("input-keyboard", ""), "keyboard");
	assert.equal(sign("", ""), "bluetooth");
});
test("the way out the kernel knows of", () => {
	const head = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\n",
		line = (name, to, flags, far, mask) => [name, to, "0101A8C0", flags, 0, 0, far, mask, 0, 0, 0].join("\t") + "\n",
		nought = "0".repeat(32), six = (name, flags) => [nought, "00", nought, "00", nought, "00000400", "0", "0", flags, name].join(" ") + "\n";
	assert.deepEqual(route(head + line("ens2", "00000000", "0003", 100, "00000000") + line("ens2", "0001A8C0", "0001", 0, "00FFFFFF"), ""),
		{ name: "ens2", wifi: false });
	assert.deepEqual(route(head + line("wlan0", "00000000", "0003", 600, "00000000") + line("wg0", "00000000", "0001", 50, "00000000"), ""),
		{ name: "wlan0", wifi: true });
	assert.deepEqual(route(head, six("lo", "00200200") + six("ens2", "00450003")), { name: "ens2", wifi: false });
	assert.equal(route(head + line("docker0", "000011AC", "0001", 0, "0000FFFF"), six("lo", "00200200")), null);
	assert.equal(route("", ""), null);
});
test("a saved network goes by the network's own name", () => {
	const names = ssids("connection.uuid:1\n802-11-wireless.ssid:Har\\:bour\n\nconnection.uuid:2\n802-11-wireless.ssid:Granny\n\nconnection.uuid:3\n");
	assert.deepEqual(names, { 1: "Har:bour", 2: "Granny" });
	const all = [{ uuid: "1", name: "My house" }, { uuid: "2", name: "Granny" }, { uuid: "4", name: "Cabin" }];
	assert.deepEqual(away(all, names, ["Har:bour"]).map(s => s.name), ["Cabin", "Granny"]);
	assert.deepEqual(away(all, names, []).length, 3);
});
test("what bluetoothctl says while it answers for us", () => {
	assert.equal(agent("Agent registered\n"), "ready");
	for (const line of ["[agent] Enter PIN code: ", "[agent] Enter passkey (number in 0-999999): ", "[agent] Confirm passkey 123456 (yes/no): "]) assert.equal(agent(line), "code");
	assert.equal(agent("[agent] Accept pairing (yes/no): "), "");
	assert.match(byHand("AA:BB:CC:DD:EE:FF"), /"scan on", then "pair AA:BB:CC:DD:EE:FF"/);
});
