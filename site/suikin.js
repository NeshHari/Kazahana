// Suikin in the browser: the samples of a sound, computed when somebody asks for it. The score and all
// numbers come from suikin/src through site/suikin.py (SUIKIN); here is what mixer.rs does with them.
const suikin = (() => {
	const { SETS, SOUNDS, STEPS, BEAT, BELL, DRIFT, HAS, notes } = SUIKIN;
	const TAU = 2 * Math.PI;
	const pole = (hz, rate) => 1 - Math.exp(-TAU * hz / rate);
	const rise = x => x >= 1 ? 1 : 0.5 - 0.5 * Math.cos(Math.PI * x);
	const fall = (seconds, rate) => Math.exp(-1 / (rate * seconds));
	/** Chance, and what gives always the middle, with a noise that is always the same: for the measure of loudness. */
	const chance = { next: () => 2 * Math.random() - 1, between: (a, b) => a + (b - a) * Math.random(), seed: () => chance };
	const middle = { next: () => 0, between: (a, b) => (a + b) / 2, seed() {
		let s = 2;
		return { next: () => 2 * (s = s * 16807 % 2147483647) / 2147483647 - 1 };
	} };
	const step = name => STEPS[/^step(\d)$/.exec(name)?.[1] - 1];
	const names = [...STEPS.map((_, i) => `step${i + 1}`), ...Object.keys(SOUNDS)];
	const loudness = name => name === BELL ? HAS.BELL_LOUD : SOUNDS[name] ?? HAS.STEP;

	/** One drop as the score asks for it: everything but its note is a share of what the voice says. */
	class Drip {
		constructor(note, loud) { Object.assign(this, { note, loud, of: { long: 1, wet: 1, bend: 1, slow: 1 } }); }
		with(more) { this.of = { ...this.of, ...more }; return this; }
		long(long) { return this.with({ long }); }
		wet(wet) { return this.with({ wet }); }
		dry() { return this.wet(0); }
		bend(bend) { return this.with({ bend }); }
		slow(slow) { return this.with({ slow }); }
	}
	/** The sheet a sound is written on. */
	class Sheet {
		constructor(v, luck, tired) {
			Object.assign(
				this, { v, luck, parts: [], deep: luck.between(...DRIFT.deep), long: luck.between(...DRIFT.long), wet: 1 - 0.6 * tired }
			);
		}
		put(at, loud, shape) { this.parts.push({ at, loud, ...shape }); }
		drip(at, { note, loud, of }) {
			const v = this.v, bend = Math.max(v.bend * this.deep * of.bend, HAS.LOW / note - 1), last = v.last * this.long * of.long;
			this.put(
				at, loud,
				{
					is: "Drop", note, bend, glide: v.glide * of.slow * Math.max(SUIKIN.PITCHES.A4 / note, 1), attack: v.attack * of.slow,
					last, second: v.second
				}
			);
			const after = v.after * this.luck.between(0.9, 1.15);
			if (v.wet * of.wet > 0)
				this.put(
					at + after, loud * v.wet * of.wet * this.wet,
					{
						is: "Drop", note: 2 * note, bend: -0.45 * this.deep * of.bend, glide: v.glide * 0.7, attack: v.attack * 0.7,
						last: v.last * 0.45, second: 0
					}
				);
			if (v.touch > 0) this.breath(at, loud * v.touch, v.dark, 0.0015, 0.004);
			if (v.air > 0) this.breath(at, loud * v.air, v.dark, v.attack, last * 0.6);
		}
		step(name) { return step(name); }
		near(note) { return note; }
		beat(beats, d) { this.drip(beats * BEAT, d); }
		breath(at, loud, below, attack, last) { this.put(at, loud, { is: "Breath", below, attack, last, luck: this.luck.seed() }); }
		pour(at, loud, long, low, high, peak) {
			this.put(
				at, loud,
				{ is: "Pour", luck: this.luck.seed(), long, low, high, peak, second: this.v.second, air: this.v.air, dark: this.v.dark }
			);
		}
	}
	/** What a sound is made of: its parts, above which height it is soft, and how much higher than written it is. */
	function write(set, name, tired = 0, luck = chance) {
		const v = SETS[set] ?? SETS.dew, sheet = new Sheet(v, luck, tired), tune = 2 ** (DRIFT.cents * luck.next() / 1200);
		notes(sheet, name, (note, loud) => new Drip(note, loud));
		return name === BELL ? { parts: sheet.parts, soft: Infinity, tune: 1 }
			: { parts: sheet.parts, soft: v.soft * (1 - 0.3 * tired), tune };
	}

	const PACE = 16;
	/** Adds one part to `sum`, from sample `from` on. `under(i)` is what sounds already at sample i of the part. */
	function part(p, tune, rate, sum, tone, from, under) {
		const long = p.is === "Pour" ? p.long : p.attack + (p.is === "Drop" ? 8 : 7) * p.last, of = Math.floor(long * rate);
		if (p.is === "Drop") {
			const by = TAU * p.note * tune / rate, glide = fall(p.glide, rate) ** PACE, attack = p.attack * rate,
				falls = fall(p.last, rate);
			// A new drop starts in step with what still sounds, or the two would cancel each other for a moment.
			let across = 0, along = 0;
			for (let i = 0, turn = 0, b = p.bend, pace = 0, n = Math.min(of, Math.floor(HAS.JOIN * rate)); i < n; i++) {
				if (i % PACE === 0) { pace = by * (1 + b); b *= glide; }
				turn += pace;
				const v = under(i) * rise(i / attack);
				across += v * Math.cos(turn); along += v * Math.sin(turn);
			}
			let turn = Math.atan2(across, along), b = p.bend, now = 1, pace = 0;
			for (let i = 0; i < of; i++) {
				if (i % PACE === 0) { pace = by * (1 + b); b *= glide; }
				turn += pace;
				const v = p.loud * now * (i < attack ? rise(i / attack) : 1) * (Math.sin(turn) + p.second * now * Math.sin(2 * turn));
				sum[from + i] += v; tone[from + i] += v; now *= falls;
			}
		} else if (p.is === "Breath") {
			const a = pole(p.below, rate), even = 1 / Math.sqrt(a), attack = p.attack * rate, falls = fall(p.last, rate);
			let x = 0, y = 0, z = 0, now = 1;
			for (let i = 0; i < of; i++) {
				x += a * (p.luck.next() - x); y += a * (x - y); z += a * (y - z);
				sum[from + i] += p.loud * now * (i < attack ? rise(i / attack) : 1) * z * even; now *= falls;
			}
		} else {
			const by = TAU * p.low * tune / rate, way = Math.log(p.high / p.low), bow = Math.log(0.5) / Math.log(p.peak),
				a = pole(p.dark, rate);
			let turn = 0, pace = 0, s = 0;
			for (let i = 0; i < of; i++) {
				const x = i / of;
				if (i % PACE === 0) pace = by * Math.exp(way * rise(x * 1.35));
				turn += pace; s += a * (p.luck.next() - s);
				const v = p.loud * Math.sin(Math.PI * x ** bow) ** 2 * (Math.sin(turn) + p.second * Math.sin(2 * turn) + 1.5 * p.air * s);
				sum[from + i] += v; tone[from + i] += v;
			}
		}
	}
	/** All samples of a sound before its loudness. `others(i)` is what is heard besides, beside a gain of 1 here. */
	function render({ parts, soft, tune }, rate, others = () => 0) {
		const all = parts.map((p, i) => ({ ...p, i, from: Math.ceil(p.at * rate) })).sort((a, b) => a.at - b.at || a.i - b.i);
		const end = Math.max(
			...all.map(p => p.from + Math.floor((p.is === "Pour" ? p.long : p.attack + (p.is === "Drop" ? 8 : 7) * p.last) * rate))
		)
			+ Math.ceil(HAS.TAIL * rate);
		const sum = new Float64Array(end), tone = new Float64Array(end);
		for (const p of all) part(p, tune, rate, sum, tone, p.from, i => tone[p.from + i] + others(p.from + i));
		// Twice below `soft`, and once above 120 Hz.
		const a = pole(soft, rate), low = pole(120, rate); let s = 0, t = 0, b = 0;
		for (let i = 0; i < end; i++) { s += a * (sum[i] - s); t += a * (s - t); b += low * (t - b); sum[i] = t - b; }
		return { samples: sum, tone };
	}
	/** How loud it is to an ear: its A-weighted energy over a tenth of a second, in dB. */
	function level(v, rate) {
		const low = [20.6, 20.6, 107.7, 737.9].map(hz => [pole(hz, rate), 0]), high = [12194, 12194].map(hz => [pole(hz, rate), 0]);
		let sum = 0;
		for (let x of v) {
			for (const f of low) { f[1] += f[0] * (x - f[1]); x -= f[1]; }
			for (const f of high) { f[1] += f[0] * (x - f[1]); x = f[1]; }
			sum += (1.336 * x) ** 2;
		}
		return 10 * Math.log10(sum / (rate / 10) + 1e-20);
	}
	const levels = new Map();
	/** What a sound has to be multiplied by, to be as loud as the score says. */
	function gain(set, name, volume, luck = chance) {
		const key = set + "/" + name;
		if (!levels.has(key)) levels.set(key, level(render(write(set, name, 0, middle), 48000).samples, 48000));
		const over = Math.max(0, (volume - HAS.USUAL) / (1 - HAS.USUAL)),
			loud = name === BELL ? volume : volume * 10 ** (HAS.MORE * over ** 1.5 / 20);
		return loud * 10 ** ((HAS.PRESS + loudness(name) + luck.between(-0.5, 0.5) - levels.get(key)) / 20);
	}
	/** Below 1 whatever adds up, bent softly. */
	const below = v => {
		const over = Math.abs(v) - HAS.ROOM, left = 1 - HAS.ROOM;
		return over <= 0 ? v : Math.sign(v) * (HAS.ROOM + left * Math.tanh(over / left));
	};

	/** Which step of the scale comes next, and how soft it is: turns.rs. Times in milliseconds. */
	class Turns {
		constructor() { Object.assign(this, { asked: -Infinity, heard: -Infinity, tired: 0, note: null, rows: {} }); }
		take(by, now) {
			const since = now - this.asked, gap = now - this.heard; this.asked = now;
			if (gap < HAS.SAME + (HAS.SLOW - HAS.SAME) * this.tired / HAS.TIRED) return null;
			this.tired = since >= HAS.REST ? 0 : since < HAS.QUICK ? Math.min(this.tired + 1, HAS.TIRED) : Math.max(this.tired - 1, 0);
			this.heard = now;
			const tired = this.tired / HAS.TIRED;
			return { name: "step" + this.walk(by, now), tired, share: 1 - (1 - HAS.SOFT) * tired };
		}
		/** Splashes, and bubbles that burst: each soon after another is softer and darker, and what comes too soon is left out. */
		row(kind, now) {
			const r = this.rows[kind] ??= { asked: -Infinity, heard: -Infinity, tired: 0 }, since = now - r.asked; r.asked = now;
			if (now - r.heard < HAS.SPLASH) return null;
			r.tired = since >= HAS.CALM ? 0 : since < HAS.ROW ? Math.min(r.tired + 1, HAS.TIRED) : Math.max(r.tired - 1, 0);
			r.heard = now;
			const tired = r.tired / HAS.TIRED;
			return { name: kind, tired, share: 1 - (1 - HAS.RIPPLE) * tired };
		}
		/** Down a list the notes fall, up they rise, always to the neighbour. At an end of the scale the line turns. */
		walk(by, now) {
			const n = this.note;
			if (n && now - n.at < HAS.BREATH) {
				const way = n.turned ? -by : by, over = n.step + way < 1 || n.step + way > STEPS.length;
				this.note = { step: n.step + (over ? -way : way), at: now, turned: n.turned !== over };
			} else this.note = { step: HAS.MIDDLE - by, at: now, turned: false };
			return this.note.step;
		}
	}

	let speaker, out, muted = false, playing = [];
	/** Quiet at once, also what sounds just now. */
	function mute(is) { muted = is; out?.gain.setTargetAtTime(is ? 0 : 1, speaker.currentTime, 0.008); }
	/** Plays it. Only ever called from a click or a key: no page makes a sound by itself. `side` is from -1, left, to 1. */
	function play(set, name, { volume = 0.8, share = 1, tired = 0, side = 0, later = 0 } = {}) {
		if (!speaker) {
			speaker = new AudioContext({ latencyHint: "interactive" });
			out = speaker.createGain();
			out.gain.value = muted ? 0 : 1;
			out.connect(speaker.destination);
		}
		if (speaker.state === "suspended") speaker.resume();
		const began = performance.now(), rate = speaker.sampleRate, at = Math.ceil((speaker.currentTime + 0.012 + later) * rate),
			loud = gain(set, name, volume) * share;
		playing = playing.filter(p => p.at + p.tone.length > speaker.currentTime * rate);
		const past = playing, made = render(write(set, name, tired), rate, i => {
			let v = 0;
			for (const p of past) v += (p.tone[at + i - p.at] ?? 0) * p.loud;
			return v / loud;
		});
		playing.push({ at, tone: made.tone, loud });
		const buffer = speaker.createBuffer(2, made.samples.length, rate),
			sides = [loud * (1 - Math.max(side, 0)), loud * (1 + Math.min(side, 0))];
		sides.forEach((s, c) => {
			const to = buffer.getChannelData(c);
			for (let i = 0; i < to.length; i++) to[i] = below(s * made.samples[i]);
		});
		const source = speaker.createBufferSource(); source.buffer = buffer; source.connect(out); source.start(at / rate);
		return { samples: made.samples, rate, took: performance.now() - began, starts: at / rate, now: () => speaker.currentTime };
	}
	return { names, write, render, level, gain, loudness, Turns, play, mute, step, below };
})();
