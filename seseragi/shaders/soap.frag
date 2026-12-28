#version 440
// One soap bubble with a picture in it, and its half of the necks to the bubble before and the
// one after. MOTION.md, "Bubbles", says how it is thought: two balls and the hollow between
// them are one body turned round one line, so every point of its skin has its true slope, and
// all the light goes by that.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	// Half the square it is drawn in, and the bubble's radius, in pixels.
	float room;
	float radius;
	float dim;
	float dimBefore;
	float dimAfter;
	float skin;
	float skinBefore;
	float skinAfter;
	float dark;
	// 1: without its picture.
	float clear;
	float clearBefore;
	float clearAfter;
	// How much of it is still what the pill is made of.
	float raw;
	// The film swirls by how far it has come.
	float way;
	float wayBefore;
	float wayAfter;
	// Seconds since the skin tore, or less than nothing, and how much of it the hole has passed.
	float hole;
	// The middle of what is seen of each picture, and how much of it, in shares.
	vec4 view;
	vec4 viewBefore;
	vec4 viewAfter;
	// The way the light comes from, and how strong the moon or the sun is here.
	vec3 beam;
	vec3 beamBefore;
	vec3 beamAfter;
	// Its middle on the wall and a pixel of it, in shares, and the colour of the light there.
	vec4 place;
	vec4 glow;
	vec2 holeAt;
	// 1: nobody draws the one before, or after: its neck and all of it is drawn here.
	vec2 only;
	// Drawn long (by twice its angle) and full in front (by three times).
	vec4 shape;
	// Where it is pressed, in radii, and how much.
	vec4 dent;
	// foamSide in water.mjs: before and after.
	vec4 back;
	vec4 backTo;
	vec4 fore;
	vec4 foreTo;
	vec4 ink;
	vec4 drop;
};
layout(binding = 1) uniform sampler2D source;
layout(binding = 2) uniform sampler2D sourceBefore;
layout(binding = 3) uniform sampler2D sourceAfter;
layout(binding = 4) uniform sampler2D wall;

// How far the rim is at this angle, in radii: round where a neck begins, so that the two of a
// pair agree about it.
float stiff(vec2 a, vec4 to, vec4 at) {
	if (at.x <= 0.0) return 0.0;
	float touch = at.y / length(at.yz);
	return smoothstep(touch - 1.3, touch, dot(a, to.xy));
}
// A place in the bubble, in radii, as the picture's place: seen through a thick ball. The
// middle is calm and a little enlarged, toward the rim the picture is drawn together.
vec2 lens(vec2 s, float more, float glass) {
	float z = sqrt(max(0.0, 1.0 - min(dot(s, s), 1.0)));
	return s * mix(1.0, 0.70 + (0.22 + more) * (1.0 - z) * (1.0 - z) + 0.08 * (1.0 - z), glass);
}
// Where a point of the neck lies in the world it belongs to: what is near the rim there runs
// together into the neck and out through it.
vec2 funnel(vec2 q, float r, vec2 axis, vec3 at, float wide) {
	vec2 side = vec2(-axis.y, axis.x);
	float x = dot(q, axis), y = dot(q, side), touch = r * at.y / length(at.yz);
	if (x <= touch) return q / r;
	float left = max(r - touch, 1.0), sx = touch + left * (1.0 - exp(-(x - touch) / left));
	sx = min(sx, 0.995 * r);
	return (axis * sx + side * (y / max(wide, 0.5)) * sqrt(r * r - sx * sx)) / r;
}
vec3 world(sampler2D from, vec2 s, vec4 view, float glass) {
	vec2 at = lens(s, 0.0, glass) * view.zw + view.xy;
	vec3 seen = texture(from, at).rgb;
	// Thick glass bends blue more than red: only toward the rim is it seen.
	float edge = smoothstep(0.62, 1.0, dot(s, s));
	if (edge > 0.0) {
		seen.r = mix(seen.r, texture(from, lens(s, -0.045, glass) * view.zw + view.xy).r, edge);
		seen.b = mix(seen.b, texture(from, lens(s, 0.055, glass) * view.zw + view.xy).b, edge);
	}
	return seen;
}
// The skin as a film of soap: light that comes back from its front and from its back meets
// itself, and what is left of each colour goes by how thick it is and how slanted the way
// through it. Thin above, as it drains, and drawn into bands where it has moved.
vec3 film(vec2 s, float z, float way) {
	vec2 w = s * vec2(1.3, 2.1) + vec2(way * 0.35, -way * 0.2);
	w += 0.42 * sin(w.yx * vec2(2.3, 1.9) + vec2(1.7 + way * 0.9, 0.4));
	w += 0.24 * sin(w.yx * vec2(4.1, 4.7) + vec2(0.3, 2.9 - way * 0.6));
	float thick = 430.0 + 170.0 * s.y + 120.0 * sin(w.x * 1.9 + w.y * 2.3) + 60.0 * sin(w.y * 5.3 - w.x * 1.1);
	float slant = sqrt(1.0 - (1.0 - z * z) / 1.77);
	vec3 turns = 4.0 * 3.14159 * 1.33 * max(thick, 40.0) * slant / vec3(640.0, 535.0, 445.0);
	vec3 all = 0.5 - 0.5 * cos(turns);
	return mix(vec3(dot(all, vec3(0.3, 0.55, 0.15))), all, 0.66);
}
// The light above, as the round skin draws it: a bow along the rim, widest where the light
// stands and running out to both sides, clear at its outer edge and soft inward.
float bow(vec2 n, vec2 to, float at, float wide) {
	float m = length(n), swell = smoothstep(0.12, 1.0, dot(n, to) / max(m, 1e-3));
	float d = (m - at + 0.05 * swell) / (wide * (0.12 + 0.88 * swell * swell));
	return exp(-d * d * (d > 0.0 ? 3.2 : 0.55)) * swell;
}

void main() {
	vec2 p = (qt_TexCoord0 * 2.0 - 1.0) * room;
	float r = radius, away = length(p), pixel = max(abs(dFdx(p.x)) + abs(dFdx(p.y)), 1e-4);
	vec2 a = away > 1e-3 ? p / away : vec2(1.0, 0.0);
	// Its own shape, but not where a neck begins.
	float give = (1.0 - stiff(a, back, backTo)) * (1.0 - stiff(a, fore, foreTo));
	vec2 two = vec2(a.x * a.x - a.y * a.y, 2.0 * a.x * a.y), three = vec2(a.x * two.x - a.y * two.y, a.x * two.y + a.y * two.x);
	float press = dent.z * exp(-dot(a - dent.xy, a - dent.xy) * 2.2) * smoothstep(0.2, 1.0, length(dent.xy));
	float rim = 1.0 + give * (dot(shape.xy, two) + dot(shape.zw, three) - 0.075 * press);
	vec2 q = p / rim;

	// Which neck this point lies in, if any: how far along it, beside it, and how wide it is here.
	vec4 to = fore; vec4 at = foreTo;
	float which = 1.0;
	if (backTo.x > 0.0 && (at.x <= 0.0 || dot(p, back.xy) > dot(p, fore.xy))) { to = back; at = backTo; which = -1.0; }
	bool neck = at.x > 0.0, ours = (which > 0.0 ? only.y : only.x) > 0.5;
	vec2 beside = vec2(-to.y, to.x);
	float x = dot(p, to.xy), y = dot(p, beside);
	float d = length(q) - r;
	vec2 s = q / r;
	vec3 n = vec3(s, sqrt(max(0.0, 1.0 - min(dot(s, s), 1.0))));
	float wide = r, deep = r;
	bool within = false;
	if (neck) {
		// Beyond here the other one draws. Both draw a hair of the seam, and the same. A few points
		// more are reckoned and thrown away: the pictures' sharpness goes by a point's neighbours.
		if (!ours && x > at.w + 4.0 * pixel) { fragColor = vec4(0.0); return; }
		float touch = r * at.y / length(at.yz), end = to.z - to.w * (to.z - at.y) / length(vec2(to.z - at.y, at.z));
		// The hollow's own edge, in the wedge between the two middles and its own.
		if (x > 0.0 && abs(y) * at.y < at.z * x && abs(y) * (to.z - at.y) < at.z * (to.z - x)) d = min(d, at.x - length(vec2(x - at.y, abs(y) - at.z)));
		else d = min(d, length(vec2(x - to.z, y)) - to.w);
		if (x > touch && x < end) {
			float c = x - at.y, up = sqrt(max(0.0, at.x * at.x - c * c));
			wide = at.z - up; within = true;
			float z = sqrt(max(0.0, wide * wide - y * y));
			// Turned round its line, the skin leans along it as its width changes.
			vec3 lean = normalize(vec3(-wide * c / max(up, 1e-3), y, z + 1e-3));
			n = vec3(to.xy * lean.x + beside * lean.y, lean.z);
		} else if (x >= end && length(vec2(x - to.z, y)) - to.w < length(q) - r) {
			vec2 o = (p - to.xy * to.z) / to.w;
			n = vec3(o, sqrt(max(0.0, 1.0 - min(dot(o, o), 1.0))));
		}
	}
	// At the first touch the hollow is narrow, and its skin turns round within a few points: that
	// crease is drawn soft, or it would be two hard lines.
	float calm = 0.0;
	if (neck && at.w < 9e3) {
		float crease = 1.0 - smoothstep(0.10, 0.45, at.x / min(r, to.w)), touch = r * at.y / length(at.yz);
		calm = crease * smoothstep(touch - 0.45 * at.z, touch, x) * (1.0 - smoothstep(0.7, 1.05, abs(y) / max(at.z - at.x, 1.0)));
		n.xy -= to.xy * dot(n.xy, to.xy) * calm;
		n.z = sqrt(max(0.0, 1.0 - min(dot(n.xy, n.xy), 1.0)));
	}
	n.xy *= min(1.0, 0.9999 / max(length(n.xy), 1e-4));
	n = normalize(n);

	float body = clamp(0.5 - d / pixel, 0.0, 1.0);
	// Its shadow, soft and below it, and in the middle of that the light it gathers.
	vec4 under = vec4(0.0);
	float all = raw < 1.0 ? 1.0 - raw : 0.0;
	if (body < 1.0) {
		float low = (length((p - vec2(0.05, 0.17) * r) * vec2(1.0, 1.04)) - r * 0.94) / r;
		float s1 = 1.0 - smoothstep(-0.34, 0.30, low);
		under = vec4(mix(vec3(0.0), ink.rgb * vec3(0.45, 0.42, 0.55), 1.0 - dark), 1.0) * s1 * s1 * mix(0.32, 0.62, dark) * all * skin * (1.0 - 0.7 * clear) * step(hole, 0.0);
	}
	if (d > 4.0 * pixel) { fragColor = under * qt_Opacity; return; }

	// Pressed, the skin gives like a cushion: a dimple that turns the light and the picture.
	if (dent.z != 0.0) {
		vec2 by = s - dent.xy;
		n = normalize(vec3(n.xy + by * dent.z * 2.5 * exp(-dot(by, by) * 7.0), n.z));
	}

	// The world in it, and in the seam the other one's too.
	vec2 spot = within || x > to.z && neck ? funnel(p, r, to.xy, at.xyz, wide) : s;
	if (dent.z != 0.0) spot += (s - dent.xy) * dent.z * 0.35 * exp(-dot(s - dent.xy, s - dent.xy) * 7.0);
	float gone = clear, less = dim, went = way, coat = skin;
	vec3 from = beam;
	vec3 seen = gone < 1.0 ? world(source, spot, view, skin) : vec3(0.0);
	if (neck && at.w < 9e3) {
		if (!within) wide = sqrt(max(1.0, r * r - x * x));
		// The one goes above and the other comes below it, in tongues.
		float half_ = 0.62 * wide + 4.0, across = y / max(wide, 1.0), t = (x - at.w) / half_ + 0.62 * sin(across * 2.4) + 0.24 * sin(across * 6.9);
		float other = smoothstep(-1.0, 1.0, t);
		if (other > 0.004) {
			vec2 there = funnel(p - to.xy * to.z, to.w, -to.xy, vec3(at.x, to.z - at.y, at.z), wide);
			vec3 theirs = which > 0.0 ? world(sourceAfter, there, viewAfter, skinAfter) : world(sourceBefore, there, viewBefore, skinBefore);
			seen = mix(seen, theirs, other);
			went = mix(went, which > 0.0 ? wayAfter : wayBefore, other);
			from = mix(from, which > 0.0 ? beamAfter : beamBefore, other);
			coat = mix(coat, which > 0.0 ? skinAfter : skinBefore, other);
			less = mix(less, which > 0.0 ? dimAfter : dimBefore, other);
			gone = mix(gone, which > 0.0 ? clearAfter : clearBefore, other);
		}
	}
	// It fills from the middle, as a drop of ink opens in water: round first, or it would begin
	// as a small star.
	if (gone > 0.0 && gone < 1.0) {
		float w = atan(spot.y, spot.x), wave = sin(w * 2.0 + way * 1.3) + 0.8 * sin(w * 3.0 - way * 2.0 + 1.0) + 0.5 * sin(w * 5.0 + way * 3.0);
		gone = 1.0 - smoothstep(-0.16, 0.16, (1.0 - gone) * 1.36 - 0.17 - length(spot) + 0.04 * smoothstep(0.0, 0.5, length(spot)) * wave * gone);
	}

	float k = 1.0 - n.z, steep = k * k;
	// The ball's own light and dark: bright above, deep toward the lower rim, and there the
	// light that went through it gathers.
	from.xy = normalize(from.xy);
	vec3 high = vec3(from.xy * 0.83, 0.56);
	float lit = dot(n, high);
	seen *= mix(1.0, 0.72 + 0.34 * smoothstep(-0.5, 0.9, lit), coat);
	seen *= 1.0 - 0.42 * smoothstep(0.45, 1.0, k) * coat;
	vec2 far = -from.xy;
	float gather = pow(max(0.0, dot(n.xy, far)), 5.0) * smoothstep(1.0, 0.72, length(n.xy)) * coat;
	seen += (seen * 1.1 + 0.05) * gather * (1.0 - seen);
	// A white picture leaves room for the light on the glass in front of it.
	seen *= 1.0 - 0.10 * coat * smoothstep(0.62, 1.0, dot(seen, vec3(0.30, 0.55, 0.15)));
	seen = mix(seen, ink.rgb, less);
	seen = mix(seen, drop.rgb, raw);

	// What the skin sends back: more the more it is slanted, in the colours of the film.
	vec3 hue = film(n.xy, n.z, went);
	float back_ = (0.028 + 0.50 * steep * k + 0.40 * steep * steep) * coat * all * (1.0 - 0.55 * less);
	vec3 sky = mix(vec3(0.62, 0.70, 0.86), vec3(1.0, 0.98, 0.95), smoothstep(-0.7, 0.8, dot(n.xy, from.xy)));
	vec3 shine = sky * hue * 1.25;

	// The light of this world. The wall says what colour it is, here and a little to where the
	// skin leans; the moon or the sun, where there is one, adds its own and gleams in the skin
	// itself, soft. The back of the skin sees all that turned over, and faintly.
	vec3 tint = texture(wall, clamp(place.xy + p * place.zw + n.xy * 0.14, 0.02, 0.98)).rgb;
	tint = mix(vec3(1.0), tint / max(max(tint.r, tint.g), max(tint.b, 0.12)), 0.45);
	vec3 sun = mix(vec3(1.0), glow.rgb, 0.65);
	float front = bow(n.xy, from.xy, 0.83, 0.15), rear = bow(n.xy, -from.xy, 0.74, 0.075);
	vec2 to_moon = n.xy - from.xy * 0.52 - vec2(-from.y, from.x) * 0.10 * sin(went);
	// Not in the neck: there the skin turns twice, and there would be two of it.
	float whole = neck ? 1.0 - smoothstep(0.55, 1.0, x * length(at.yz) / (r * at.y)) : 1.0;
	float moon = from.z * whole * (0.50 * exp(-dot(to_moon, to_moon) * 210.0) + 0.26 * exp(-dot(to_moon, to_moon) * 26.0));
	vec3 bright = mix(tint, sun, clamp(0.55 * from.z + moon, 0.0, 1.0));
	float glint = min(1.0, 0.66 * front + 0.20 * rear + moon) * (1.0 - calm) * coat * all * (1.0 - 0.6 * less);
	// The outermost line of it, where one looks along the skin.
	float line = smoothstep(0.80, 0.97, k) * (0.35 + 0.65 * smoothstep(-0.6, 0.9, dot(n.xy, from.xy))) * coat * all * (1.0 - 0.5 * less);

	float full = 1.0 - gone;
	vec3 col = seen * full * (1.0 - 0.7 * back_) + shine * back_;
	float solid = full + (1.0 - full) * back_ * 0.75;
	vec3 white = mix(bright, hue, 0.12);
	glint *= 1.0 - 0.38 * gone;
	col = mix(col, white, glint); solid = mix(solid, 1.0, glint);
	col += (hue * 0.5 + 0.5) * line * 0.5 * (1.0 - col); solid = max(solid, line * 0.6);
	vec4 result = vec4(min(col, 1.0), solid);

	// The hole: where it has been there is nothing, and its edge is a roll of all it took.
	if (hole > 0.0) {
		vec2 h = s - holeAt;
		float w = atan(h.y, h.x), l = max(length(h), 1e-3);
		// It runs unevenly, and what it took gathers in beads, more the farther it has come.
		float uneven = 0.5 * sin(w * 5.0 + 0.7) + 0.32 * sin(w * 11.0 + 2.1) + 0.18 * sin(w * 23.0 + 4.0);
		float roll = (0.013 + 0.013 * hole) * (1.0 + 0.55 * sin(w * 23.0 + 2.6) * min(hole, 1.0)), e = l - hole * (1.0 + 0.045 * uneven) - roll;
		float u = clamp(e / roll, -1.0, 1.0);
		// A thread of water, round, lit from where all is lit; behind it the skin is drawn into folds.
		vec3 round_ = vec3(h / l * u, sqrt(1.0 - u * u));
		float hot = pow(max(0.0, dot(round_, normalize(high + vec3(0.0, 0.0, 1.0)))), 26.0);
		result.rgb *= 1.0 + 0.22 * sin(w * 23.0 + 2.6) * exp(-e * 9.0) * step(roll, e);
		if (e < roll) {
			vec3 drawn = seen * (0.55 + 0.75 * max(0.0, dot(round_, high))) + 0.30 * (1.0 - round_.z) * hue;
			result = vec4(min(vec3(1.0), drawn + hot), 1.0);
		}
		result *= clamp((e + roll) * r / pixel, 0.0, 1.0);
	}
	fragColor = neck && !ours && x > at.w + 0.75 * pixel ? vec4(0.0) : (result * body + under * (1.0 - body * result.a)) * qt_Opacity;
}
