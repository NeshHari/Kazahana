#version 440
#extension GL_GOOGLE_include_directive : require
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	// All lengths are in heights of the screen. Which part of it this is, and how big a dot.
	vec4 part;
	float pixel;
	// How far the front has come and where the hollow behind it begins, how high it stands,
	// and how much of a colour it leaves behind for a moment.
	float front;
	float hollow;
	float tall;
	float film;
	// What it threw ahead: how many, how far, how big, how long drawn out, how the front bulges for them.
	float count;
	float far;
	float bead;
	float drawn;
	float bulge;
	float turn;
	// The drop on its way: 1 while there is one, and how high above the ground it is.
	float falling;
	float lift;
	vec2 at;
	vec2 lean;
	vec3 head;
	vec3 tail;
	vec4 color;
	vec4 shine;
	vec4 shade;
	// The same for the drop that is still to land.
	vec4 next;
	vec4 under;
};
#include "gush.glsl"
const float TURN = 6.2831853;
// Which way that is, in turns. Good to half a degree, and a fifth of the whole is saved by it.
float about(vec2 c) {
	vec2 a = abs(c);
	float k = min(a.x, a.y) / max(max(a.x, a.y), 1e-5), t = k * (0.1685 - 0.0435 * k);
	if (a.y > a.x) t = 0.25 - t;
	if (c.x < 0.0) t = 0.5 - t;
	return c.y < 0.0 ? 1.0 - t : t;
}

// The drop: a big head and what trails behind it. Last, how thick it is there.
vec4 drop(vec2 p) {
	vec2 way = head.xy - tail.xy, c = p - tail.xy;
	float u = clamp(dot(c, way) / max(dot(way, way), 1e-6), 0.0, 1.0), r = mix(tail.z, head.z, u * u * (3.0 - 2.0 * u));
	c -= way * u;
	float l = length(c);
	return vec4(l - r, l > 0.0 ? c / l : vec2(0.0, 1.0), max(r, 1e-3));
}

// Qt hands colours over with their alpha already in them.
vec4 bare(vec4 c) { return vec4(c.rgb / max(c.a, 0.001), c.a); }

void main() {
	vec2 p = part.xy + qt_TexCoord0 * part.zw, c = p - at;
	vec4 all = vec4(0.0);
	float r = length(c);
	if (front > 0.0) {
		vec4 ink = bare(color);
		float deep = max(0.5 * (front - hollow), 1e-3);
		// Behind the front a breath of the colour stays. It ends within the ring, or its edge was seen there.
		float back = max(0.0, 1.0 - 2.2 * (front - r));
		if (r < front) all = vec4(ink.rgb, 1.0) * film * back * back * min(1.0, (front - r) / deep);
		float end = max(front + bulge * 1.4, front + (far - front) * 1.29 + bead * 1.35 * (1.0 + 1.5 * drawn)) + 0.04;
		if (r < end && r > hollow - 0.12) {
			vec2 dir = c / max(r, 1e-4);
			vec3 d;
			vec4 round_ = bare(shade);
			bool outer = r > 0.5 * (front + hollow);
			// The screen in as many slices as there are drops: a dot only ever asks for its own.
			float a = about(c) * count + turn, i = mod(floor(a), count), s = fract(a) - 0.5;
			float one = fract(i * 0.618034 + 0.31), two = fract(i * 0.754878 + 0.12);
			// The front goes ahead towards each, the hollow a little; between two it does for neither.
			vec2 side = vec2(-dir.y, dir.x);
			float x = 2.0 * abs(s), much = bulge * (0.4 + two) * (outer ? 1.0 : -0.3) * min(1.0, r * 5.0), push = much * (1.0 - x * x * (3.0 - 2.0 * x));
			vec2 up = normalize(dir + side * (much * 12.0 * s * (1.0 - x) * 2.0 * count / TURN / max(r, 0.05)));
			d = outer ? vec3(r - push - front, up) : vec3(hollow + push - r, -up);
			// The ring and the drop each cast their own shadow, and one lies on the other: what they are
			// together is another thing from slice to slice, and the line between two was seen.
			float clear = 1.0 - gloom(d, deep, tall, pixel);
			// Well behind the front there is nothing of them.
			if (bead > 0.0 && r > front - 0.1) {
				// What is round a drop ends with its slice.
				float slice = smoothstep(0.5, 0.36, abs(s));
				s -= (one - 0.5) * 0.3;
				float size = bead * (0.45 + 0.9 * one), long_ = 1.0 + drawn * (0.5 + two);
				// Further the way the drop came.
				float gone = mix(front, far, 0.55 + 0.6 * two + 0.14 * dot(dir, lean));
				vec2 q = vec2((r - gone) / long_, s * TURN / count * r);
				float l = length(q);
				if (l < size + 0.12) {
					vec2 g = l > 0.0 ? q / l : vec2(1.0, 0.0);
					vec3 b = vec3(l - size, normalize(g.x * dir / long_ + g.y * side));
					float its = smoothstep(-0.02, 0.02, d.x - b.x);
					deep = mix(deep, max(size, 1e-3), its);
					clear *= 1.0 - slice * gloom(b, max(size, 1e-3), tall, pixel);
					d = run(d, b, 0.07);
				}
			}
			// Where nothing is drawn any more there is nothing left of it either.
			float dark = (1.0 - clear) * (1.0 - smoothstep(end - 0.04, end, r)) * smoothstep(hollow - 0.12, hollow - 0.06, r);
			if (d.x < pixel || dark > 0.0) all = over(gush(d, deep, tall, pixel, ink, shine, vec4(round_.rgb, 1.0) * round_.a * 0.4 * tall * dark), all);
		}
	}
	vec2 off = p - 0.5 * (head.xy + tail.xy);
	float near = 0.5 * length(head.xy - tail.xy) + head.z + 2.0 * lift + 0.03;
	if (falling > 0.5 && dot(off, off) < near * near) {
		// Its shadow lies under it on the ground, and they meet as it touches.
		float below = drop(p - AWAY * lift).x, soft = 0.02 + lift * 0.4;
		all = over(vec4(under.rgb, under.a) * 0.35 * smoothstep(soft, -soft, below), all);
		vec4 d = drop(p);
		if (d.x < pixel) all = over(gush(d.xyz, d.w, 1.0, pixel, bare(next), shine, vec4(0.0)), all);
	}
	fragColor = all * qt_Opacity;
}
