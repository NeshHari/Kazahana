#!/usr/bin/env python3
"""A profile and a scene of their own for OBS on a Mac, both called "Kazahana": obs-setup.py FOLDER

What is recorded is VMware Fusion on the one screen that its virtual machine fills, and the sound of that program: no microphone, no
camera, no other program. One dot of the machine is one dot of the film, 2560x1440 at 60, by the Mac's own encoder; the takes go to FOLDER.

For that the machine is in full screen (`gui.viewModeAtPowerOn = "fullscreen"` in its .vmx) on a screen that the Mac runs at 2560x1440
and not at a sharper size made smaller: OBS takes a window in the Mac's points, so on such a screen it would get half the dots. And it is
OBS's way of taking a program and not a window: Fusion hides its title above the full screen, a window's picture has that in it, and OBS
presses both into the height of one. Keep the Mac's own pointer off the upper edge while it records: the title comes out there.

With REMOTE=1 OBS can also be told to start and to stop (obs-websocket), with a password that is made here and stands only in OBS's own
settings. Its alerts stay on. Settings that are there already are left as they are. What OBS asks at its first start, it asks.
Whose Mac it is decides about all of this, so ask before. OBS must not run meanwhile."""
import json, os, secrets, subprocess, sys, uuid

if subprocess.run(["pgrep", "-x", "OBS"], capture_output=True).returncode == 0: sys.exit("OBS runs: close it first")
home = os.path.expanduser("~/Library/Application Support/obs-studio")
folder = os.path.abspath(sys.argv[1]); os.makedirs(folder, exist_ok=True)

LOOK = """import CoreGraphics
import ColorSync
import Foundation
var n: UInt32 = 0; var ids = [CGDirectDisplayID](repeating: 0, count: 16); CGGetActiveDisplayList(16, &ids, &n)
for w in (CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]]) ?? [] {
  guard (w["kCGWindowOwnerName"] as? String ?? "").contains("VMware"), let b = w["kCGWindowBounds"] as? [String: Double] else { continue }
  for d in ids.prefix(Int(n)) where CGDisplayBounds(d) == CGRect(x: b["X"]!, y: b["Y"]!, width: b["Width"]!, height: b["Height"]!) {
    let m = CGDisplayCopyDisplayMode(d)!
    print(CFUUIDCreateString(nil, CGDisplayCreateUUIDFromDisplayID(d).takeRetainedValue())!, m.pixelWidth, m.pixelHeight, Int(b["Width"]!)); exit(0) } }"""
found = subprocess.run(["swift", "-"], input=LOOK, capture_output=True, text=True, check=True).stdout.split()
if not found: sys.exit("the machine doesn't fill a screen: put it into full screen first")
display, wide, high, points = found[0], *map(int, found[1:])
if (wide, high, points) != (2560, 1440, 2560): sys.exit(f"the machine's screen has {wide}x{high} dots on {points} points; it is to run at 2560x1440, one dot a point")

def put(name, text, secret=False):
    p = os.path.join(home, name); os.makedirs(os.path.dirname(p), exist_ok=True)
    with os.fdopen(os.open(p, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600 if secret else 0o644), "w") as f: f.write(text)
def ini(parts): return "".join(f"[{p}]\n" + "".join(f"{k}={v}\n" for k, v in d.items()) + "\n" for p, d in parts.items())

put("basic/profiles/Kazahana/basic.ini", ini({
    "General": {"Name": "Kazahana"},
    "Output": {"Mode": "Advanced", "FilenameFormatting": "take %CCYY-%MM-%DD %hh.%mm.%ss"},
    "AdvOut": {"RecType": "Standard", "RecFilePath": folder, "RecFormat2": "mkv", "RecEncoder": "com.apple.videotoolbox.videoencoder.ave.avc", "RecTracks": 1, "Track1Bitrate": 320},
    "Video": {"BaseCX": wide, "BaseCY": high, "OutputCX": wide, "OutputCY": high, "FPSType": 0, "FPSCommon": 60, "ScaleType": "lanczos", "ColorFormat": "NV12", "ColorSpace": 709, "ColorRange": "Partial"},
    "Audio": {"SampleRate": 48000, "ChannelSetup": "Stereo"}}))
put("basic/profiles/Kazahana/recordEncoder.json", json.dumps({"rate_control": "ABR", "bitrate": 120000, "keyint_sec": 1, "profile": "high", "bframes": False}))

window, sound, scene = (str(uuid.uuid4()) for _ in range(3))
source = dict(prev_ver=0, mixers=0, sync=0, flags=0, volume=1.0, balance=0.5, enabled=True, muted=False, hotkeys={}, deinterlace_mode=0, deinterlace_field_order=0, monitoring_type=0, private_settings={})
item = dict(visible=True, locked=True, rot=0.0, align=5, bounds_type=0, bounds_align=0, bounds={"x": 0.0, "y": 0.0}, pos={"x": 0.0, "y": 0.0}, crop_left=0, crop_right=0, crop_bottom=0, group_item_backup=False,
            blend_method="default", blend_type="normal", private_settings={}, show_transition={"duration": 0}, hide_transition={"duration": 0})
put("basic/scenes/Kazahana.json", json.dumps({
    "name": "Kazahana", "current_scene": "Kazahana", "current_program_scene": "Kazahana", "scene_order": [{"name": "Kazahana"}], "transitions": [], "groups": [], "modules": {},
    "sources": [
        {**source, "uuid": window, "id": "screen_capture", "versioned_id": "screen_capture", "name": "The machine", "settings": {"type": 2, "display_uuid": display, "application": "com.vmware.fusion", "show_cursor": False}},
        {**source, "uuid": sound, "id": "sck_audio_capture", "versioned_id": "sck_audio_capture", "name": "Its sound", "mixers": 1, "settings": {"type": 1, "application": "com.vmware.fusion"}},
        {**source, "uuid": scene, "id": "scene", "versioned_id": "scene", "name": "Kazahana", "settings": {"id_counter": 2, "custom_size": False, "items": [
            {**item, "name": "The machine", "source_uuid": window, "id": 1, "crop_top": 0, "scale": {"x": 1.0, "y": 1.0}, "scale_filter": "disable"},
            {**item, "name": "Its sound", "source_uuid": sound, "id": 2, "crop_top": 0, "scale": {"x": 1.0, "y": 1.0}, "scale_filter": "disable"}]}}]}, indent=1))

remote = "plugin_config/obs-websocket/config.json"
if os.environ.get("REMOTE") != "1": told = "no remote control"
elif os.path.exists(os.path.join(home, remote)): told = "the remote control was left as it is"
else:
    put(remote, json.dumps({"alerts_enabled": True, "auth_required": True, "first_load": False, "server_enabled": True, "server_password": secrets.token_urlsafe(24), "server_port": 4455}), secret=True)
    told = "remote control on, with a password and its alerts"
print(f"ok: VMware Fusion on its screen of {wide}x{high}, dot for dot; {told}")
