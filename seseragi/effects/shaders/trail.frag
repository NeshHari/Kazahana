#version 440
#extension GL_GOOGLE_include_directive : enable
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float radius;
	float hollow;
	vec2 area;
	// How far it went while the shutter was open.
	vec2 way;
	vec4 body;
	vec4 color;
};

// Between which shares of the way the ray from p is in a rounded box: two bars
// and four corners, of which the first in and the last out count.
vec2 bar(vec2 p, vec2 v, vec2 h, vec2 had) {
	vec2 a = (-h - p) / v, b = (h - p) / v, lo = min(a, b), hi = max(a, b);
	float i = max(lo.x, lo.y), o = min(hi.x, hi.y);
	return i < o ? vec2(min(had.x, i), max(had.y, o)) : had;
}
vec2 corner(vec2 p, vec2 v, vec2 c, float r, vec2 had) {
	vec2 q = p - c;
	float a = dot(v, v), b = dot(q, v), e = b * b - a * (dot(q, q) - r * r);
	if (e <= 0.0) return had;
	e = sqrt(e);
	return vec2(min(had.x, (-b - e) / a), max(had.y, (-b + e) / a));
}
float seen(vec2 p) {
	vec2 h = body.zw * 0.5, v = way;
	float r = min(radius, min(h.x, h.y));
	v += (1.0 - abs(sign(v))) * 1e-3;
	p -= body.xy + h;
	vec2 at = vec2(1e4, -1e4), c = h - r;
	at = bar(p, v, vec2(h.x, c.y + 1e-3), at);
	at = bar(p, v, vec2(c.x + 1e-3, h.y), at);
	at = corner(p, v, c, r, at);
	at = corner(p, v, -c, r, at);
	at = corner(p, v, vec2(c.x, -c.y), r, at);
	at = corner(p, v, vec2(-c.x, c.y), r, at);
	at = clamp(at, 0.0, 1.0);
	// The eye keeps the last of it best: what is just past weighs twice.
	return at.y > at.x ? (2.0 - at.y - at.x) * (at.y - at.x) : 0.0;
}
#include "box.glsl"
void main() {
	vec2 p = qt_TexCoord0 * area;
	vec2 side = vec2(-way.y, way.x) / max(length(way), 1e-3) * 0.33;
	float a = (seen(p) + seen(p + side) + seen(p - side)) / 3.0;
	// Where the thing itself lies there is only that: seen through, the two would add up.
	// And only behind its middle: the front's soft edge would be a line across what goes ahead.
	float behind = clamp(0.5 - dot(p - body.xy - body.zw * 0.5, way) / max(length(way), 1e-3), 0.0, 1.0);
	a *= mix(1.0, clamp(0.5 + box(p, body, radius), 0.0, 1.0) * behind, hollow);
	fragColor = color * a * qt_Opacity;
}
