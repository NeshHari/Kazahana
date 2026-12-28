#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float depth;
	float dim;
	float part;
	float had;
	float bend;
	float ratio;
	// One height of the screen in the row of slopes (effects/Rings.qml).
	float pace;
	float echo;
	float split;
	vec2 at;
	vec2 beforeFit;
	vec2 afterFit;
	vec4 ground;
	float softHad;
	// Out of a bubble (Ripple.burst): 0 is the drop that falls, as before.
	float burst;
	// 1: the one before is inside, and is drawn back in.
	float turned;
	// How far out of focus the inside is by now, as a share of the outside.
	float sink;
	// A dot of the screen, in heights of it.
	float speck;
	// The bubble's middle, its radius, and where the edge is now, in heights.
	vec4 spot;
	// Where what fills the screen lies in it, as x, y, width, height.
	vec4 seat;
	// No two edges run out alike: which way the lobes lie, by the cosine and sine of each.
	vec4 seedA;
	vec2 seedB;
	// The drops ahead of it: where from the bubble's middle, and how large, in heights.
	vec3 dropA; vec3 dropB; vec3 dropC; vec3 dropD; vec3 dropE; vec3 dropF;
};
layout(binding = 1) uniform sampler2D before;
layout(binding = 2) uniform sampler2D after;
layout(binding = 3) uniform sampler2D soft;
layout(binding = 4) uniform sampler2D softBefore;
layout(binding = 5) uniform sampler2D rings;

vec2 crop(vec2 uv, vec2 fit) { return (clamp(uv, 0.0, 1.0) - 0.5) * fit + 0.5; }
vec3 scene(vec2 uv) {
	vec3 near = depth < 0.999 ? texture(after, crop(uv, afterFit)).rgb : vec3(0.0);
	vec3 far = depth > 0.001 ? texture(soft, uv).rgb * (1.0 - dim) : vec3(0.0);
	return mix(near, far, depth);
}

// The one it takes over from, as far out of focus as it was a moment before.
vec3 past(vec2 uv) {
	if (had <= 0.5) return ground.rgb;
	float far = depth * softHad;
	vec3 near = far < 0.999 ? texture(before, crop(uv, beforeFit)).rgb : vec3(0.0);
	return far > 0.001 ? mix(near, texture(softBefore, clamp(uv, 0.0, 1.0)).rgb * (1.0 - dim), far) : near;
}

vec3 water(vec2 uv, float open) {
	// One side of the front is all that is seen of most places.
	if (open >= 1.0) return scene(uv);
	if (open <= 0.0) return past(uv);
	return mix(past(uv), scene(uv), open);
}
// What a drop at `from` away does to the surface here: which way it leans.
vec2 lean(vec2 from) {
	float r = max(length(from), 1e-4);
	return from / r * texture(rings, vec2(r * pace, 0.5)).r;
}

// ---- Out of a bubble. The world in it pours out over the old one: a thick wet edge
// in lobes, a few drops flung ahead that it catches up with, and the drop's waves before it.
// All of it follows from `part` alone, so it runs back the way it came.
vec2 folded(vec2 uv) { return 1.0 - abs(1.0 - mod(uv, 2.0)); }
vec3 inner(vec2 uv) {
	// At first seen through the bubble's ball, as lens() in soap.frag has it: change both.
	if (sink < 1.0) {
		vec2 way = (uv - spot.xy) * vec2(ratio, 1.0) / spot.w;
		float flat_ = 1.0 - sqrt(max(0.0, 1.0 - dot(way, way)));
		uv = spot.xy + (uv - spot.xy) * mix(0.70 + 0.22 * flat_ * flat_ + 0.08 * flat_, 1.0, sink);
	}
	uv = (uv - seat.xy) / seat.zw;
	bool old = turned > 0.5;
	if (old && had <= 0.5) return ground.rgb;
	float far = depth * sink * (old ? softHad : 1.0);
	vec3 near = vec3(0.0), blur = vec3(0.0);
	if (far < 0.999) {
		// Also what the screen cuts off of a picture: in the bubble it is seen.
		vec2 all = folded((uv - 0.5) * (old ? beforeFit : afterFit) + 0.5);
		near = old ? texture(before, all).rgb : texture(after, all).rgb;
	}
	uv = folded(uv);
	if (far > 0.001) blur = (old ? texture(softBefore, uv).rgb : texture(soft, uv).rgb) * (1.0 - dim * sink);
	return mix(near, blur, far);
}
vec3 outer(vec2 uv) { return turned > 0.5 ? scene(uv) : past(uv); }

// The waves set out from the bubble's rim, not from its middle.
vec2 leanOut(vec2 from) {
	float r = max(length(from), 1e-4);
	return from / r * texture(rings, vec2(max(r - spot.z, 0.0) * pace, 0.5)).r;
}
// Two shapes run together: how far away, and which way that grows.
vec3 joined(vec3 a, vec3 b, float k) {
	float h = clamp(0.5 + 0.5 * (b.x - a.x) / k, 0.0, 1.0);
	return vec3(mix(b.x, a.x, h) - k * h * (1.0 - h), mix(b.yz, a.yz, h));
}
vec2 turnedBy(vec2 a, vec2 b) { return vec2(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }
vec3 withDrop(vec3 e, vec2 from, vec3 drop, float k) {
	if (drop.z <= 0.0) return e;
	vec2 to = from - drop.xy;
	float away = max(length(to), 1e-4);
	return joined(e, vec3(away - drop.z, to / away), k);
}
vec3 edgeAt(vec2 from, float r) {
	// Three, five and eight times the angle, by turning the direction by itself.
	vec2 dir = from / max(r, 1e-4), two = turnedBy(dir, dir), three = turnedBy(two, dir), five = turnedBy(three, two), eight = turnedBy(five, three);
	// Exactly the bubble at first; then lobes, which hardly show once it is large.
	float loose = smoothstep(0.0, 0.16, part), wide = 0.085 * spot.w * loose * (1.0 - 0.55 * part);
	float lobe = 0.5 * dot(three, seedA.xy) + 0.32 * dot(five, seedA.zw) + 0.2 * dot(eight, seedB);
	float turn = 1.5 * (three.x * seedA.y - three.y * seedA.x) + 1.6 * (five.x * seedA.w - five.y * seedA.z) + 1.6 * (eight.x * seedB.y - eight.y * seedB.x);
	vec3 e = vec3(r - spot.w - wide * lobe, normalize(dir - vec2(-dir.y, dir.x) * wide * turn / max(r, 0.05)));
	float k = 0.075 * loose + 1e-3;
	e = withDrop(e, from, dropA, k); e = withDrop(e, from, dropB, k); e = withDrop(e, from, dropC, k);
	e = withDrop(e, from, dropD, k); e = withDrop(e, from, dropE, k);
	return withDrop(e, from, dropF, k);
}

vec3 poured(vec2 uv) {
	if (part >= 1.0) return turned > 0.5 ? past(uv) : scene(uv);
	vec2 wide = vec2(ratio, 1.0), from = (uv - spot.xy) * wide;
	float r = length(from), R = spot.w, life = 1.0 - part;
	float lip = mix(0.02, 0.075, smoothstep(0.0, 0.35, part));
	vec3 e = r < R - 0.06 * R - 0.1 ? vec3(-1.0, 0.0, 0.0) : r > R + 0.06 * R + 0.24 ? vec3(1.0, 0.0, 0.0) : edgeAt(from, r);
	float open = 1.0 - smoothstep(-speck, speck, e.x);
	vec3 result = vec3(0.0);
	if (open < 1.0) {
		vec2 slope = vec2(0.0);
		if (part > 0.0) {
			slope = leanOut(from);
			vec2 at = spot.xy;
			if (echo > 0.0) slope += echo * (leanOut((uv - vec2(-at.x, at.y)) * wide) + leanOut((uv - vec2(2.0 - at.x, at.y)) * wide)
			                               + leanOut((uv - vec2(at.x, 2.0 - at.y)) * wide) + leanOut((uv - vec2(at.x, -at.y)) * wide));
		}
		float steep = length(slope), wave = tanh(steep / max(150.0, 130.0 / max(part, 0.01))) * life;
		vec2 dir = steep > 1e-4 ? slope / steep : vec2(0.0), shift = dir / wide * wave * bend;
		vec3 c = outer(uv + shift);
		float crest = smoothstep(0.12, 0.6, wave) * split;
		if (crest > 0.0) c.b = mix(c.b, outer(uv + shift * 1.35).b, crest);
		c += (r > 1e-4 ? sign(dot(dir, from)) : 1.0) * wave * (0.5 - 0.5 * dir.y) * 0.1;
		// It lies on the old one, and its shadow falls downward, in the colour of what it falls on.
		c *= 1.0 - 0.46 * (1.0 - 0.5 * c) * smoothstep(0.0, 0.1, part) * exp(-max(e.x, 0.0) / (lip * 0.45)) * (0.6 + 0.4 * e.z);
		result = c * (1.0 - open);
	}
	if (open > 0.0) {
		float u = clamp(-e.x / lip, 0.0, 1.0);
		vec3 c;
		if (u >= 1.0) c = inner(uv);
		else {
			// A bead along the edge: steep outside, and flat towards the inside.
			float lean = (1.0 - u) * cos(4.0 * u), wet = smoothstep(0.0, 0.08, part);
			vec2 push = e.yz * lean * wet;
			c = inner(uv - push / wide * lip * 0.7);
			c.b = mix(c.b, inner(uv - push / wide * lip * 0.745).b, split);
			vec3 up = normalize(vec3(push * 1.5, 1.0));
			// The window of light from above, a line of it along the rim, its reflection opposite,
			// and what is left of the bubble's thin film.
			float shine = pow(max(dot(up, normalize(vec3(-0.34, -0.72, 1.0))), 0.0), 60.0);
			float facing = dot(e.yz, vec2(-0.43, -0.9)), line = smoothstep(0.02, 0.1, u) * (1.0 - smoothstep(0.1, 0.26, u));
			vec3 film = 0.5 + 0.5 * cos(6.2831853 * (vec3(0.0, 0.33, 0.67) + 1.5 * u + 0.35 * facing));
			c *= 1.0 - wet * (0.16 * push.y + 0.45 * (1.0 - smoothstep(0.0, 0.06, u)));
			c += wet * (vec3(0.93, 0.97, 1.0) * (0.6 * shine + line * (0.42 * max(facing, 0.0) + 0.2 * max(-facing, 0.0))) + film * 0.2 * (1.0 - u) * (1.0 - u) * life);
		}
		result += c * open;
	}
	return result;
}

void main() {
	vec2 uv = qt_TexCoord0;
	if (burst > 0.5) { fragColor = vec4(poured(uv), 1.0) * qt_Opacity; return; }
	if (part >= 1.0) { fragColor = vec4(scene(uv), 1.0) * qt_Opacity; return; }
	vec2 wide = vec2(ratio, 1.0);
	vec2 from = (uv - at) * wide;
	float r = length(from);
	float end = length(max(at, 1.0 - at) * wide) + 0.25;
	// The new picture opens behind the strongest waves, which reach the far
	// corner as part reaches 1: that sets how big the water's unit is here.
	float x = r - part * end;
	float life = 1.0 - part;
	vec2 slope = lean(from);
	// A wave that meets a side of the screen comes back, as if from a drop as far
	// behind it. The top is where the drop fell: nothing comes back from there.
	if (echo > 0.0) slope += echo * (lean((uv - vec2(-at.x, at.y)) * wide) + lean((uv - vec2(2.0 - at.x, at.y)) * wide)
	                               + lean((uv - vec2(at.x, 2.0 - at.y)) * wide));
	float steep = length(slope);
	vec2 dir = steep > 1e-4 ? slope / steep : vec2(0.0);
	// Just after the drop fell the waves are ten times as steep. The limit goes down
	// with them, or it would cut them flat, and they would be hard bands.
	float wave = tanh(steep / max(150.0, 130.0 / max(part, 0.01))) * life;
	vec2 shift = dir / wide * wave * bend;
	float open = 1.0 - smoothstep(-0.015, 0.015, x);
	vec3 result = water(uv + shift, open);
	// Glass and water bend blue a little more than red. Only where it is steep.
	float crest = smoothstep(0.12, 0.6, wave) * split;
	if (crest > 0.0) result.b = mix(result.b, water(uv + shift * 1.35, open).b, crest);
	// Light on the slopes that face it, from the top.
	float facing = 0.5 - 0.5 * dir.y, side = r > 1e-4 ? sign(dot(dir, from)) : 1.0;
	result += side * wave * facing * 0.07;
	fragColor = vec4(result, 1.0) * qt_Opacity;
}
