#version 440
#extension GL_GOOGLE_include_directive : require
#include "ink.glsl"
// The logo's flower and leaf, in its units, round the flower's middle.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float unit;
	float leaf;
	vec4 span;
	vec4 petal;
	vec4 heart;
	vec4 green;
};
float px;
float cover(float d) { return clamp(0.5 - d / px, 0.0, 1.0); }
void main() {
	vec2 p = span.xy + qt_TexCoord0 * span.zw;
	px = 1.0 / unit;
	vec4 col = vec4(0.0);
	if (leaf > 0.01) {
		vec2 root = vec2(6, 29), t = (p - root) / leaf + root; float d = 1e3, wind = 0.0; vec2 was = root;
		if (max(abs(t.x), abs(t.y - 12.0)) < 20.0) {
			for (int i = 1; i <= 24; i++) {
				vec2 now = i <= 12 ? cubic(root, vec2(-16, 18), vec2(-18, -4), vec2(4, -2), float(i) / 12.0) : cubic(vec2(4, -2), vec2(16, 0), vec2(16, 18), root, float(i - 12) / 12.0);
				d = min(d, segment(t, was, now));
				if ((was.y > t.y) != (now.y > t.y) && t.x < (now.x - was.x) * (t.y - was.y) / (now.y - was.y) + was.x) wind = 1.0 - wind;
				was = now;
			}
			d *= leaf;
			lay(col, green.rgb, cover(wind > 0.5 ? -d : d));
		}
	}
	vec2 c[5] = vec2[5](vec2(0, -7), vec2(6.7, -2.2), vec2(4.1, 5.7), vec2(-4.1, 5.7), vec2(-6.7, -2.2));
	for (int i = 0; i < 5; i++) lay(col, petal.rgb, cover(length(p - c[i]) - 6.0));
	lay(col, heart.rgb, cover(length(p) - 3.6));
	fragColor = col * qt_Opacity;
}
