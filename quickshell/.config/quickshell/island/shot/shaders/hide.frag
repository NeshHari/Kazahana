#version 440
// A hidden part from the few colours of rim.frag: running into each other, or in large soft dots,
// lighter and darker by a pattern that is the same everywhere and says nothing.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	vec2 cells;
	float dots;
};
layout(binding = 1) uniform sampler2D source;

float tone(vec2 cell) { return fract(sin(dot(cell, vec2(12.9898, 78.233))) * 43758.5453); }
vec3 shade(vec3 c, float t) {
	float lum = dot(c, vec3(0.299, 0.587, 0.114));
	return mix(c, lum > 0.5 ? c * 0.35 : mix(c, vec3(1.0), 0.55), t);
}
void main() {
	vec2 at = qt_TexCoord0 * cells - 0.5, cell = floor(at), f = at - cell;
	// From one dot to the next in the middle third of the way; the soft kind takes all of it.
	vec2 s = dots > 0.5 ? smoothstep(0.32, 0.68, f) : smoothstep(0.0, 1.0, f);
	vec3 c = texture(source, (cell + 0.5 + s) / cells).rgb;
	float n = mix(mix(tone(cell), tone(cell + vec2(1, 0)), s.x), mix(tone(cell + vec2(0, 1)), tone(cell + vec2(1, 1)), s.x), s.y);
	fragColor = vec4(shade(c, n * n * (dots > 0.5 ? 0.34 : 0.12)), 1.0) * qt_Opacity;
}
