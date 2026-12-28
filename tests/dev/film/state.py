#!/usr/bin/env python3
"""What the island remembers when the film begins (island.json): state.py FILE. All of it is made up.
The weather is the real one, of a place in the zone that the clock is in (TZ): with the clock of one place and the weather of
another it is day on the clock and night in the weather, and the weather says that it is another hour there."""
import json, os, sys, time
zone = os.environ.setdefault("TZ", "Asia/Tokyo"); time.tzset()
# One for each zone that live/stage may choose.
LAT, LON, NAME, LAND = {"Asia/Tokyo": (35.0211, 135.7538, "Kyoto", "Japan"), "Asia/Dubai": (25.2048, 55.2708, "Dubai", "United Arab Emirates"),
                        "Europe/Lisbon": (38.7223, -9.1393, "Lisbon", "Portugal"), "Europe/Berlin": (52.52, 13.405, "Berlin", "Germany"),
                        "America/New_York": (40.7128, -74.006, "New York", "United States"), "America/Los_Angeles": (34.0522, -118.2437, "Los Angeles", "United States"),
                        "Pacific/Auckland": (-36.8485, 174.7633, "Auckland", "New Zealand")}[zone]
DAY = int((time.time() + time.localtime().tm_gmtoff) // 86400)  # today where the film is, counted as the island does
json.dump({"accent": "pink",
           # What was opened often: the launcher begins with it, in the first take as in the tenth.
           "used": {name: {"n": n, "at": int(time.time() * 1000)} for name, n in (("utakata", 40), ("a-theme", 12), ("t-gruvbox", 12), ("t-ukiyo", 12), ("e-🍵", 6), ("s-motion", 2))},
           "tasks": [{"name": "Send the photos", "done": True}, {"name": "Book the train to Kanazawa", "done": False},
                     {"name": "Water the plants", "done": False}, {"name": "Ask about the lease", "done": False}],
           "session": None,
           "focused": {str(DAY - 5): [3000, 2], str(DAY - 4): [4500, 3], str(DAY - 3): [1500, 1], str(DAY - 2): [6000, 4], str(DAY - 1): [4500, 3], str(DAY): [2700, 1]},
           "habits": [{"id": 1, "name": "Go outside", "hue": "green", "days": [DAY - n for n in (0, 1, 2, 4, 5)]},
                      {"id": 2, "name": "Read a page", "hue": "sky", "days": [DAY - n for n in (1, 2, 3, 5)]},
                      {"id": 3, "name": "Practise", "hue": "peach", "days": [DAY - n for n in (0, 3, 4)]}],
           "sums": [{"line": line, "plain": plain, "shown": plain, "unit": unit, "value": value} for line, plain, unit, value in (
               ("18% of 240", "43.2", "", 43.2), ("72 km/h in mph", "44.739", "mph", None), ("sqrt(1764)", "42", "", 42),
               ("90 kg in lb", "198.42", "pounds", None), ("1.5 l in cups", "6.3401", "cups", None))],
           "weather": {"lat": LAT, "lon": LON, "label": f"{NAME}, {LAND}", "name": NAME}}, open(sys.argv[1], "w"))
