#version 440
#extension GL_GOOGLE_include_directive : enable
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float part;
	float near;
	float far;
	vec2 area;
	vec2 middle;
	vec4 color;
};
#include "box.glsl"

// Further from what is in front, further away: the veil thickens to the edges.
void main() {
	vec2 p = (qt_TexCoord0 * area - middle) / area.y;
	float r = clamp(length(p * vec2(0.72, 1.0)), 0.0, 1.0);
	float a = part * mix(near, far, r * r * (3.0 - 2.0 * r));
	fragColor = vec4(color.rgb, 1.0) * clamp(a + grain(gl_FragCoord.xy), 0.0, 1.0) * qt_Opacity;
}
