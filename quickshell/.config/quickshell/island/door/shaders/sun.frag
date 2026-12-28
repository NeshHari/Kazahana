#version 440
// The logo's disc: its three colours and its gleam.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float unit;
	vec4 one;
	vec4 two;
	vec4 three;
};
void main() {
	vec2 b = qt_TexCoord0, q = b * 2.0 - 1.0;
	float t = clamp(dot(b - vec2(0.15, 0.0), vec2(0.7, 1.0)) / 1.49, 0.0, 1.0);
	vec3 c = t < 0.48 ? mix(one.rgb, two.rgb, t / 0.48) : mix(two.rgb, three.rgb, (t - 0.48) / 0.52);
	// M 58 68 A 82 82 0 0 1 136 33, six wide.
	vec2 g = b * 192.0 + vec2(32.0, 20.0), m = vec2(125.648, 114.344);
	float from = atan(58.0 - m.x, m.y - 68.0), to = atan(136.0 - m.x, m.y - 33.0), a = clamp(atan(g.x - m.x, m.y - g.y), from, to);
	float d = length(g - m - 82.0 * vec2(sin(a), -cos(a))) - 3.0;
	c = mix(c, vec3(1.0), 0.24 * clamp(0.5 - d * unit / 192.0, 0.0, 1.0));
	fragColor = vec4(c, 1.0) * clamp(0.5 - (length(q) - 1.0) * 0.5 * unit, 0.0, 1.0) * qt_Opacity;
}
