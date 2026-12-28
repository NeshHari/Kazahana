#!/usr/bin/env python3
"""Writes made-up calendars into a test home, around today, for pictures and w-time.

    calendars.py DATA_HOME     the test home's ~/.local/share
"""
import datetime as dt
import sys
from pathlib import Path

data = Path(sys.argv[1])
today = dt.date.today()
monday = today - dt.timedelta(today.weekday())
day = lambda n: today + dt.timedelta(n)


def event(uid, title, start, end=None, *more):
    form = lambda t: f"TZID=Europe/Berlin:{t:%Y%m%dT%H%M%S}" if isinstance(t, dt.datetime) else f"VALUE=DATE:{t:%Y%m%d}"
    out = ["BEGIN:VEVENT", f"UID:{uid}", f"SUMMARY:{title}", f"DTSTART;{form(start)}"]
    if end:
        out.append(f"DTEND;{form(end)}")
    return "\r\n".join([*out, *more, "END:VEVENT"]) + "\r\n"


at = lambda d, h, m=0: dt.datetime.combine(d, dt.time(h, m))
wrap = lambda body, head="": f"BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{head}{body}END:VCALENDAR\r\n"


def folder(name, title, colour, events):
    d = data / "calendars" / "home" / name
    d.mkdir(parents=True, exist_ok=True)
    (d / "displayname").write_text(title)
    (d / "color").write_text(colour)
    for uid, body in events.items():
        (d / f"{uid}.ics").write_text(wrap(body), newline="")


work = {
    "standup": event("standup", "Stand-up", at(monday - dt.timedelta(28), 9, 30), at(monday - dt.timedelta(28), 9, 45), "RRULE:FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR", "LOCATION:https://meet.example.org/standup"),
    "review": event("review", "Design review", at(today, 14), at(today, 15, 30), "LOCATION:Room 4"),
    "one": event("one", "One to one with Mika", at(day(1), 11), at(day(1), 11, 30)),
    "plan": event("plan", "Plan the next quarter", at(day(6), 10), at(day(6), 12), "LOCATION:Library"),
    "retro": event("retro", "Look back", at(monday - dt.timedelta(10), 15), at(monday - dt.timedelta(10), 16), "RRULE:FREQ=WEEKLY;INTERVAL=2"),
}
family = {
    "dinner": event("dinner", "Dinner with Ana", at(today, 19, 30), at(today, 21, 30), "LOCATION:Luigi's\\, by the river"),
    "swim": event("swim", "Swimming", at(monday - dt.timedelta(19), 17), at(monday - dt.timedelta(19), 18), "RRULE:FREQ=WEEKLY", "LOCATION:Pool"),
    "trip": event("trip", "Trip to the mountains", day(9), day(13)),
    "birthday": event("birthday", "Ana's birthday", day(3).replace(year=1994) if (day(3).month, day(3).day) != (2, 29) else day(3), None, "RRULE:FREQ=YEARLY"),
}
folder("work", "Work", "#1badf8", work)
folder("family", "Family", "#ff9500", family)
days = "".join(event(f"h{i}", t, d) for i, (t, d) in enumerate([("Winter solstice", today), ("New moon", day(-13)), ("Full moon", day(2)), ("Half term", day(20))]))
(data / "calendars" / "days.ics").write_text(wrap(days, "X-WR-CALNAME:Sky and seasons\r\n"), newline="")
