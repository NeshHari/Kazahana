// Enaga asks for a star: it comes flying out of the distance, lands on a small card and asks. When, and
// that it does so only once, is said in look/85-star.js, which loads this file for the few who see it.
globalThis.STAR = ({ Enaga, Spring, clock, make, sign, calm, hear, resized, tells, address, asked }) => {
	const canvas = make("canvas", { "aria-hidden": "true" }), title = make("h2", {}, "Do you have a star for me?"),
		says = make("p", {}, "I weigh eight grams and guard the lock. A star on GitHub helps other people find Kazahana.");
	const yes = make(
		"a", { class: "yes", href: address, target: "_blank", rel: "noopener", title: "Opens GitHub in a new tab" }, sign("star"),
		"Give Enaga a star"
	),
		no = make("button", { type: "button" }, "No, thanks");
	const small = make("small", {}, "I only ask once."), card = make("div", { class: "asks" }, title, says, yes, no, small),
		box = make("aside", { id: "star", "aria-label": "Enaga asks for a star" }, canvas, card);
	document.body.append(box);
	const bird = new Enaga(canvas, { size: 1, feet: [0.5, 0.8], mood: "open", bed: [60, 6, 0, 4] });
	const comes = new Spring(1, [0.6, 0.06], 0.001), x = new Spring(-innerWidth * 0.42, [1.9, 0], 0.5),
		y = new Spring(-innerHeight * 0.5, [2.1, 0], 0.5), near = new Spring(0.07, [2, 0.09], 0.002), FLAP = bird.s.flap.feel;
	const moves = [comes, x, y, near];
	// A hop is a throw: up at some speed, and down again by its weight. high, up: in its own size.
	let high = 0, up = 0, beats = 0;
	let flies = true, time = 0, gone = false, given = false, timers = [];
	const later = (f, ms) => timers.push(setTimeout(f, ms));
	const lands = () => {
		flies = false;
		bird.flight = 0;
		bird.s.flap.feel = FLAP;
		bird.s.flap.goal = 0;
		bird.s.press.speed -= 2.6;
		bird.s.tail.speed += 3;
		bird.is("awake");
	};
	const it = { advance(dt) {
		let on = false;
		for (const s of moves) on = s.advance(dt) || on;
		if (high || up) {
			up -= 9 * dt; high += up * dt; on = true;
			// It lands softly: its body gives, and swings back.
			if (high <= 0) { bird.s.press.speed += up * 1.7; bird.s.tail.speed -= up * 3; high = up = 0; bird.motion.wake(); }
		}
		if (beats > 0) { beats -= dt; if (beats <= 0) { bird.s.flap.feel = FLAP; bird.s.flap.goal = 0; bird.go(); } }
		if (flies || beats > 0) { time += dt; bird.s.flap.goal = -0.95 * Math.sin(38 * time); bird.motion.wake(); on = true; }
		if (flies) {
			if (!gone && Math.abs(y.value) < 3 && Math.abs(x.value) < 5) lands();
		}
		show();
		if (gone && y.value < -innerHeight) { end(); return false; }
		return on;
	} };
	const show = () => {
		card.style.transform = `translateY(${comes.value * (card.offsetHeight + 40)}px)`;
		canvas.style.transform = `translate(${x.value}px, ${y.value - high * canvas.clientWidth * 0.5}px) scale(${near.value})`;
	};
	const wake = () => {
		if (calm()) {
			for (const s of moves) s.jump();
			if (flies && !gone) lands();
			show();
			if (gone && box.isConnected) end();
		} else clock.add(it);
	};
	const end = () => {
		timers.forEach(clearTimeout);
		off();
		sized.disconnect();
		removeEventListener("pointermove", see);
		clock.all.delete(it);
		clock.all.delete(bird.motion);
		box.remove();
	};
	const leave = () => {
		if (gone) return;
		gone = flies = true;
		if (box.contains(document.activeElement)) document.querySelector("#foot .give")?.focus({ preventScroll: true });
		box.inert = true; bird.flight = 1; bird.s.flap.feel = [0.06, 0]; bird.is("open");
		comes.goal = 1;
		near.goal = 0.3;
		x.goal = -innerWidth * 0.4;
		y.goal = -innerHeight - 300;
		x.feel = [2, 0];
		y.feel = [1.7, 0];
		wake();
	};
	// While it waits it does what a small bird does, never the same twice in a row. Nobody there for a
	// while: it falls asleep, and then nothing is drawn any more.
	const any = (a, b) => a + Math.random() * (b - a), s = bird.s, eyes = (a, b) => { bird.eyes = [a, b]; bird.go(); };
	const jumps = (speed = 1.1) => { if (!high && !calm()) { up = speed; bird.motion.wake(); wake(); } };
	/** To another place on the card, in one hop. */
	const goes = to => { x.feel = [0.3, 0]; x.goal = to; jumps(); };
	/** Its wings open and beat for so long. */
	const flutters = long => { s.wide.goal = 0.8; s.flap.feel = [0.06, 0]; beats = long; bird.motion.wake(); wake(); };
	const beat = (n, ms, f) => { for (let i = 0; i < n; i++) later(() => f(i % 2 ? -1 : 1, i), i * ms); };
	const chirps = () => {
		const it = make("i", { "aria-hidden": "true", style: `--x:${x.value}px` }, sign("star"));
		box.append(it);
		later(() => it.remove(), 1500);
		s.pitch.speed -= 3;
		s.press.speed += 0.8;
		bird.motion.wake();
	};
	const wakes = () => { if (!over && !flies && !gone && bird.mood !== "asleep") bird.is("awake"); };
	const DOES = [
		// It looks to one side and to the other.
		() => { eyes(-1, any(-0.4, 0.1)); later(() => eyes(1, any(-0.4, 0.1)), any(550, 850)); later(() => eyes(0, 0), 1600); },
		// It tilts its head at the button.
		() => { bird.is("looking"); eyes(0.1, 0.9); later(wakes, 1500); },
		// It nods to it, twice.
		() => {
			eyes(0, 0.9);
			beat(2, 340, () => { s.pitch.speed += 8; s.press.speed -= 2; s.tuft.speed += 4; bird.motion.wake(); });
			later(() => eyes(0, 0), 1100);
		},
		// It shakes itself and is all fluffy.
		() => {
			s.bristle.speed += 14;
			s.tuft.speed += 9;
			near.speed += 1.1;
			wake();
			beat(6, 85, way => { s.yaw.speed += way * 13; s.roll.speed += way * 7; bird.motion.wake(); });
		},
		// It hops along the edge.
		() => {
			const to = canvas.clientWidth * any(0.15, 0.23) * (x.goal > 0 ? -1 : 1), from = x.goal;
			eyes(Math.sign(to), 0);
			beat(3, 330, (_, i) => goes(from + (to - from) * (i + 1) / 3));
			later(() => eyes(0, 0), 1200);
		},
		// It flutters up on the spot.
		() => { flutters(0.6); jumps(1.7); },
		// It dances: from one foot to the other.
		() => {
			bird.is("open");
			beat(6, 270, way => { s.roll.speed += way * 9; s.lean.speed += way * 2; jumps(0.85); });
			later(wakes, 1700);
		},
		// It chirps, and a small star comes out.
		() => { bird.is("open"); beat(2, 420, chirps); later(wakes, 1000); },
	];
	let last = 1, moved = performance.now(), over = false;
	const waits = ms => later(() => {
		if (gone || flies || document.hidden || calm()) { if (!gone && !calm()) waits(2000); return; }
		if (performance.now() - moved > 45000) { goes(0); later(() => { if (!gone) bird.is("asleep"); }, 500); return; }
		if (!over && bird.mood === "awake") {
			if (Math.random() < 0.35) bird.wink();
			else { let i; do i = Math.floor(Math.random() * DOES.length); while (i === last); last = i; DOES[i](); }
		}
		waits(any(1700, 3000));
	}, ms);

	/** Who comes back from GitHub is thanked. */
	const thanks = () => {
		if (document.hidden || gone) return;
		document.removeEventListener("visibilitychange", thanks);
		title.textContent = "Thank you!";
		says.textContent = "If you have not pressed it yet: the star button is near the top of the page on GitHub, once you are signed in.";
		yes.lastChild.data = "Open GitHub again";
		no.textContent = "Close";
		small.remove();
		box.classList.add("given");
		tells("Enaga says thank you");
		bird.is("open");
		flutters(0.7);
		jumps(1.7);
		later(() => { chirps(); jumps(); }, 850);
		later(chirps, 1250);
		later(() => { wakes(); waits(900); }, 1900);
		later(leave, 9000);
	};
	const see = e => {
		if (flies) return;
		const r = canvas.getBoundingClientRect(), asleep = bird.mood === "asleep";
		if (asleep && Math.hypot(e.clientX - r.x - r.width / 2, e.clientY - r.y - r.height / 2) > 260) return;
		moved = performance.now();
		if (asleep) { bird.is("awake"); waits(2600); }
		if (bird.mood === "awake") bird.look(e.clientX, e.clientY);
	};
	const tempts = () => {
		over = true;
		if (flies || given) return;
		goes(0);
		const r = yes.getBoundingClientRect();
		bird.is("looking");
		bird.look(r.x + r.width / 2, r.y);
	}, far = () => {
		over = false;
		if (!flies && bird.mood === "looking") bird.is("awake");
	};
	for (const e of ["pointerenter", "focus"]) yes.addEventListener(e, tempts);
	for (const e of ["pointerleave", "blur"]) yes.addEventListener(e, far);
	yes.addEventListener("click", () => {
		if (given) return;
		given = true; asked(); timers.forEach(clearTimeout);
		document.addEventListener("visibilitychange", thanks); later(thanks, 1200);
	});
	const ends = () => { asked(); leave(); };
	no.addEventListener("click", ends);
	box.addEventListener("keydown", e => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); ends(); } });
	addEventListener("pointermove", see, { passive: true });
	const fits = () => {
		bird.size = canvas.clientWidth / 376;
		bird.show();
		show();
	}, off = hear("look", () => bird.show()), sized = resized(fits);
	sized.observe(canvas); fits();
	bird.flight = 1; bird.s.flap.feel = [0.06, 0]; bird.is("open"); bird.s.wide.jump(1);
	comes.goal = x.goal = y.goal = 0; near.goal = 1; wake();
	later(() => tells("Enaga asks for a star on GitHub. The question is at the end of the page"), 900);
	// Who has had it before their eyes for a moment has been asked.
	later(asked, 4000); waits(3000);
	return leave;
};
