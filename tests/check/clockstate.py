#!/usr/bin/env python3
"""Writes an island.json for pictures of the clock: running timers, a paused one,
alarms, laps and cities.   clockstate.py FILE"""
import datetime as dt
import json
import os
import sys
import time

os.environ["TZ"] = "Europe/Berlin"  # the time zone of the desktop in tests/check/snap
time.tzset()
now = int(time.time() * 1000)


def due(h, m):
    t = dt.datetime.now().replace(hour=h, minute=m, second=0, microsecond=0)
    return int((t if t > dt.datetime.now() else t + dt.timedelta(1)).timestamp() * 1000)


clock = lambda h: {"offset": h * 3600, "until": None, "after": None}
json.dump({
    "tasks": [{"name": "Send the photos to Ana", "done": True}, {"name": "Water the plants", "done": False}],
    "timers": [
        {"id": 1, "name": "Tea", "total": 720, "left": 720, "end": now + 431_000, "hue": "peach"},
        {"id": 2, "name": "Sourdough, second rise", "total": 5400, "left": 5400, "end": now + 1_900_000, "hue": "sky"},
        {"id": 3, "name": "", "total": 1500, "left": 1112, "end": 0, "hue": "green"}],
    "watch": {"start": 0, "elapsed": 323_400, "laps": [61_230, 119_870, 184_510, 241_020, 302_990]},
    "alarms": [
        {"id": 11, "name": "Gym", "minutes": 390, "days": [0, 2, 4], "on": True, "due": due(6, 30), "snooze": 0},
        {"id": 12, "name": "", "minutes": 450, "days": [0, 1, 2, 3, 4], "on": True, "due": due(7, 30), "snooze": 0},
        {"id": 13, "name": "Take the cake out of the freezer", "minutes": 1020, "days": [], "on": False, "due": 0, "snooze": 0}],
    "cities": [
        {"name": "Kyoto", "country": "Japan", "zone": "Asia/Tokyo", "lat": 35, "lon": 135.8, "clock": clock(9)},
        {"name": "San Francisco", "country": "United States", "zone": "America/Los_Angeles", "lat": 37.8, "lon": -122.4, "clock": clock(-8)},
        {"name": "Kathmandu", "country": "Nepal", "zone": "Asia/Kathmandu", "lat": 27.7, "lon": 85.3, "clock": clock(5.75)},
        {"name": "Reykjavik", "country": "Iceland", "zone": "Atlantic/Reykjavik", "lat": 64.1, "lon": -21.9, "clock": clock(0)}],
}, open(sys.argv[1], "w"))
