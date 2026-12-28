// Three drops to pull apart, for Seseragi's page: they move, run together and tear with the desktop's own
// sums (seseragi/water.mjs). What it needs of the page comes from the piece in look/70-pieces.js.
globalThis.FLUID = (el, { Water, Spring, DROPS, clock, make, fill, foot, button, answer, wayOf, tells, resized, hear, token, calm, clamp }) => {
	// How large each is, where it lies as a share of the area, and where from the middle when they are
	// together. Sizes and the last are in heights of the area, or less where it is narrow.
	const SIZES = [0.27, 0.19, 0.135], HOMES = [[0.22, 0.56], [0.6, 0.34], [0.86, 0.7]],
		CLOSE = [[-0.16, 0.02], [0.18, -0.08], [0.32, 0.18]], F = Water.FOAM;
	const canvas = make("canvas", { "aria-hidden": "true" }),
		box = make(
			"div",
			{
				class: "pool tall live", role: "group", tabindex: "0",
				"aria-label": "Three drops of a thick liquid. The arrows move one, Space chooses the next, Enter lets them run together or pulls them apart"
			},
			canvas
		);
	const drops = SIZES.map(() => ({ x: new Spring(0, "flow", 0.2), y: new Spring(0, "flow", 0.2), s: Water.wobble(), r: 1, free: 1 }));
	const necks = [[0, 1], [0, 2], [1, 2]].map(
		([a, b]) => ({ a: drops[a], b: drops[b], on: false, h: 0, v: 0, tips: [0, 0], speeds: [0, 0], long: 1, R: 0, x: 0, y: 0, D: 1 })
	);
	let W = 1, H = 1, at = 0, held = null, timer;
	const send = (d, x, y, feel = [0.8, 0.06]) => {
		d.x.feel = d.y.feel = feel;
		d.x.goal = clamp(x, d.r, W - d.r);
		d.y.goal = clamp(y, d.r, H - d.r);
		wake();
	};
	const joined = () => necks.some(n => n.on);
	/** On a wide page they stay near each other, in the middle. */
	const wide = () => Math.min(W, 2 * H), across = x => W / 2 + (x - 0.5) * wide();
	const size = () => Math.min(H, 0.56 * W), home = i => [across(HOMES[i][0]), HOMES[i][1] * H],
		close = i => [W / 2 + CLOSE[i][0] * size(), H / 2 + CLOSE[i][1] * size()];

	/** The liquid between two, as between the bubbles of a strand (foamNecks in seseragi/water.mjs). */
	const joins = (n, dt) => {
		const { a, b } = n, D = n.D = Math.max(1, Math.hypot(b.x.value - a.x.value, b.y.value - a.y.value)), gap = D - a.r - b.r,
			least = Math.min(a.r, b.r), holds = F.holds[1] * drops[0].r * 1.6;
		if (!n.on && gap < 0) { n.on = true; n.h = n.v = 0; n.tips = [0, 0]; }
		if (n.on) {
			const part = clamp(gap / holds, 0, 1), goal = F.neck * least * (1 - part * part), feel = goal > n.h ? F.thick : F.thins;
			[n.h, n.v] = Water.step(n.h, n.v, goal, ...feel, dt);
			const A = (D * D + a.r * a.r - b.r * b.r) / (2 * D),
				h = Math.min(0.96 * least, Math.max(n.h, 1.22 * Math.sqrt(Math.max(0, a.r * a.r - A * A))));
			Water.foamHollow(a.r, b.r, D, h, n);
			for (const d of [a, b]) d.free = Math.min(d.free, 1 - 0.85 * Math.min(1, h / (0.4 * d.r)));
			if (part >= 1 || gap > 0 && h < F.thin * least) {
				n.on = false;
				n.tips = [Math.max(0, n.x - a.r), Math.max(0, D - n.x - b.r)];
				n.speeds = [0, 0];
				n.long = Math.max(...n.tips, 1);
			}
			return Math.abs(goal - n.h) > 0.2 || Math.abs(n.v) > 2;
		}
		n.tips.forEach((t, i) => {
			const [v, s] = Water.step(t, n.speeds[i], 0, ...F.ends, dt);
			n.tips[i] = Math.max(0, v);
			n.speeds[i] = s;
		});
		return Math.max(...n.tips) > 0.25;
	};
	/** The hollow that joins two circles: from a, along (c, s) to one of radius r, D away. It turns the
	 *  same way as the circles, or where they overlap there would be a hole. */
	const bridge = (path, a, c, s, { D, R, x, y }, r) => {
		const from = Math.atan2(y, x), to = Math.atan2(y, x - D), turn = Math.atan2(s, c),
			put = (u, v) => [a.x.value + u * c - v * s, a.y.value + u * s + v * c];
		path.moveTo(...put(a.r * Math.cos(from), -a.r * Math.sin(from)));
		path.arc(...put(x, -y), R, turn - from - Math.PI, turn - to - Math.PI, true);
		path.lineTo(...put(D + r * Math.cos(to), r * Math.sin(to)));
		path.arc(...put(x, y), R, turn + to + Math.PI, turn + from + Math.PI, true);
		path.closePath();
	};
	const show = () => {
		const says = joined() ? "Pull them apart" : "Let them run together"; if (run.textContent !== says) run.textContent = says;
		const dots = Math.min(2, devicePixelRatio || 1), on = canvas.getContext("2d"), w = Math.round(W * dots),
			h = Math.round(H * dots), path = new Path2D(), lead = token("lead");
		if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
		on.setTransform(dots, 0, 0, dots, 0, 0); on.clearRect(0, 0, W, H);
		const round = d => {
			const p = new Path2D();
			for (let i = 0; i < 90; i++) {
				const a = i / 45 * Math.PI, r = d.r * (1 + (Water.wobbleRim(d.s, a) - 1) * d.free);
				p[i ? "lineTo" : "moveTo"](
					d.x.value + d.s[0] * d.r * d.free + r * Math.cos(a), d.y.value + d.s[1] * d.r * d.free + r * Math.sin(a)
				);
			}
			p.closePath();
			return p;
		};
		const rims = drops.map(round); for (const p of rims) path.addPath(p);
		for (const n of necks) {
			const c = (n.b.x.value - n.a.x.value) / n.D, s = (n.b.y.value - n.a.y.value) / n.D;
			if (n.on) { if (n.D > Math.abs(n.a.r - n.b.r) + 2) bridge(path, n.a, c, s, n, n.b.r); continue; }
			// A torn end: a small ball at its tip, which gets thicker as it is drawn in.
			n.tips.forEach((t, i) => {
				if (t < 0.25) return;
				const d = i ? n.b : n.a, way = i ? -1 : 1,
					tip = Math.min(0.55 * t, Math.max(1.2, d.r * (0.02 + 0.2 * (1 - t / n.long)))), D = d.r + t - tip, end = new Path2D();
				bridge(end, d, way * c, way * s, Water.foamHollow(d.r, tip, D, tip * 0.97, {}), tip);
				end.moveTo(d.x.value + way * c * D + tip, d.y.value + way * s * D);
				end.arc(d.x.value + way * c * D, d.y.value + way * s * D, tip, 0, 7);
				path.addPath(end);
			});
		}
		const fill = on.createLinearGradient(0, 0, W, H); fill.addColorStop(0.15, lead); fill.addColorStop(0.95, token("with"));
		on.fillStyle = fill;
		on.shadowColor = "rgb(0 0 0 / 0.3)";
		on.shadowBlur = 26 * dots;
		on.shadowOffsetY = 9 * dots;
		on.fill(path);
		on.shadowColor = "transparent";
		// The light comes from the upper left, and each has its own.
		drops.forEach((d, i) => {
			const x = d.x.value, y = d.y.value, r = d.r,
				light = on.createRadialGradient(x - 0.36 * r, y - 0.42 * r, 0, x - 0.2 * r, y - 0.24 * r, 0.95 * r);
			light.addColorStop(0, "rgb(255 255 255 / 0.62)");
			light.addColorStop(0.35, "rgb(255 255 255 / 0.2)");
			light.addColorStop(1, "rgb(255 255 255 / 0)");
			on.fillStyle = light; on.fill(rims[i]);
			if (i === at && box.matches(":focus-visible")) { on.strokeStyle = token("ink"); on.lineWidth = 3; on.stroke(rims[i]); }
		});
	};
	const it = { advance(dt) {
		let on = false;
		for (const d of drops) {
			d.free = 1;
			if (d !== held) { on = d.x.advance(dt) || on; on = d.y.advance(dt) || on; }
			Water.wobbleStep(d.s, d.x.speed, d.y.speed, dt); on = !Water.wobbleStill(d.s) || on;
		}
		for (const n of necks) on = joins(n, dt) || on;
		show();
		return on || !!held;
	} };
	const wake = () => {
		if (!calm()) { clock.add(it); return; }
		for (const d of drops) { d.x.jump(); d.y.jump(); Water.wobbleRound(d.s); d.free = 1; }
		for (const n of necks) { joins(n, 9); n.tips = [0, 0]; }
		show();
	};
	const acts = {
		go(e) { const d = drops[at], [x, y] = wayOf(e); send(d, d.x.goal + 0.16 * wide() * x, d.y.goal + 0.24 * H * y); },
		next() { at = (at + 1) % drops.length; tells(`Drop ${at + 1} of ${drops.length}`); show(); },
		both() {
			clearTimeout(timer);
			const to = joined() ? home : close;
			drops.forEach((d, i) => send(d, ...to(i), [0.8 + 0.12 * i, 0.06]));
		},
	};
	const run = button("Let them run together", () => acts.both());
	box.addEventListener("keydown", e => { clearTimeout(timer); answer(DROPS, e, acts); });
	box.addEventListener("focus", show); box.addEventListener("blur", show);
	box.addEventListener("pointerdown", e => {
		if (e.button) return;
		clearTimeout(timer);
		const r = box.getBoundingClientRect(), now = () => performance.now() / 1000, place = e => [e.clientX - r.x, e.clientY - r.y],
			[x, y] = place(e), far = d => Math.hypot(x - d.x.value, y - d.y.value) - d.r;
		const d = [...drops].sort((a, b) => far(a) - far(b))[0]; at = drops.indexOf(d);
		if (far(d) > 6 || calm()) { send(d, x, y); return; }
		const off = [d.x.value - x, d.y.value - y], hands = [Water.hand(), Water.hand()], axes = [d.x, d.y];
		held = d; box.setPointerCapture(e.pointerId); wake();
		const move = e => place(e).forEach((v, i) => {
			const high = [W, H][i];
			Water.touched(hands[i], v, now());
			axes[i].jump(Water.between(v + off[i], d.r, high - d.r, d.r * 0.5));
			axes[i].speed = Water.handSpeed(hands[i], now());
		});
		// A hand that rests sends nothing: the drop hears of it here.
		const rests = setInterval(() => axes.forEach((a, i) => { a.speed = Water.handSpeed(hands[i], now()); }), 30);
		const end = () => {
			clearInterval(rests); held = null; box.removeEventListener("pointermove", move);
			for (const k of ["pointerup", "pointercancel"]) box.removeEventListener(k, end);
			const v = hands.map(h => Water.handSpeed(h, now())); d.x.speed = v[0]; d.y.speed = v[1];
			send(d, d.x.value + Water.glide(v[0]), d.y.value + Water.glide(v[1]));
		};
		move(e); box.addEventListener("pointermove", move);
		for (const k of ["pointerup", "pointercancel"]) box.addEventListener(k, end);
	});
	fill(el, box, make("div", { class: "row" }, run), foot(DROPS, acts));
	const sized = resized(() => {
		const w = W, h = H; W = canvas.clientWidth || 1; H = canvas.clientHeight || 1;
		drops.forEach((d, i) => {
			d.r = SIZES[i] * size();
			if (w === 1) {
				const [x, y] = home(i);
				d.x.jump(x);
				d.y.jump(y);
			} else {
				d.x.jump(d.x.goal * W / w);
				d.y.jump(d.y.goal * H / h);
			}
		});
		wake();
	}); sized.observe(canvas);
	// Once, when it comes into sight, they do it by themselves.
	const seen = new IntersectionObserver(([s]) => {
		if (s.isIntersecting) {
			seen.disconnect();
			if (!calm()) timer = setTimeout(() => { acts.both(); timer = setTimeout(() => acts.both(), 1700); }, 700);
		}
	}, { threshold: 0.6 });
	seen.observe(box);
	const off = hear("look", show);
	return () => { clearTimeout(timer); off(); sized.disconnect(); seen.disconnect(); clock.all.delete(it); };
};
