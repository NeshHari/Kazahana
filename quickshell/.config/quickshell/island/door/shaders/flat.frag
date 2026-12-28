#version 440
#extension GL_GOOGLE_include_directive : require
#include "ink.glsl"
// The bird of docs/art/logo-*.svg as it is there, flat, in parts that move: the quiet
// mark. The round one of the lock is bird.frag; both take the same numbers. All lengths are the logo's
// own units, 256 to its side; at rest every part is where it is there. The body is
// one line round a middle, r(angle), a sum of cosines fitted to the logo's curves
// (off by 0.02 at most), so it can swell, sink and bristle without a seam.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float unit;      // pixels to one of the logo's
	float behind;    // 1: only what is behind the branch, the tail
	float lean;      // the whole bird, about its feet
	float roll;      // the face: head to one side
	float ball;      // 1 is asleep: low and round
	float fluff;     // bristling
	float tuft;      // -1 flat, 0 as in the logo, 1 raised
	float spread;    // the wings: 0 folded, 1 wide
	float flap;      // -1 down, 1 up
	float tail;      // how far it hangs, in radians
	float snow;      // on its head
	float joy;       // eyes that laugh
	float song;      // the beak open
	float blush;
	float feet;      // 1 on the branch, 0 drawn in
	float lit;       // how much of the sun's light is on its edge; 0 is the logo
	vec4 span;       // what of the logo's plane this covers: left, top, width, height
	vec2 squash;     // wide and high
	vec2 face;       // where it is turned to, -1 to 1
	vec2 look;       // where the eyes are turned to
	vec2 lids;       // how far each eye is open
	vec2 sun;        // from where the light comes
	vec4 ink;
	vec4 white;
	vec4 shade;
	vec4 sheen;
	vec4 black;
	vec4 cheek;
	vec4 grey;
	vec4 glow;
	vec4 frost;
};

const vec2 MIDDLE = vec2(128.0, 132.0), GROUND = vec2(128.0, 202.0);
float px;                                      // one pixel, in the logo's units
float cover(float d) { return clamp(0.5 - d / px, 0.0, 1.0); }

// The body's edge at an angle whose cosine is c (1 is up), and how it changes.
vec2 edgeAt(float c, float s) {
	float a[9] = float[9](72.0017, -1.2043, -1.0498, 1.2223, -1.0221, 0.0072, 0.0971, -0.0302, -0.0220);
	float b[4] = float[4](71.5, -4.6, -4.2, 0.5);
	float r = 0.0, d = 0.0, t0 = 1.0, t1 = c, u0 = 0.0, u1 = 1.0;
	for (int n = 0; n < 9; n++) {
		float k = mix(a[n], n < 4 ? b[n] : 0.0, ball);
		r += k * t0; d -= float(n) * k * u0 * s;
		float t2 = 2.0 * c * t1 - t0; t0 = t1; t1 = t2;
		float u2 = 2.0 * c * u1 - u0; u0 = u1; u1 = u2;
	}
	return vec2(r, d);
}
// A place on the face as the head turns: it runs round a ball, and gets narrow there.
vec4 onFace(vec2 at) {
	const float R = 86.0;
	float x = asin(clamp(at.x / R, -1.0, 1.0)), y = asin(clamp(at.y / R, -1.0, 1.0));
	float yaw = face.x * 0.42, pitch = face.y * 0.30;
	return vec4(R * sin(x + yaw), R * sin(y + pitch), cos(x + yaw) / cos(x), cos(y + pitch) / cos(y));
}
float seven(vec2 p) { // the beak
	p.x = abs(p.x);
	float d = 1e3; bool within = true; vec2 was = vec2(0.0, 125.0 - 128.0);
	for (int i = 1; i <= 10; i++) {
		vec2 now = i <= 4 ? square(vec2(-7, -1), vec2(0, -5), vec2(7, -1), 0.5 + float(i) / 8.0) : square(vec2(7, -1), vec2(6, 8), vec2(0, 11), float(i - 4) / 6.0);
		d = min(d, segment(p, was, now));
		vec2 e = now - was; if (e.x * (p.y - was.y) - e.y * (p.x - was.x) < 0.0) within = false;
		was = now;
	}
	return within ? -d : d;
}

void main() {
	vec2 p = span.xy + qt_TexCoord0 * span.zw;
	px = 1.0 / unit;
	vec4 col = vec4(0.0);
	// The whole of it leans and is pressed about its feet.
	vec2 g = turned(p - GROUND, lean);
	vec2 w = vec2(g.x / squash.x, g.y / squash.y) + GROUND;
	float shrink = min(squash.x, squash.y);

	if (behind > 0.5) {
		vec2 root = vec2(164.0, 166.0), t = turned(w - root, tail) + root;
		float d = 1e3, stripe = 1e3; vec2 a = root, b = vec2(176.0, 176.0);
		for (int i = 1; i <= 8; i++) {
			float k = float(i) / 8.0;
			vec2 na = cubic(root, vec2(186, 184), vec2(206, 202), vec2(224, 216), k), nb = cubic(vec2(176, 176), vec2(194, 191), vec2(208, 203), vec2(219, 212), k);
			d = min(d, segment(t, a, na)); stripe = min(stripe, segment(t, b, nb)); a = na; b = nb;
		}
		lay(col, ink.rgb, cover((d - 9.5) * shrink));
		lay(col, white.rgb, cover((stripe - 3.25) * shrink) * 0.9 * cover((d - 9.5) * shrink));
		fragColor = col * qt_Opacity;
		return;
	}

	vec2 q = w - MIDDLE; float side = q.x < 0.0 ? -1.0 : 1.0; vec2 m = vec2(abs(q.x), q.y);

	// Wings: seven feathers each. Folded they lie in one another and are the logo's.
	{
		vec2 at = m - mix(vec2(60.75, -12.84), vec2(50.0, -8.0), spread);
		float up = spread * (1.0 + 0.42 * flap);
		if (spread > 0.002 || (m.x > 30.0 && m.y > -20.0)) {
			for (int i = 6; i >= 0; i--) {
				float k = float(i) / 6.0;
				float turn = mix(0.2793, 0.62 + 1.92 * (1.0 - k) * (0.72 + 0.28 * up), clamp(up, 0.0, 1.0)) + 0.62 * flap * spread;
				float len = mix(60.0, mix(122.0, 66.0, k * k), spread), wide = mix(19.0, mix(16.0, 21.0, k), spread);
				vec2 f = turned(at, -turn);       // along y, out from the shoulder
				vec2 e = f - vec2(0.0, len * 0.5);
				e.x += spread * 0.0016 * e.y * e.y * (1.0 - k * 0.5);
				float d = ellipse(e, vec2(wide, len * 0.5)) * shrink;
				float c = cover(d);
				if (c <= 0.0) continue;
				vec3 tone = mix(ink.rgb, sheen.rgb, spread * 0.10 * (1.0 - k));
				lay(col, tone, c);
				if (spread > 0.01) {
					lay(col, white.rgb, c * spread * 0.9 * smoothstep(0.35, 0.9, k) * cover(abs(e.x + wide * 0.45) - 2.4));
					lay(col, sheen.rgb, c * spread * 0.34 * cover(abs(d + 1.2) - 0.55));
					lay(col, sheen.rgb, c * spread * 0.22 * cover(abs(e.x) - 0.5));
				}
			}
			// The light on its edge.
			vec2 s = vec2(m.x + 128.0, w.y); float d = 1e3; vec2 was = vec2(204, 138);
			for (int i = 1; i <= 5; i++) { vec2 now = square(vec2(204, 138), vec2(208, 152), vec2(200, 164), float(i) / 5.0); d = min(d, segment(s, was, now)); was = now; }
			lay(col, sheen.rgb, 0.55 * (1.0 - spread) * cover((d - 1.8) * shrink));
			// Folded away in sleep they are under the feathers of the body.
		}
	}

	float len = length(q), c = len > 0.01 ? -q.y / len : 1.0, s = len > 0.01 ? q.x / len : 0.0;
	vec2 e = edgeAt(c, s);
	float bristle = 0.0;
	if (fluff > 0.01 && len > 50.0) {
		float a = atan(q.x, -q.y);
		bristle = fluff * (2.4 + 2.6 * noise1(a * 23.0 + 40.0) + 2.2 * noise1(a * 61.0 + 9.0) - 2.4 * abs(s) * 0.5);
	}
	float d = (len - e.x - bristle) / sqrt(1.0 + sq(e.y / e.x)) * shrink;

	// The tuft: two locks, about their root.
	float locks = 1e3;
	{
		vec2 root = vec2(128.0, 66.0 + 5.0 * ball), t = w - root;
		float high = 1.0 + (tuft > 0.0 ? 0.75 : 0.62) * tuft;
		t.y /= max(0.2, high); t.x -= t.y * (roll * 0.5 - face.x * 0.1); t.x /= 1.0 - 0.14 * max(0.0, tuft);
		t += vec2(128.0, 66.0);
		if (t.y < 72.0 && t.y > 48.0 && abs(t.x - 128.0) < 26.0) {
			vec2 was = vec2(112, 66); float wind = 0.0, near = 1e3;
			for (int i = 1; i <= 21; i++) {
				vec2 now = i <= 10 ? cubic(vec2(112, 66), vec2(115, 49), vec2(127, 50), vec2(130, 63), float(i) / 10.0)
					: i <= 20 ? cubic(vec2(130, 63), vec2(136, 53), vec2(147, 57), vec2(144, 68), float(i - 10) / 10.0) : vec2(112, 66);
				near = min(near, segment(t, was, now));
				if ((was.y > t.y) != (now.y > t.y) && t.x < (now.x - was.x) * (t.y - was.y) / (now.y - was.y) + was.x) wind = 1.0 - wind;
				was = now;
			}
			locks = (wind > 0.5 ? -near : near) * min(1.0, high) * shrink;
		}
	}
	float whole = min(d, locks), body = cover(whole);
	if (body > 0.0) {
		vec3 tone = white.rgb;
		lay(col, tone, body);
		float u = sq(q.x / 64.0);
		// The shade below the breast.
		if (u < 1.05) {
			float low = 186.032 + u * (-18.91 + u * (16.822 + u * (-78.903 + u * (109.571 - 58.392 * u))));
			float top = 175.51 + u * (-12.411 + u * (3.91 + u * (-27.207 + u * (37.445 - 21.185 * u))));
			float slope = 1.0 / sqrt(1.0 + sq((u * 0.9 + 0.08) * 1.35));
			lay(col, shade.rgb, 0.72 * body * cover((w.y - low) * slope) * cover((top - w.y) * slope));
		}
		// Down: strokes of a dry brush, there only near to it, and more of them when it bristles.
		if (lit > 0.0) {
			float a = atan(q.x, -q.y), ring = len / e.x;
			float hair = noise2(vec2(a * 34.0, len * 0.16)) * noise2(vec2(a * 71.0 + 7.0, len * 0.11 + 3.0));
			float where = smoothstep(0.62, 1.0, ring) * (0.35 + 0.65 * smoothstep(-0.2, 0.9, -c));
			lay(col, shade.rgb * 0.93, body * lit * where * smoothstep(0.16, 0.62, hair) * (0.62 + 0.3 * fluff));
			// The sun behind it comes through the outermost feathers.
			float rim = smoothstep(-5.0, -0.2, d) * mix(1.0, 0.3 + 0.7 * smoothstep(-3.0, 0.0, locks), step(0.0, d)) * smoothstep(-0.35, 0.9, dot(q / max(len, 1.0), sun));
			lay(col, glow.rgb, body * lit * rim * 0.55);
			float dusk = smoothstep(0.25, 1.1, dot(q / 72.0, -sun));
			lay(col, shade.rgb * vec3(0.80, 0.83, 0.93), body * lit * dusk * 0.42);
		}

		// The face.
		vec2 f = turned(q, roll);
		vec4 at = onFace(vec2(-32.0, -40.0));
		vec2 l = f - at.xy;
		lay(col, vec3(1.0), body * 0.78 * cover(ellipse(turned(l / at.zw, -0.384), vec2(18.0, 9.0)) * shrink));
		for (int i = 0; i < 2; i++) {
			float o = i == 0 ? -1.0 : 1.0, open = i == 0 ? lids.x : lids.y;
			at = onFace(vec2(51.0 * o, 15.0));
			if (at.z > 0.0) lay(col, cheek.rgb, body * min(1.0, 0.68 * blush) * cover(ellipse((f - at.xy) / at.zw, vec2(14.0, 8.0)) * shrink));
			at = onFace(vec2(35.0 * o, -2.0));
			vec2 y = (f - at.xy) / max(at.zw, 0.05);
			float eye = length(y) - 12.5;
			// The lid is a larger ball that comes down over it; what it leaves is a smile.
			float lid = 16.0 - length(y - vec2(0.0, mix(-7.6, -29.5, open)));
			float under = 16.0 - length(y - vec2(0.0, mix(29.5, 6.4, joy)));
			float shape = max(eye, max(lid, under)) * shrink * min(at.z, 1.0);
			float c = body * cover(shape);
			if (c > 0.0) {
				lay(col, black.rgb, c);
				vec2 g = y - look * vec2(3.2, 2.6);
				float seen = smoothstep(0.25, 0.7, open) * (1.0 - joy);
				lay(col, vec3(1.0), c * seen * cover((length(g - vec2(-4.5, -5.0)) - 4.6) * shrink));
				lay(col, vec3(1.0), c * seen * 0.9 * cover((length(g - vec2(4.5, 4.5) + look * 1.2) - 2.2) * shrink));
			}
		}
		at = onFace(vec2(0.0, -4.0));
		vec2 b = (f - at.xy) / at.zw;
		if (abs(b.x) < 12.0 && b.y > -8.0 && b.y < 24.0) {
			if (song > 0.01) lay(col, mix(black.rgb, cheek.rgb, 0.45), body * cover((ellipse(b - vec2(0.0, 5.0 + 5.0 * song), vec2(5.6, 3.0 + 5.5 * song))) * shrink));
			vec2 half1 = b; half1.y *= 1.0 + 0.5 * song;
			lay(col, black.rgb, body * cover(seven(half1) * shrink));
			lay(col, grey.rgb, body * 0.6 * cover(ellipse(b - vec2(0.0, 0.5), vec2(3.2, 1.4)) * shrink));
		}
	}
	// Snow that fell on it while it slept.
	if (snow > 0.005 && c > 0.2) {
		float a = atan(q.x, -q.y), wide = 0.95 * smoothstep(0.0, 0.25, snow);
		float dome = 1.0 - sq(a / wide);
		if (dome > 0.0) {
			float lump = 0.82 + 0.36 * noise1(a * 3.4 + 3.7);
			float up = len - e.x - (2.0 + 15.0 * snow) * pow(dome, 0.6) * lump;
			float low = e.x - (3.0 + 8.0 * snow * noise1(a * 6.0 + 1.3) + 7.0 * dome * snow) - len;
			float all = max(up, low) * 0.94 * shrink, k = cover(all);
			lay(col, frost.rgb, k);
			lay(col, shade.rgb * vec3(0.80, 0.85, 0.97), k * 0.75 * smoothstep(5.0, 0.0, -low));
			lay(col, glow.rgb, k * lit * 0.5 * smoothstep(-5.0, 0.0, up) * smoothstep(-0.2, 0.9, dot(q / max(len, 1.0), sun)));
		}
	}
	// Its feet stay where they are, whatever the rest does.
	if (feet > 0.01) {
		vec2 t = p; t.x = 128.0 + abs(p.x - 128.0);
		float up = (1.0 - feet) * 7.0;
		float k = min(segment(t, vec2(143, 196.0 - up), vec2(141, 206.0 - up)), segment(t, vec2(151, 196.0 - up), vec2(153, 206.0 - up)));
		lay(col, ink.rgb, cover(k - 2.75 * smoothstep(0.0, 0.5, feet)));
	}
	fragColor = col * qt_Opacity;
}
