"""Asks for blurred menus and for bars that fade, as a window manager would, and stays connected."""
import sys, time
import xml.etree.ElementTree as ET
from wire import Wire

ops = {(i.get("name"), r.get("name")): n for i in ET.parse(sys.argv[1]).getroot().iter("interface") for n, r in enumerate(i.iter("request"))}
w = Wire()
looks = w.bind("minato_looks_v1", 1)
w.send(looks, ops["minato_looks_v1", "menus"], 10000, 12)
bar = w.new()
w.send(looks, ops["minato_looks_v1", "shell_look"], bar, b"fading")
w.send(bar, ops["minato_shell_look_v1", "fade"], 800)
time.sleep(60)
