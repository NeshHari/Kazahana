// The bubbles of a strand on a screen of 1920x1080 as the items `effects` measures: at rest,
// where two of them run together, and where one tears, each all in one go. What is set is
// what Soap.qml sets.
//
//   node strand.mjs FOLDER OF THE PICTURES
import * as W from "../../../seseragi/water.mjs";
const pictures = process.argv[2], F = W.FOAM, H = 1080, items = [];
const face = (i, r) => `${pictures}/${i % 2 ? "garyu" : "nagisa"}-${r > 140 ? "large" : "small"}.png`;
function strand(goal, t, act = () => {}) {
	const f = W.foam(); f.count = 9; f.goal = 4; f.out = true;
	W.foamIn(f, 1920, H, H / 4, 0.0675 * H, 860, 8, 200, 34); W.foamThere(f);
	f.goal = goal; act(f); W.foamStep(f, t);
	return f;
}
function draw(name, f) {
	const parts = [], s = [0, 0, 0, 0, 0, 0, 0, 0];
	for (let i = f.from; i <= f.till; i++) {
		const b = W.foamAt(f, i); let far = b.r * 1.32 + 3;
		const side = to => {
			W.foamSide(f, b, to, s);
			far = Math.max(far, W.foamReach(s, i === (to < 0 ? f.from : f.till)) + 4);
			return [s.slice(0, 4), s.slice(4)];
		};
		const [back, backTo] = side(-1), [fore, foreTo] = side(1),
			hole = b.tear >= 0 && b.tear < F.tear ? 0.001 + 2.1 * b.tear / F.tear : 0, view = [0.5, 0.5, 0.3125, 0.5],
			beam = W.foamLight(f, b, 0.29, 0.49, [0, 0, 0]), dim = 0.35 * (1 - b.near);
		parts.push({
			name, at: [b.x - far, b.y - far], shader: "soap", size: [2, 2].map(k => Math.ceil(k * far)),
			with: { source: face(i, b.r), sourceBefore: face(i + 1, b.r), sourceAfter: face(i + 1, b.r), wall: face(0, 0) },
			set: {
				room: far, radius: b.r, dim, dimBefore: dim, dimAfter: dim, clearBefore: 0, clearAfter: 0, skin: 1, skinBefore: 1,
				skinAfter: 1, dark: 1, clear: b.empty, raw: 0, way: W.foamSwirl(b), wayBefore: W.foamSwirl(b), wayAfter: W.foamSwirl(b),
				only: [i === f.from ? 1 : 0, i === f.till ? 1 : 0], hole, view, viewBefore: view, viewAfter: view, beam, beamBefore: beam,
				beamAfter: beam, place: [b.x / 1920, b.y / H, 1 / 1920, 1 / H], glow: [0.94, 0.90, 0.78, 1], holeAt: [b.tearX, b.tearY],
				shape: [b.lx, b.ly, b.px, b.py].map(v => v * b.free), dent: [b.dx, b.dy, b.dent, 0], back, backTo, fore, foreTo,
				ink: [0.07, 0.07, 0.11, 1], drop: [0.07, 0.07, 0.11, 1] } });
		if (b.tear >= 0) for (let first = 0; first < F.drops; first += 4) {
			const four = [0, 1, 2, 3].map(k => W.foamDrop(first + k, b.tear, b.tearX, b.tearY, [0, 0, 0, 0, 0])), r = f.large,
				box = W.foamSpray(four);
			if (box[2] > box[0])
				parts.push({
					name, at: [b.x + box[0] * r, b.y + box[1] * r], shader: "spray",
					size: [Math.ceil((box[2] - box[0]) * r), Math.ceil((box[3] - box[1]) * r)], with: { source: face(i, r) },
					set: { box, first, pixel: 1 / r, has: 1, view, four: four.flatMap(d => d.slice(0, 4)), size: four.map(d => d[4]) }
				});
		}
	}
	// The large one is drawn last.
	parts.sort((a, b) => (a.set.radius ?? 1e9) - (b.set.radius ?? 1e9));
	items.push({ name, shader: "soap", size: [1920, H], set: {}, parts });
}
draw("strand", strand(4, 0));
draw("strand-runs", strand(5, 0.25));
draw("strand-torn", strand(4, 0.16, f => W.foamBurst(f, 4, -0.3, -0.3)));
draw("strand-drops", strand(4, 0.35, f => W.foamBurst(f, 4, -0.3, -0.3)));
console.log(JSON.stringify(items));
