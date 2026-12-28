#version 440
#extension GL_GOOGLE_include_directive : enable
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float radius;
	float held;
	float speed;
	float life;
	float night;
	vec2 area;
	vec2 spot;
	vec4 one;
	vec4 two;
	vec4 three;
	vec4 color;
};
#include "box.glsl"

// One press, `ring` = where, how long ago, how hard: a crest with a trough
// behind it that runs out from the finger, wider and flatter as it goes. Its
// images behind the four sides are what comes back from them.
float crest(float r, float age) {
	float x = (r - speed * age) / (5.0 + 26.0 * age);
	return exp(-x * x) - 0.55 * exp(-(x + 1.5) * (x + 1.5));
}
float ring(vec2 p, vec4 it) {
	if (it.z < 0.0 || it.z >= life) return 0.0;
	float fade = 1.0 - it.z / life;
	vec2 q = it.xy;
	float h = crest(distance(p, q), it.z);
	h += 0.24 * (crest(distance(p, vec2(-q.x, q.y)), it.z) + crest(distance(p, vec2(2.0 * area.x - q.x, q.y)), it.z)
	           + crest(distance(p, vec2(q.x, -q.y)), it.z) + crest(distance(p, vec2(q.x, 2.0 * area.y - q.y)), it.z));
	return h * fade * fade * it.w;
}
void main() {
	vec2 p = qt_TexCoord0 * area;
	float inside = clamp(0.5 - box(p, vec4(0.0, 0.0, area), radius), 0.0, 1.0);
	float h = ring(p, one) + ring(p, two) + ring(p, three);
	vec2 s = (p - spot) / 34.0;
	h += held * 0.7 * exp(-dot(s, s));
	// Crests catch the light. Troughs shade, by night only: by day they look like smudges.
	float up = clamp(h, 0.0, 1.0) * mix(0.22, 0.30, night), down = night * clamp(-h, 0.0, 1.0) * 0.10;
	fragColor = (vec4(color.rgb, 1.0) * up + vec4(0.0, 0.0, 0.0, 1.0) * down) * inside * qt_Opacity;
}
