#version 440
layout(location = 0) in vec2 at;
layout(location = 1) in vec2 size;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float dpr;
	float thick;
	vec2 a;
	vec2 b;
	vec2 c;
	vec2 d;
	vec4 bark;
};
void main() {
	float d1 = length(vec2(max(0.0, max(-at.x, at.x - size.y)), at.y)) - size.x;
	fragColor = vec4(bark.rgb, 1.0) * clamp(0.5 - d1 * dpr, 0.0, 1.0) * qt_Opacity;
}
