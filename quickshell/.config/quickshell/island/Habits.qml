pragma Singleton

import QtQuick
import Quickshell

// The habits, at most six: { id, name, hue, days }. "days" are the days it was done, as
// numbers (words.mjs), kept for 800 days.
Singleton {
	id: root
	readonly property var all: Memory.data.habits ?? []
	readonly property int most: 6
	readonly property var hues: ["green", "sky", "peach", "mauve", "yellow", "pink"]
	property var before: []
	function keep(list) { before = [all, ...before].slice(0, 30); Memory.put("habits", list); }
	function takeBack(): bool {
		if (!before.length) return false;
		const last = before[0];
		before = before.slice(1);
		Memory.put("habits", last);
		return true;
	}

	function add(name: string): bool {
		const n = name.trim();
		if (!n || all.length >= most) return false;
		keep([
			...all,
			{
				id: Math.max(Date.now(), ...all.map(h => h.id + 1)), name: n, hue: hues.find(h => !all.some(x => x.hue === h)) ?? hues[0],
				days: []
			}
		]);
		return true;
	}
	function rename(id, name: string): bool {
		if (!name.trim()) return false;
		keep(all.map(h => h.id === id ? Object.assign({}, h, { name: name.trim() }) : h));
		return true;
	}
	function toss(id) { keep(all.filter(h => h.id !== id)); }
	function tick(id, day: int) {
		if (day > Day.today) return;
		const was = all.find(h => h.id === id)?.days.includes(day);
		keep(
			all.map(
				h => h.id !== id ? h
				: Object.assign(
					{}, h,
					{ days: h.days.includes(day) ? h.days.filter(d => d !== day) : [...h.days, day].filter(d => d > Day.today - 800) }
				)
			)
		);
		Sounds.ticked(!was, all.filter(h => !h.days.includes(day)).length);
	}
}
