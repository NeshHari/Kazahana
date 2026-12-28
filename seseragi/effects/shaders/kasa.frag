#version 440
#extension GL_GOOGLE_include_directive : enable
// A liquid fills a bar as far as there is of something: see Kasa.qml. Lengths in logical pixels.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float dots;      // dots of the screen to a pixel
	float radius;    // of the bar
	float front;     // where it ends
	float depth;     // how far a wave and a lean reach
	float loose;     // how rough its surface is, 0 to 1
	float lean;      // how far its foot is ahead of its top, as a share of `depth`
	float bow;       // and its middle ahead of both
	float lit;       // how much it lights up
	float drip;      // how far a drop is on its way in, 0 to 1
	float glass;     // 1: it stands, and rises
	float mark;      // from here on it is `beyond`
	vec2 area;
	mat4 waves;      // its surface from the closed end to the front, 16 spots
	vec4 color;
	vec4 shine;      // the line of light on its edge
	vec4 gleam;      // what it lights up in
	vec4 beyond;
	vec4 to;         // what `color` has become at the front
};
#include "../../shaders/lump.glsl"
#include "box.glsl"

// Qt hands a colour over multiplied by its opacity.
vec3 whole(vec4 c) { return c.rgb / max(c.a, 0.001); }
float cover(float d) { return clamp(0.5 - d * dots, 0.0, 1.0); }
// At both ends it is thrown back, so there the surface lies level.
float spot(int i) { i = i < 0 ? -i : i > 15 ? 30 - i : i; return waves[i / 4][i % 4]; }

void main() {
	vec2 p = qt_TexCoord0 * area;
	vec3 bar = lump(p, area * 0.5, area * 0.5, radius);
	float mask = cover(bar.x);
	// `along` from the closed end to the front, `up` across: for one that stands, from left to right.
	float along = glass > 0.5 ? area.y - p.y : p.x, up = glass > 0.5 ? p.x : area.y - p.y;
	float thick = glass > 0.5 ? area.x : area.y;
	float top = thick, slope = 0.0;
	if (loose > 0.0 && glass < 0.5) {
		float x = clamp(along / max(front, 1.0), 0.0, 1.0) * 15.0, f = fract(x), g = 1.0 - f;
		int i = int(x);
		vec4 v = vec4(spot(i - 1), spot(i), spot(i + 1), spot(i + 2));
		float w = dot(v, vec4(g * g * g, 4.0 - 6.0 * f * f + 3.0 * f * f * f, 4.0 - 6.0 * g * g + 3.0 * g * g * g, f * f * f)) / 6.0;
		slope = dot(v, vec4(-g * g, -4.0 * f + 3.0 * f * f, 4.0 * g - 3.0 * g * g, f * f)) * 0.5 * depth * 15.0 / max(front, 1.0);
		// It only leaves the glass as far as its highest wave needs.
		top = thick - depth * (loose - w);
	}
	// Its foot runs out flat or is drawn in under its top, so the face is a curve and no straight cut. One that
	// stands has no foot and only tilts.
	float s = up / thick, foot = glass > 0.5 ? cos(3.14159 * s) : 2.4 * (1.0 - s) * (1.0 - s) - 0.8;
	float ends = front + min(1.0, front / 20.0) * depth * (lean * foot - 0.7 * bow * cos(6.28318 * s));
	// At rest its front is as round as the bar.
	float r = min(radius, top * 0.5);
	vec2 q = vec2(along - ends, abs(up - top * 0.5) - top * 0.5) + r, o = max(q, 0.0);
	float d = length(o) + min(max(q.x, q.y), 0.0) - r;
	vec2 out_ = length(o) > 0.0 ? normalize(o) : q.x > q.y ? vec2(1.0, 0.0) : vec2(0.0, 1.0);
	if (drip > 0.0) {
		// It comes in at the open end and runs into the front.
		vec2 c = vec2(along - mix(area.x + area.y - thick, ends, drip), up - thick * 0.5);
		float ball = length(c) - thick * 0.36, k = thick * 0.6, h = clamp(0.5 + 0.5 * (ball - d) / k, 0.0, 1.0);
		d = mix(ball, d, h) - k * h * (1.0 - h);
	}
	float body = cover(d), in_ = max(0.0, -max(d, bar.x));
	vec3 tone = mark >= 0.0 && along > mark ? whole(beyond) : mix(whole(color), whole(to), clamp(along / max(front, 1.0), 0.0, 1.0));
	// The lamp is above: a line of light lies on the surface, brighter where a wave rises to it, and
	// round the front.
	float above = -d < -bar.x ? out_.y * step(top * 0.5, up) : -bar.z, ahead = -d < -bar.x ? out_.x : 0.0;
	if (glass > 0.5) above = 0.0;
	float line = smoothstep(1.7, 0.5, in_), fresh = clamp(1.0 + 1.6 * slope, 0.4, 1.8);
	float light = max(0.34 * max(above, 0.0) * fresh, max(ahead, 0.0) * 0.95);
	tone = mix(tone, whole(shine), clamp(line * light, 0.0, 1.0) * shine.a);
	// From within: as it runs, light wells up behind the front.
	float behind = max(0.0, ends - along);
	tone = mix(tone, whole(gleam), lit * gleam.a * exp(-behind / (10.0 + 0.45 * front)));
	vec4 c = vec4(tone, 1.0) * body;
	// And a little of it falls on what lies ahead.
	float spill = lit * 0.3 * exp(-max(0.0, along - ends) / (3.0 + 0.3 * thick)) * (1.0 - body);
	c += vec4(whole(gleam), 1.0) * spill;
	// Without grain a light as faint as this is seen in steps.
	c.rgb += grain(gl_FragCoord.xy) * step(0.004, lit) * c.a * 1.6;
	fragColor = c * mask * color.a * qt_Opacity;
}
