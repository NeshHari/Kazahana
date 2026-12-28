// The shape of what is poured (honeyForm in water.mjs says where its parts are): the
// front, what is still behind, and the thread between them, run together. Negative
// inside. The names are those of Pour.qml.
#include "lump.glsl"
// more: how much rounder its corners are, for a shadow.
float honey(vec2 p, float more) {
	vec3 d = lump(p, vec2(headX, headY), vec2(headW, headH), headR + more);
	if (reach < 0.05) return d.x;
	vec3 t = lump(p, vec2(tailX, tailY), vec2(tailW, tailH), tailR + more);
	vec2 a = vec2(tailX, tailY), way = vec2(headX, headY) - a, c = p - a;
	// The nearest place in a thread that is as wide as (wideX, wideY) across: first along, then across.
	vec2 k = vec2(wideX, wideY), across = vec2(0.0);
	float far = max(dot(way, way), 0.001), u = 0.0;
	for (int i = 0; i < 2; i++) { u = clamp(dot(c - across, way) / far, 0.0, 1.0); across = clamp(c - way * u, -k, k); }
	c -= way * u + across;
	float l = length(c);
	vec3 n = vec3(l - thread, l > 0.0 ? c / l : vec2(0.0, 1.0));
	t = run(t, n, reach);
	d = run(d, t, reach);
	return d.x / clamp(length(d.yz), 0.5, 1.0);
}
// How big a dot of the screen is here.
float dot_(vec2 p) { return max(length(vec2(dFdx(p.x), dFdy(p.x))), 1e-4); }
