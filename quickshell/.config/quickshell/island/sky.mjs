// Reads a forecast, without Qt, so that node can test it. A forecast is the output of
// "watari weather LAT LON": the reading now, the days from today on, and the hours from
// midnight on, as one array for each quantity.
//
// Local times of the place are kept as if they were UTC, so that nothing here depends on
// the time zone of this machine.

const HOUR = 3600000, DAY = 24 * HOUR;
const two = n => String(n).padStart(2, "0");
const names = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/** "2026-12-22T15:00" or "2026-12-22" as milliseconds, NaN if it is neither. */
export function read(text) {
	const m = /^(\d{4})-(\d\d)-(\d\d)(?:T(\d\d):(\d\d))?/.exec(text || "");
	return m ? Date.UTC(+m[1], m[2] - 1, +m[3], +(m[4] || 0), +(m[5] || 0)) : NaN;
}
export function clock(ms) { const d = new Date(ms); return isNaN(ms) ? "" : two(d.getUTCHours()) + ":" + two(d.getUTCMinutes()); }
export function weekday(ms) { return names[new Date(ms).getUTCDay()] || ""; }
/** The local time at the place. */
export function there(w, now) { return now + (w?.offset ?? 0) * 1000; }

/** Whether it has all the widget needs; an old or truncated one may not. */
export function whole(w) {
	return !!w && Array.isArray(w.days) && w.days.length > 0 && !!w.hours && !isNaN(read(w.hours.start))
		&& Array.isArray(w.hours.temperature) && w.hours.temperature.length > 0;
}

/**
 * A WMO weather code as a symbol, words, and how much cloud, rain, snow and fog to
 * draw (SkyScene.qml), 0 to 1.
 */
export function look(code, night = false) {
	const sky = (symbol, words, cover, more) => Object.assign({ symbol, words, cover, rain: 0, snow: 0, fog: 0, bolt: false }, more);
	if (code === 0) return sky(night ? "bedtime" : "sunny", "Clear", 0);
	if (code === 1) return sky(night ? "partly_cloudy_night" : "partly_cloudy_day", "Mostly clear", 0.25);
	if (code === 2) return sky(night ? "partly_cloudy_night" : "partly_cloudy_day", "Partly cloudy", 0.5);
	if (code === 3) return sky("cloud", "Overcast", 0.9);
	if (code === 45 || code === 48) return sky("foggy", code === 48 ? "Freezing fog" : "Fog", 0.55, { fog: 1 });
	if (code >= 51 && code <= 55) return sky("rainy_light", "Drizzle", 0.8, { rain: 0.35 });
	if (code === 56 || code === 57 || code === 66 || code === 67) return sky("weather_mix", "Freezing rain", 0.9, { rain: 0.5, snow: 0.3 });
	if (code === 61) return sky("rainy", "Light rain", 0.85, { rain: 0.5 });
	if (code === 63) return sky("rainy", "Rain", 0.95, { rain: 0.75 });
	if (code === 65) return sky("rainy_heavy", "Heavy rain", 1, { rain: 1 });
	if (code === 71 || code === 77) return sky("weather_snowy", "Light snow", 0.8, { snow: 0.5 });
	if (code === 73) return sky("weather_snowy", "Snow", 0.9, { snow: 0.75 });
	if (code === 75) return sky("weather_snowy", "Heavy snow", 1, { snow: 1 });
	if (code >= 80 && code <= 82)
		return sky(
			code === 82 ? "rainy_heavy" : "rainy", code === 82 ? "Heavy showers" : "Showers", code === 80 ? 0.65 : 0.85,
			{ rain: code === 82 ? 1 : 0.6 }
		);
	if (code === 85 || code === 86) return sky("weather_snowy", "Snow showers", 0.75, { snow: 0.7 });
	if (code >= 95) return sky("thunderstorm", code > 95 ? "Thunder and hail" : "Thunderstorm", 1, { rain: 0.85, bolt: true });
	return sky("cloud", "Cloudy", 0.6);
}

/** Hours from the start of the forecast to a local time. */
export function hourOf(w, ms) { return (ms - read(w.hours.start)) / HOUR; }
/** Hour i of the forecast, or null. A missing reading is null. */
export function hour(w, i) {
	const h = w?.hours, t = h?.temperature?.[i];
	if (t === undefined || t === null) return null;
	const of = name => h[name]?.[i] ?? null;
	const night = of("day") === null ? false : of("day") === 0;
	return {
		i, at: read(h.start) + i * HOUR, temperature: t, feels: of("feels") ?? t, humidity: of("humidity"), rain: of("rain"),
		amount: of("amount"), code: of("code") ?? 3, night,
		cloud: of("cloud"), wind: of("wind") ?? 0, direction: of("direction"), gusts: of("gusts"), uv: of("uv"), air: of("air") };
}
/** `count` hours from `from` on, without those that are missing. */
export function hours(w, from, count) {
	const out = [];
	for (let i = Math.max(0, from); i < from + count; i++) { const h = hour(w, i); if (h) out.push(h); }
	return out;
}
/** Today and the days after it, at most seven. */
export function days(w, now) {
	const today = Math.floor(there(w, now) / DAY) * DAY;
	const list = (w?.days ?? []).filter(d => read(d.date) >= today).slice(0, 7).map(
		d => Object.assign({ at: read(d.date), first: read(d.date) === today }, d)
	);
	// Of today only what is still to come: the rain of the morning is no news in the evening.
	if (list[0]?.first && whole(w)) {
		const from = Math.floor(hourOf(w, there(w, now))), left = hours(w, from, Math.round(hourOf(w, today + DAY)) - from);
		if (left.some(h => h.rain !== null)) list[0].rain = Math.max(...left.map(h => h.rain ?? 0));
		if (left.length) list[0].code = Math.max(...left.map(h => h.code));
	}
	return list;
}

const wet = h => h.code >= 51 && ((h.amount ?? 0) >= 0.1 || (h.rain ?? 0) >= 50);
const what = h => { const l = look(h.code); return l.bolt ? "Thunder" : l.snow > l.rain ? "Snow" : "Rain"; };

/** What is worth knowing, in short phrases, the most useful first. With `miles` the wind is in mph. */
export function say(w, now, miles = false) {
	if (!whole(w)) return [];
	const time = there(w, now), first = Math.floor(hourOf(w, time)), next = hours(w, first, 25), out = [];
	if (!next.length) return [];
	const when = h => {
		const d = Math.floor(h.at / DAY) - Math.floor(time / DAY);
		return d === 1 && h.at % DAY === 0 ? "midnight" : clock(h.at) + (d ? " tomorrow" : "");
	};
	// It may rain already in an hour that was forecast dry.
	const reading = present(w, now), falls = look(reading.code), wetNow = wet(next[0]) || falls.rain > 0 || falls.snow > 0;
	if (wetNow) {
		const dry = next.find((h, i) => i > 0 && !wet(h)), is = what(wet(next[0]) ? next[0] : reading);
		out.push(dry ? is + " until " + when(dry) : is + " for the next day");
	} else {
		// "Dry" only where no hour shows a chance of rain: below 5% none is shown.
		const rain = next.find(wet), most = next.reduce((a, h) => (h.rain ?? 0) > (a.rain ?? 0) ? h : a);
		out.push(
			rain ? what(rain) + " from " + when(rain) : (most.rain ?? 0) < 5 ? "Dry for the next 24 hours"
				: most.rain < 30 ? what(most) + " unlikely, at most " + Math.round(most.rain) + "%"
				: what(most) + " possible around " + when(most)
		);
	}
	const list = days(w, now), today = list[0], hourNow = new Date(time).getUTCHours();
	const compared = (a, b, then) => Math.abs(a - b) < 1.5 ? "About as warm as " + then
		: (Math.abs(a - b) >= 6 ? "Much " : "") + (a > b ? "warmer" : "colder") + " than " + then;
	const high = s => s.charAt(0).toUpperCase() + s.slice(1);
	const gust = next.slice(0, 13).reduce((a, h) => (h.gusts ?? 0) > (a?.gusts ?? 0) ? h : a, null);
	if (gust && gust.gusts >= 60) out.push("Gusts of " + (miles ? Math.round(gust.gusts / 1.609344) + " mph" : Math.round(gust.gusts) + " km/h") + " around " + when(gust));
	const strong = next.filter(h => (h.uv ?? 0) >= 5.5 && Math.floor(h.at / DAY) === Math.floor(time / DAY));
	if (strong.length) out.push("Strong sun until " + clock(strong[strong.length - 1].at + HOUR));
	const cold = next.find(h => h.night && h.temperature <= 0);
	if (cold && next[0].temperature > 1) out.push("Frost from " + when(cold));
	// In the evening, tomorrow is of more use.
	if (hourNow >= 18 && list[1] && list[1].at - today.at === DAY)
		out.push("Tomorrow " + compared(list[1].high, today.high, "today").replace(/^Much/, "much").replace(/^About/, "about"));
	else if (today?.first && w.yesterday && read(w.days[0].date) === today.at)
		out.push(high(compared(today.high, w.yesterday.high, "yesterday")));
	return out;
}

/**
 * Where the sun or the moon stands at an hour of the forecast. "part" is how far it
 * has come, 0 at its rise and 1 at its set; "day" is true for the sun; "light" is how
 * light it is, 0 to 1, in between at dawn and dusk.
 */
export function above(w, at) {
	const ms = read(w.hours.start) + at * HOUR, list = w.days, of = i => list[Math.max(0, Math.min(list.length - 1, i))];
	const today = Math.floor((ms - read(list[0].date)) / DAY), shift = n => (n - Math.max(0, Math.min(list.length - 1, n))) * DAY;
	const rise = n => read(of(n).sunrise) + shift(n), set = n => read(of(n).sunset) + shift(n);
	// In a northern June the sun of the day before may still be up after midnight.
	const i = set(today - 1) > rise(today - 1) && ms <= set(today - 1) ? today - 1 : today, d = of(i);
	const up = rise(i), down = set(i);
	// Near the poles, on days without a sunrise or sunset.
	if (!(down > up)) {
		const lit = !!hour(w, Math.floor(at)) && !hour(w, Math.floor(at)).night;
		return { day: lit, part: (at % 24 + 24) % 24 / 24, light: lit ? 1 : 0, rise: NaN, set: NaN, date: d };
	}
	const soft = 40 * 60000, near = x => Math.max(0, Math.min(1, (x + soft) / (2 * soft)));
	// Where the night is short, the dusk of one day reaches into the dawn of the next.
	const over = n => set(n) > rise(n) ? Math.min(near(ms - rise(n)), near(set(n) - ms)) : 0;
	const light = Math.max(over(i - 1), over(i), over(i + 1));
	if (ms >= up && ms <= down) return { day: true, part: (ms - up) / (down - up), light, rise: up, set: down };
	const from = ms < up ? set(i - 1) : down, to = ms < up ? up : rise(i + 1);
	return { day: false, part: to > from ? Math.max(0, Math.min(1, (ms - from) / (to - from))) : 0.5, light, rise: up, set: down };
}

/** The age of the moon, 0 new, 0.5 full, 1 new again, and its name. */
export function moon(ms) {
	const age = (((ms - Date.UTC(2000, 0, 6, 18, 14)) / DAY / 29.530588853) % 1 + 1) % 1;
	return {
		age,
		words: [
			"New moon", "Waxing crescent", "First quarter", "Waxing moon", "Full moon", "Waning moon", "Last quarter", "Waning crescent"
		][Math.round(age * 8) % 8]
	};
}

/** Where the wind comes from. */
export function compass(degrees) {
	return degrees === null || degrees === undefined ? ""
		: ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"][Math.round(degrees / 45) % 8];
}
/** What the value means, and the colour for it. */
export function ultraviolet(n) {
	return n < 2.5 ? ["Low", "green"] : n < 5.5 ? ["Moderate", "yellow"] : n < 7.5 ? ["High", "peach"] : n < 10.5 ? ["Very high", "red"]
		: ["Extreme", "mauve"];
}
export function air(n) {
	return n <= 20 ? ["Good", "green"] : n <= 40 ? ["Fair", "teal"] : n <= 60 ? ["Moderate", "yellow"] : n <= 80 ? ["Poor", "peach"]
		: n <= 100 ? ["Very poor", "red"] : ["Extremely poor", "mauve"];
}
export function damp(n) { return n < 30 ? "Dry" : n < 60 ? "Comfortable" : n < 80 ? "Humid" : "Very humid"; }

/** How long ago, for a forecast that is not fresh. */
export function ago(ms) {
	const m = Math.round(ms / 60000);
	return m < 60 ? Math.max(1, m) + " min ago"
		: m < 48 * 60 ? Math.round(m / 60) + (Math.round(m / 60) === 1 ? " hour ago" : " hours ago") : Math.round(m / 1440) + " days ago";
}
/** Identifies a place: its coordinates, rounded to a hundredth as they are sent. */
export function key(place) { return place ? Number(place.lat).toFixed(2) + "," + Number(place.lon).toFixed(2) : ""; }

/** The weather now: from the reading itself for 90 minutes, then from the hourly forecast. */
export function present(w, now) {
	if (!w) return null;
	const time = there(w, now),
		reading = {
			temperature: w.temperature, feels: w.feels, wind: w.wind, direction: w.direction ?? null, gusts: w.gusts ?? null,
			humidity: w.humidity ?? null, code: w.code, night: !!w.night
		};
	let from = reading, h = null;
	if (whole(w)) {
		h = hour(w, Math.floor(hourOf(w, time)));
		if (h && time - read(w.time) > 90 * 60000) from = h;
	}
	const l = look(from.code, from.night);
	return Object.assign(
		{}, h ?? {}, from,
		{
			i: h ? h.i : -1, at: h ? h.at : read(w.time), rain: h?.rain ?? null, uv: h?.uv ?? null, air: h?.air ?? null,
			amount: h?.amount ?? null, symbol: l.symbol, words: l.words, known: !!h || !whole(w)
		}
	);
}
