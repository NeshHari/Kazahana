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
	vec4 body;
	// How far off, how soft, how strong: the wide shadow, and the near one.
	vec4 far;
	vec4 near;
	vec4 color;
};
#include "box.glsl"

// A soft edge is a sharp one seen through a bell curve, whose sum is erf.
float soft(float d, float sigma) {
	float x = d / (sigma * 1.41421356);
	float a = abs(x), t = 1.0 + a * (0.278393 + a * (0.230389 + a * (0.000972 + a * 0.078108)));
	t *= t; t *= t;
	return 0.5 - 0.5 * sign(x) * (1.0 - 1.0 / t);
}
void main() {
	vec2 p = qt_TexCoord0 * area;
	float d = box(p, body, radius);
	float gap = hollow > 0.5 ? clamp(d + 0.5, 0.0, 1.0) : 1.0;
	fragColor = vec4(0.0);
	if (gap <= 0.0) return;
	float a = far.w * soft(box(p - far.xy, body, radius + far.z), far.z);
	if (near.w > 0.0) a += near.w * soft(box(p - near.xy, body, radius + near.z), near.z) * (1.0 - a);
	a *= gap;
	fragColor = vec4(color.rgb, 1.0) * clamp(a + grain(gl_FragCoord.xy) * step(0.003, a), 0.0, 1.0) * color.a * qt_Opacity;
}
