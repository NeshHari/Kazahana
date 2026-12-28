// Rounded boxes that run together: each is how far its edge is, negative inside, and the
// slope of that, outward. The one source for all that is thick: pool.frag, honey.glsl,
// ooze.frag and effects/shaders/uneri.frag have it from here. The terminal's fluid.glsl
// cannot, and has it word for word: tests/thick.test.mjs holds them together.
vec3 lump(vec2 p, vec2 middle, vec2 h, float radius) {
	vec2 c = p - middle;
	float k = min(radius, min(h.x, h.y));
	vec2 q = abs(c) - h + k, o = max(q, 0.0);
	float away = length(o);
	vec2 slope = away > 0.0 ? o / away : q.x > q.y ? vec2(1.0, 0.0) : vec2(0.0, 1.0);
	return vec3(away + min(max(q.x, q.y), 0.0) - k, slope * vec2(c.x < 0.0 ? -1.0 : 1.0, c.y < 0.0 ? -1.0 : 1.0));
}
// Two run together. Nothing where both face the same way, or edges in one line would swell.
vec3 run(vec3 a, vec3 b, float reach) {
	vec3 near = a.x < b.x ? a : b, far = a.x < b.x ? b : a;
	reach *= clamp(1.0 - dot(near.yz, far.yz), 0.0, 1.0);
	float h = max(0.0, 1.0 - (far.x - near.x) / max(reach, 0.001));
	return vec3(near.x - h * h * h * reach / 6.0, mix(near.yz, far.yz, 0.5 * h * h));
}
// The softer way of a ring that swells with music (Uneri): as far to either side, and also
// where both face the same way, so that a drop leaves a hill behind it.
vec3 melt(vec3 a, vec3 b, float k) {
	float h = clamp(0.5 + 0.5 * (b.x - a.x) / k, 0.0, 1.0);
	return vec3(mix(b.x, a.x, h) - k * h * (1.0 - h), normalize(mix(b.yz, a.yz, h) + 1e-5));
}
