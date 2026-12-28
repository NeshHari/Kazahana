// The sounds of the page are Suikin's: what suikin/src/tests.rs asks of each is asked of the browser's
// samples too. Nothing is played: node --test site/suikin.test.mjs
import assert from "node:assert";
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { dirname } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { KINDS } from "../quickshell/.config/quickshell/island/sounds.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const score = execFileSync(
	"python3", ["-c", "import suikin; print(suikin.script())"],
	{ cwd: here, encoding: "utf8", env: { ...process.env, PYTHONDONTWRITEBYTECODE: "1" } }
);
const { SUIKIN, suikin } = new Function(score + readFileSync(`${here}/suikin.js`, "utf8") + "return { SUIKIN, suikin };")();
const RATES = [44100, 48000], decibel = p => 10 * Math.log10(p + 1e-20);

function fourier(re, im) {
	const n = re.length;
	for (let i = 1, j = 0; i < n; i++) {
		let bit = n >> 1;
		for (; j & bit; bit >>= 1) j ^= bit;
		j ^= bit;
		if (i < j) { [re[i], re[j]] = [re[j], re[i]]; [im[i], im[j]] = [im[j], im[i]]; }
	}
	for (let size = 2; size <= n; size *= 2) for (let from = 0; from < n; from += size) for (let k = 0; k < size / 2; k++) {
		const turn = -2 * Math.PI * k / size, c = Math.cos(turn), s = Math.sin(turn), a = from + k, b = a + size / 2;
		const x = re[b] * c - im[b] * s, y = re[b] * s + im[b] * c;
		re[b] = re[a] - x; im[b] = im[a] - y; re[a] += x; im[a] += y;
	}
}
/** The same measures as in suikin/src/tests.rs. */
function measure(v, rate) {
	const most = v.reduce((m, x) => Math.max(m, Math.abs(x)), 0), ms = rate / 1000, hill = [];
	for (let i = 0; i < v.length; i += Math.floor(ms / 2))
		hill.push(v.slice(Math.max(0, i - Math.floor(ms)), i + Math.floor(ms)).reduce((m, x) => Math.max(m, Math.abs(x)), 0));
	const n = Math.max(8192, 2 ** Math.ceil(Math.log2(v.length))), re = new Float64Array(n), im = new Float64Array(n);
	re.set(v);
	fourier(re, im);
	let whole = 0, centre = 0, low = 0, high = 0, body = 0, leap = 0;
	for (let k = 1; k < n / 2; k++) {
		const f = k * rate / n, p = re[k] ** 2 + im[k] ** 2;
		whole += p;
		centre += f * p;
		if (f < 200) low += p;
		if (f >= 4000) high += p;
		if (f >= 250 && f < 900) body += p;
	}
	for (let i = 1; i < v.length; i++) leap = Math.max(leap, Math.abs(v[i] - v[i - 1]));
	const first = share => hill.findIndex(h => h > share * most) / 2;
	return {
		long: hill.findLastIndex(h => h > 0.01 * most) / 2, attack: first(0.9) - first(0.1), peak: decibel(most ** 2),
		loud: suikin.level(v, rate), low: decibel(low / whole), hiss: decibel(high / whole), leap: decibel((leap / most) ** 2),
		centre: centre / whole, body: body / whole
	};
}
/** The dice of voice.rs. With the seeds of the tests there every sound is the one that is measured there. */
class Luck {
	constructor(seed) { this.s = BigInt.asUintN(64, BigInt(seed) * 0x9e3779b97f4a7c15n) | 1n; }
	next() {
		let s = this.s;
		s ^= BigInt.asUintN(64, s << 13n);
		s ^= s >> 7n;
		s ^= BigInt.asUintN(64, s << 17n);
		this.s = s;
		return Number(s >> 11n) / 2 ** 52 - 1;
	}
	between(a, b) { return a + (b - a) * (0.5 + 0.5 * this.next()); }
	seed() { this.next(); return new Luck(this.s | 2n); }
}
/** At the volume 1 before it grows, as `Engine::sound` in the tests there. */
const whole = 1 / 10 ** (SUIKIN.HAS.MORE / 20);
const sound = (set, name, rate, luck) => {
	const made = suikin.write(set, name, 0, luck), k = suikin.gain(set, name, 1, luck) * whole;
	return suikin.render(made, rate).samples.map(x => x * k);
};
/** Every sound four times, measured. */
const all = (set, rate) => {
	const luck = new Luck(rate);
	return suikin.names.map(name => [name, Array.from({ length: 4 }, () => measure(sound(set, name, rate, luck), rate))]);
};

test("every sound of the score is there, soft, round and as loud as it is written", () => {
	assert.equal(suikin.names.length, 24);
	for (const rate of RATES) for (const [set, [from, to], attack, body] of [
		["cream", [250, 1000], 1, 0.6], ["dew", [250, 1000], 1, 0.6], ["drop", [230, 1300], 3, 0]
	]) for (const [name, four] of all(set, rate)) for (const m of four) {
		const [short, long] = {
			release: [60, 220], splash: [600, 1250], notice: [250, 620], done: [250, 620], overview: [230, 520]
		}[name] ?? (name.startsWith("step") ? [80, 260] : [110, 460]);
		assert(
			m.long >= short && m.long < long && m.attack >= attack && m.peak < -14 && m.low < -14 && m.hiss < -45 && m.leap < -12
				&& m.centre >= from && m.centre < to && m.body >= body,
			`${set}/${name} at ${rate}: ${JSON.stringify(m)}`
		);
		assert(Math.abs(m.loud - SUIKIN.HAS.PRESS - suikin.loudness(name)) < 1.2, `${set}/${name}: ${m.loud}`);
	}
});
test("each step is higher than the one before", () => {
	for (const rate of RATES) for (const set of Object.keys(SUIKIN.SETS)) {
		const centre = all(set, rate).slice(0, 8).map(([, four]) => four.map(m => m.centre));
		for (let i = 1; i < centre.length; i++) assert(Math.max(...centre[i - 1]) < Math.min(...centre[i]), `${set}/step${i + 1}`);
	}
});
test("the bell has its notes and its length", () => {
	const v = suikin.render(suikin.write("", "bell"), 48000).samples;
	assert(Math.abs(v.length / 48000 - 5.2) < 0.01);
	const n = 8192, re = Float64Array.from(v.slice(0, n)), im = new Float64Array(n); fourier(re, im);
	let top = 1; for (let k = 1; k < n / 2; k++) if (re[k] ** 2 + im[k] ** 2 > re[top] ** 2 + im[top] ** 2) top = k;
	assert(Math.abs(top * 48000 / n - 523.25) < 6);
});
test("a list falls and rises by neighbours, and a held key gets rarer and softer", () => {
	const walk = ways => { const t = new suikin.Turns(); return ways.map((by, i) => t.walk(by, i * 100)); };
	assert.deepEqual(walk(new Array(12).fill(-1)), [6, 5, 4, 3, 2, 1, 2, 3, 4, 5, 6, 7]);
	assert.deepEqual(walk([-1, -1, -1, 1, 1, -1]), [6, 5, 4, 5, 6, 5]);
	const t = new suikin.Turns(), heard = [];
	for (let at = 0; at < 3000; at += 30) { const it = t.take(-1, at); if (it) heard.push([at, it.share]); }
	const late = heard.filter(([at]) => at >= 2000).length;
	assert(late >= 4 && late <= 6 && heard[0][1] === 1 && Math.abs(heard.at(-1)[1] - SUIKIN.HAS.SOFT) < 1e-9);
});
test("splashes in a row become ripples, and one by itself is whole", () => {
	const t = new suikin.Turns(), row = Array.from({ length: 12 }, (_, i) => t.row("splash", i * 535.7));
	assert(row[0].share === 1 && row.every((r, i) => !i || r.share <= row[i - 1].share && r.tired >= row[i - 1].tired));
	assert(row.slice(7).every(r => Math.abs(r.share - SUIKIN.HAS.RIPPLE) < 1e-9 && r.tired === 1));
	assert.equal(t.row("splash", 11 * 535.7 + SUIKIN.HAS.SPLASH - 1), null);
	assert.equal(t.row("burst", 11 * 535.7).share, 1);
	assert.equal(t.row("splash", 11 * 535.7 + 4400).share, 1);
});
test("in dew nothing slides", () => {
	for (const name of suikin.names) for (const p of suikin.write("dew", name).parts)
		assert(p.is === "Breath" || p.is === "Drop" && Math.abs(p.bend) * Math.exp(-0.01 / p.glide) < 0.03, `${name}: ${JSON.stringify(p)}`);
});
test("quick steps never cancel each other", () => {
	for (let run = 0; run < 10; run++) {
		const gap = 48 * 84, sum = new Float64Array(gap * 14), past = [];
		["step5", "step4", "step3", "step2"].concat(["step5", "step4", "step3", "step2"], ["step5", "step4", "step3", "step2"]).forEach((name, n) => {
			const at = n * gap, k = suikin.gain("cream", name, 1),
				made = suikin.render(
					suikin.write("cream", name), 48000, i => past.reduce((v, p) => v + (p.tone[at + i - p.at] ?? 0) * p.k, 0) / k
				);
			past.push({ at, k, tone: made.tone }); made.samples.forEach((x, i) => { if (at + i < sum.length) sum[at + i] += k * x; });
		});
		const most = Math.max(...sum.map(Math.abs)); let least = Infinity;
		// What one drop alone has left when the next one comes.
		const one = suikin.render(suikin.write("cream", "step5"), 48000).samples, loudest = v => Math.max(...v.map(Math.abs));
		const left = loudest(one.slice(gap - 192, gap)) / loudest(one);
		for (let i = gap; i < 12 * gap; i += 192) least = Math.min(least, Math.max(...sum.slice(i, i + 192).map(Math.abs)));
		assert(least > 0.4 * left * most, `${least / most}, and one alone ${left}`);
	}
});

test("the site only asks for sounds the desktop has", () => {
	const look = new URL("look/", import.meta.url),
		files = [new URL("heard.js", import.meta.url), ...readdirSync(look).filter(f => f.endsWith(".js")).map(f => new URL(f, look))];
	// The names in the first part of a call: play("on"), sound.play(open ? "open" : "close", pill).
	const asked = files.flatMap(
		f => [
			...readFileSync(f, "utf8").matchAll(/(?:\bsound\.|[^.\w])play\(([^,)]*(?:\([^)]*\)[^,)]*)*)/g)
		].flatMap(m => [...m[1].matchAll(/\? "(\w+)"|: "(\w+)"|^"(\w+)"/g)].map(n => n[1] ?? n[2] ?? n[3]))
	);
	assert.ok(asked.length > 8, "the calls are written in another way than this test reads them");
	for (const kind of asked) assert.ok(KINDS.includes(kind), `${kind} is not one of the desktop's`);
});
