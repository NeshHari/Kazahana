#version 440
#extension GL_GOOGLE_include_directive : enable
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float part;
	float radius;
	float wide;
	float strength;
	vec2 area;
	vec4 color;
};
#include "box.glsl"

// A window's light, leaning, that passes from one side to the other.
void main() {
	vec2 p = qt_TexCoord0 * area;
	float along = p.x + (area.y - p.y) * 0.45, whole = area.x + area.y * 0.45;
	float x = (along - mix(-wide, whole + wide, part)) / wide;
	float y = x + 0.62, glow = exp(-x * x * 2.6) * 0.75 + exp(-y * y * 60.0) * 0.35;
	float a = glow * strength * sin(3.14159265 * clamp(part, 0.0, 1.0));
	a *= clamp(0.5 - box(p, vec4(0.0, 0.0, area), radius), 0.0, 1.0);
	fragColor = vec4(color.rgb, 1.0) * clamp(a + grain(gl_FragCoord.xy) * step(0.002, a), 0.0, 1.0) * qt_Opacity;
}
