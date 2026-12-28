#version 440
#extension GL_GOOGLE_include_directive : enable
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float radius;
	float otherRadius;
	float reach;
	float band;
	float bend;
	float clarity;
	float lively;
	float hasPicture;
	float night;
	vec2 area;
	vec2 light;
	vec4 box1;
	vec4 box2;
	vec4 seen;
	vec4 body;
	vec4 rim;
};
layout(binding = 1) uniform sampler2D tex;
#include "box.glsl"

// The same liquid as the Pool it lies on, so the same rules for how the two run together
// (seseragi/shaders/pool.vert has them for six, and says why). Without them there would be
// a second, different edge: a hump over a box that lies in the other, and a neck where
// the Pool has torn its own.
float beyond(vec4 p, vec4 q) {
	return max(max(q.x - p.x, p.x + p.z - q.x - q.z), max(max(q.y - p.y, p.y + p.w - q.y - q.w), 0.0));
}
vec4 neck;   // its middle, how far to the side it is strong, its reach
vec2 less;   // how much each of the two draws in for it
// seseragi/tests/liquid.mjs runs this very text beside the Pool's, so it keeps to plain sums.
void necks(vec4 p, vec4 q, float reach) {
	neck = vec4(0.0, 0.0, 0.0, 0.0); less = vec2(0.0, 0.0);
	if (q.z <= 0.5 || q.w <= 0.5 || reach <= 0.0) return;
	float x0 = max(q.x, p.x), x1 = min(q.x + q.z, p.x + p.z), y0 = max(q.y, p.y), y1 = min(q.y + q.w, p.y + p.w);
	float gx = max(0.0, x0 - x1), gy = max(0.0, y0 - y1), gap = sqrt(gx * gx + gy * gy), deep = max(0.0, min(x1 - x0, y1 - y0));
	if (gap >= reach * 0.38) return;
	float side = max(0.0, x1 - x0 < y1 - y0 ? y1 - y0 : x1 - x0) / 2.0;
	float part = min(1.0, gap / (reach / 3.0)), thin = reach * 0.3;
	float own = min(1.0, min(beyond(q, p), beyond(p, q)) / (reach * 0.5));
	float left = min(1.0, (0.38 - gap / reach) / (0.38 - 1.0 / 3.0)), back = left * left * (3.0 - 2.0 * left);
	neck = vec4((x0 + x1) / 2.0, (y0 + y1) / 2.0, thin + (side + reach - thin) * (1.0 - part) * (1.0 - part) + 4.0 * deep, reach * own * back);
	float much = own * back * max(0.0, 1.0 - deep / reach) * reach * reach * (0.14 - 0.04 * part + 0.42 * min(2.8, side / reach) * part * (1.0 - part));
	less = vec2(min(1.5, much / 2.0 / (2.0 * (p.z + p.w) - 2.0 * side)), min(1.5, much / 2.0 / (2.0 * (q.z + q.w) - 2.0 * side)));
}
vec2 slope(vec2 p, vec4 r, float round) {
	vec2 h = r.zw * 0.5, c = p - r.xy - h;
	float k = min(round, min(h.x, h.y));
	vec2 q = abs(c) - h + k, o = max(q, 0.0);
	float away = length(o);
	return (away > 0.0 ? o / away : q.x > q.y ? vec2(1.0, 0.0) : vec2(0.0, 1.0)) * vec2(c.x < 0.0 ? -1.0 : 1.0, c.y < 0.0 ? -1.0 : 1.0);
}
float shape(vec2 p) {
	float d = box(p, box1, radius) + less.x;
	if (box2.z <= 0.5) return d;
	float e = box(p, box2, otherRadius) + less.y;
	if (abs(d - e) >= neck.w) return min(d, e);
	float k = neck.w * (1.0 - smoothstep(neck.z * 0.4, neck.z + neck.w, distance(p, neck.xy))) * clamp(1.0 - dot(slope(p, box1, radius), slope(p, box2, otherRadius)), 0.0, 1.0);
	return join(d, e, k);
}
void main() {
	vec2 p = qt_TexCoord0 * area;
	// Nearly all of it is calm glass: nothing to do there.
	vec2 in1 = min(p - box1.xy, box1.xy + box1.zw - p);
	fragColor = vec4(0.0);
	if (min(in1.x, in1.y) > band + radius * 0.3) return;
	necks(box1, box2, reach);
	float d = shape(p);
	if (d > 0.5 || d < -band) return;
	vec2 n = vec2(shape(p + vec2(0.5, 0.0)) - shape(p - vec2(0.5, 0.0)), shape(p + vec2(0.0, 0.5)) - shape(p - vec2(0.0, 0.5)));
	float steep = length(n);
	n /= max(steep, 1e-3);
	float t = clamp(1.0 + d / band, 0.0, 1.0);
	// The edge is ground round, like a drop's: steeper and steeper outward. It
	// shows what lies further in, pressed together, as thick glass does.
	float tilt = t * t / sqrt(1.0 - 0.9 * t * t);
	vec4 result = vec4(0.0);
	if (hasPicture > 0.5) {
		vec2 at = (p - n * tilt * bend - seen.xy) / seen.zw;
		vec3 through = texture(tex, clamp(at, 0.0, 1.0)).rgb;
		// By night the glass gathers light; by day it stays paper-bright.
		through = mix(through, body.rgb / max(body.a, 0.01), night > 0.5 ? 0.22 : 0.38);
		result = vec4(through, 1.0) * clarity * t * t * (3.0 - 2.0 * t);
	}
	// Light on the rim: bright where it faces the light, and once more, fainter,
	// where it leaves the glass on the other side.
	float facing = dot(n, light);
	float gleam = pow(max(facing, 0.0), 2.5) + 0.5 * pow(max(-facing, 0.0), 4.0);
	float line = clamp(1.4 - abs(d + 1.0), 0.0, 1.0);
	float soft = exp(min(d, 0.0) / (band * 0.22));
	float lit = line * (0.16 + 0.84 * gleam) + soft * gleam * (0.22 + 0.3 * lively);
	lit = clamp(lit * (1.0 + 0.5 * lively), 0.0, 1.0) * rim.a;
	result = vec4(rim.rgb / max(rim.a, 0.01), 1.0) * lit + result * (1.0 - lit);
	fragColor = result * clamp(0.5 - d, 0.0, 1.0) * qt_Opacity;
}
