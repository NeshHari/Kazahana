#version 440
#extension GL_GOOGLE_include_directive : require
// One stroke of a brush: a strip of small tiles along a curve, as limb.vert lays a branch.
#include "brush.glsl"
layout(location = 0) in vec4 qt_Vertex;
layout(location = 1) in vec2 qt_MultiTexCoord0;
layout(location = 0) out vec2 at;       // along it and across it, in pixels; above is below 0
layout(location = 1) out vec2 size;     // half as thick as it is here, and how long all of it is
layout(location = 2) out vec2 up;       // which way "across" points

float bent(float x) { return abs(fract(x) - 0.5) * 4.0 - 1.0; }

void main() {
	float whole = length(b - a) * 0.5 + length(c - b) * 0.25 + length(d - c) * 0.5;
	float t = qt_MultiTexCoord0.x, u = 1.0 - t;
	vec2 p = u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
	vec2 v = normalize(3.0 * u * u * (b - a) + 6.0 * u * t * (c - b) + 3.0 * t * t * (d - c) + vec2(1e-4, 0.0));
	vec2 n = vec2(-v.y, v.x) * (d.x < a.x ? -1.0 : 1.0); // the same side all along it, also where it stands upright: ukiyo.mjs, beside
	p += base + bend * t * t + n * (bent(t * 2.6 + seed * 0.37) * 0.68 + bent(t * 6.1 + seed * 0.71) * 0.32) * rough * t * (1.35 - t);
	float half1 = mix(thick.x, thick.y, pow(t, 0.82)) * 0.5, reach = half1 * 1.5 + 2.0 / dpr;
	float across = mix(-reach, reach, qt_MultiTexCoord0.y);
	at = vec2(t * whole, across); size = vec2(half1, whole); up = n;
	gl_Position = qt_Matrix * vec4(p + n * across, 0.0, 1.0);
}
