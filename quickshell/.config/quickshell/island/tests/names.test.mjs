import { test } from "node:test";
import assert from "node:assert/strict";
import { sound, sounds, cards, brief, devices, kind, nameless, program, say } from "../names.mjs";

const pci = "alsa_output.pci-0000_00_1f.3", mic = "alsa_input.pci-0000_00_1f.3";
// What PipeWire says, and the name it should get: name, description, nick, (more).
const out = [
	// Laptops and desktops.
	[pci + ".analog-stereo", "Built-in Audio Analog Stereo", "ALC257 Analog", "Speakers", "speaker"],
	[
		"alsa_output.pci-0000_0b_00.4.analog-stereo", "Starship/Matisse HD Audio Controller Analog Stereo", "ALC1220 Analog", "Speakers",
		"speaker"
	],
	[
		"alsa_output.pci-0000_0b_00.4.iec958-stereo", "Starship/Matisse HD Audio Controller Digital Stereo (IEC958)", "ALC1220 Digital",
		"Digital out", "speaker"
	],
	[
		pci + "-platform-skl_hda_dsp_generic.HiFi__Speaker__sink", "Tiger Lake-LP Smart Sound Technology Audio Controller Speaker",
		"sof-hda-dsp", "Speakers", "speaker"
	],
	[
		pci + "-platform-skl_hda_dsp_generic.HiFi__hw_sofhdadsp__sink",
		"Tiger Lake-LP Smart Sound Technology Audio Controller Speaker + Headphones", "sof-hda-dsp", "Speakers", "speaker"
	],
	[
		pci + "-platform-sof_sdw.HiFi__Headphones__sink", "Alder Lake PCH-P High Definition Audio Controller Headphones", "sof-soundwire",
		"Headphones", "headphones"
	],
	// Screens.
	[pci + ".hdmi-stereo", "Built-in Audio Digital Stereo (HDMI)", "HDMI 0", "Screen", "tv"],
	[
		"alsa_output.pci-0000_0a_00.1.hdmi-stereo-extra2", "Navi 21/23 HDMI/DP Audio Controller Digital Stereo (HDMI 3)", "LG ULTRAGEAR",
		"LG ULTRAGEAR", "tv"
	],
	[
		"alsa_output.pci-0000_01_00.1.hdmi-stereo", "GP104 High Definition Audio Controller Digital Stereo (HDMI)", "DELL U2720Q",
		"DELL U2720Q", "tv"
	],
	[
		pci + "-platform-skl_hda_dsp_generic.HiFi__HDMI3__sink",
		"Tiger Lake-LP Smart Sound Technology Audio Controller HDMI / DisplayPort 3 Output", "sof-hda-dsp", "Screen", "tv"
	],
	// USB.
	[
		"alsa_output.usb-GN_Audio_Jabra_Evolve2_40-00.analog-stereo", "Jabra Evolve2 40 Analog Stereo", "Jabra Evolve2 40",
		"Jabra Evolve2 40", "speaker"
	],
	[
		"alsa_output.usb-Logitech_G733_Gaming_Headset-00.analog-stereo", "G733 Gaming Headset Analog Stereo", "USB Audio",
		"G733 Gaming Headset", "headphones"
	],
	[
		"alsa_output.usb-HP__Inc_HyperX_Cloud_II_Wireless-00.iec958-stereo", "HyperX Cloud II Wireless Digital Stereo (IEC958)",
		"USB Audio", "HyperX Cloud II Wireless", "speaker"
	],
	["alsa_output.usb-Focusrite_Scarlett_2i2_USB-00.pro-output-0", "Scarlett 2i2 USB Pro 1", "USB Audio", "Scarlett 2i2 USB", "speaker"],
	["alsa_output.usb-C-Media_USB_Audio_Device-00.analog-stereo", "USB Audio Device Analog Stereo", "USB Audio", "USB speakers", "speaker"],
	[
		"alsa_output.usb-0c76_USB_PnP_Audio_Device-00.analog-stereo", "USB PnP Audio Device Analog Stereo", "USB Audio", "USB speakers",
		"speaker"
	],
	// Bluetooth.
	["bluez_output.14_3F_A6_10_22_01.1", "WH-1000XM5", "WH-1000XM5", "WH-1000XM5", "headphones", { "device.form-factor": "headphone" }],
	["bluez_output.14_3F_A6_10_22_01.1", "14-3F-A6-10-22-01", "", "Headset", "headphones", { "device.form-factor": "headset" }],
	["bluez_output.2C_FD_B4_10_22_05.1", "JBL Flip 6", "", "JBL Flip 6", "bluetooth"],
	// Virtual machines.
	["alsa_output.pci-0000_02_01.0.analog-stereo", "HD Audio Controller Analog Stereo", "Generic Analog", "Speakers", "speaker"],
	[
		"alsa_output.pci-0000_02_02.0.analog-stereo",
		"ES1371/ES1373 / Creative Labs CT2518 (AudioPCI 64V/128/5200 / Creative CT4810/CT5803/CT5806 [Sound Blaster PCI]) Analog Stereo",
		"ES1371 DAC2/ADC", "Speakers", "speaker"
	],
	[
		"alsa_output.pci-0000_00_04.0.analog-stereo", "82801FB/FBM/FR/FW/FRW (ICH6 Family) High Definition Audio Controller Analog Stereo",
		"Generic Analog", "Speakers", "speaker"
	],
	["alsa_output.pci-0000_00_05.0.analog-stereo", "Virtio 1.0 sound Analog Stereo", "virtio-snd", "Speakers", "speaker"],
	["auto_null", "Dummy Output", "", "No speaker", "volume_off"],
	// A device made by a program keeps the name it was given.
	["easyeffects_sink", "Easy Effects Sink", "", "Easy Effects Sink", "speaker"],
	["hdmi", "Living Room TV (HDMI)", "", "Living Room TV", "tv"],
	["alsa_output.platform-snd_aloop.0.analog-stereo", "Loopback Analog Stereo", "Loopback PCM", "Loopback", "speaker"],
];
const into = [
	[mic + ".analog-stereo", "Built-in Audio Analog Stereo", "ALC257 Analog", "Microphone", "mic"],
	[
		mic + "-platform-skl_hda_dsp_generic.HiFi__hw_sofhdadsp_6__source",
		"Tiger Lake-LP Smart Sound Technology Audio Controller Digital Microphone", "sof-hda-dsp", "Microphone", "mic"
	],
	[
		mic + "-platform-skl_hda_dsp_generic.HiFi__hw_sofhdadsp__source",
		"Tiger Lake-LP Smart Sound Technology Audio Controller Headphones Stereo Microphone", "sof-hda-dsp", "Headset microphone",
		"headset_mic"
	],
	[
		"alsa_input.usb-046d_HD_Pro_Webcam_C920-02.analog-stereo", "HD Pro Webcam C920 Analog Stereo", "HD Pro Webcam C920",
		"HD Pro Webcam C920", "videocam"
	],
	[
		"alsa_input.usb-Blue_Microphones_Yeti-00.analog-stereo", "Yeti Stereo Microphone Analog Stereo", "Yeti Stereo Microphone",
		"Yeti Stereo Microphone", "mic"
	],
	["alsa_input.usb-C-Media_USB_Audio_Device-00.mono-fallback", "USB Audio Device Mono", "USB Audio", "USB microphone", "mic"],
	[
		"alsa_input.usb-Generic_USB_Audio-00.mono-fallback", "USB Audio Mono", "USB Audio", "USB headset", "headset_mic",
		{ "device.form-factor": "headset" }
	],
	["bluez_input.14:3F:A6:10:22:01", "WH-1000XM5", "", "WH-1000XM5", "headset_mic", { "device.form-factor": "headset" }],
	["alsa_input.pci-0000_02_01.0.analog-stereo", "HD Audio Controller Analog Stereo", "Generic Analog", "Microphone", "mic"],
];
for (const [sink, table] of [[true, out], [false, into]]) for (const [name, description, nick, called, sign, props] of table)
	test((sink ? "out: " : "in: ") + description + (props ? " " + JSON.stringify(props) : ""), () => {
		const is = sound({ sink, name, description, nick, props });
		assert.deepEqual([is.name, is.sign], [called, sign]);
	});

const dump = (...routes) => JSON.stringify([
	{ id: 47, type: "PipeWire:Interface:Device", info: { props: { "device.form-factor": "internal" }, params: { Route: routes } } },
	{ id: 48, type: "PipeWire:Interface:Node" }
]);
const jack = {
	id: 52, sink: true, name: pci + ".analog-stereo", description: "Built-in Audio Analog Stereo", nick: "ALC257 Analog",
	props: { "device.id": "47", "card.profile.device": "3" }
};
test("what is plugged in is known by the port in use", () => {
	const at = r => sounds(
		[jack], cards(dump({ direction: "Input", device: 3, name: "analog-input-headset-mic", description: "Headset Microphone" }, r))
	)[52];
	assert.deepEqual(
		at({
			direction: "Output", device: 3, name: "analog-output-headphones", description: "Headphones",
			info: [1, "port.type", "headphones"]
		}),
		{ name: "Headphones", sign: "headphones", tells: "" }
	);
	assert.equal(at({ direction: "Output", device: 3, name: "analog-output-speaker", description: "Speakers" }).name, "Speakers");
	assert.equal(at({ direction: "Output", device: 3, name: "analog-output-lineout", description: "Line Out" }).name, "Speakers");
	assert.equal(at({ direction: "Output", device: 9, name: "analog-output-headphones", description: "Headphones" }).name, "Speakers");
	const tv = Object.assign({}, jack, { name: pci + ".hdmi-stereo", nick: "HDMI 0" });
	assert.equal(
		sounds(
			[tv],
			cards(
				dump({
					direction: "Output", device: 3, name: "hdmi-output-0", description: "HDMI / DisplayPort",
					info: [2, "port.type", "hdmi", "device.product.name", "BenQ PD2700U"]
				})
			)
		)[52].name,
		"BenQ PD2700U"
	);
	assert.deepEqual(cards("no such thing"), {});
});
test("two of one kind are told apart, always the same way round", () => {
	const card = {
		id: 60, sink: true, name: "alsa_output.pci-0000_05_00.0.analog-stereo", description: "CA0132 Sound Core3D Analog Stereo", nick: ""
	};
	const mike = Object.assign({}, jack, { id: 53, sink: false, name: mic + ".analog-stereo" });
	for (const list of [[jack, card, mike], [mike, card, jack]]) assert.deepEqual(sounds(list, {}), {
		52: { name: "Speakers", sign: "speaker", tells: "Built-in Audio" },
		60: { name: "Speakers 2", sign: "speaker", tells: "CA0132 Sound Core3D" }, 53: { name: "Microphone", sign: "mic", tells: "" } });
});
test("Bluetooth devices by their name, or by what they are", () => {
	assert.deepEqual(devices([
		{ name: "MX Master 3S", icon: "input-mouse", address: "D4:9A:20:10:22:02" },
		{ name: "5A-81-0C-10-22-08", icon: "input-mouse", address: "5A:81:0C:10:22:08" },
		{ name: "5A-81-0C-10-22-09", icon: "input-mouse", address: "5A:81:0C:10:22:09" },
		{ name: "", icon: "audio-headphones", address: "5A:81:0C:10:22:0A" }, { name: "", icon: "", address: "5A:81:0C:10:22:0B" }]),
		{ "D4:9A:20:10:22:02": "MX Master 3S", "5A:81:0C:10:22:08": "Mouse", "5A:81:0C:10:22:09": "Mouse 2", "5A:81:0C:10:22:0A": "Headphones", "5A:81:0C:10:22:0B": "Bluetooth device" });
	assert.equal(kind("something-new"), "");
	assert.ok(nameless("5A-81-0C-10-22-07", "5A:81:0C:10:22:07") && !nameless("Pixel 9", "B0:D5:FB:10:22:04"));
});
test("connected devices in one line: the first by name, and how many more", () => {
	const of = (...all) => brief(all.map(([name, icon]) => ({ name, icon })));
	assert.equal(of(), ""); assert.equal(of(["Cicada Headphones", "audio-headphones"]), "Cicada Headphones");
	assert.equal(of(["Cicada Headphones", "audio-headphones"], ["Pebble Mouse", "input-mouse"]), "Headphones and 1 more");
	assert.equal(of(["MX Master 3S", "input-mouse"], ["WH-1000XM5", "audio-headset"], ["K3", "input-keyboard"]), "WH-1000XM5 and 2 more");
	assert.equal(of(["Something quite long", ""], ["K3", "input-keyboard"]), "Something quite long and 1 more");
});
test("every kind of missing device has a word", () => { for (const k in say) assert.match(say[k], /^[A-Z].+/); });

test("what the desktop stands on has names a person knows, and nothing else is renamed", () => {
	for (const [file, name] of [
		["minato", "Minato"], ["quickshell", "Island"], ["xmonad-aarch64-linux", "xmonad"], ["pipewire", "PipeWire"],
		["dbus-broker", "D-Bus"], ["xdg-desktop-portal", "Desktop portal"], ["xdg-desktop-portal-gtk", "Desktop portal gtk"],
		["firefox", ""], ["minatoya", ""], ["constructor", ""]]) assert.equal(program(file), name, file);
});
