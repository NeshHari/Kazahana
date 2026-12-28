#version 440
#extension GL_GOOGLE_include_directive : enable
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float radius;
	float thick;
	vec2 area;
	vec4 color;
	vec4 end;
};
#include "box.glsl"

void main() {
	vec2 p = qt_TexCoord0 * area;
	float d = box(p, vec4(0.0, 0.0, area), radius), dots = max(fwidth(p.x), 0.001);
	float line = clamp(0.5 - d / dots, 0.0, 1.0) * clamp(0.5 + (d + thick) / dots, 0.0, 1.0);
	// From the upper left, where the light comes from, to the lower right.
	float along = dot(p, area) / dot(area, area);
	fragColor = mix(color, end, clamp(along, 0.0, 1.0)) * line * qt_Opacity;
}
