#version 440
#extension GL_GOOGLE_include_directive : enable
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float headX; float headY; float headW; float headH; float headR;
	float tailX; float tailY; float tailW; float tailH; float tailR;
	float thread; float reach; float wideX; float wideY;
	float originX; float originY; float wide; float high;
	float solid;
	vec4 beside;
	vec4 over;
};
layout(binding = 1) uniform sampler2D source;
#include "honey.glsl"

// Letters that a poured box runs under: in one colour where it is, in the other where
// it is not, cut by its edge. While it is thin itself, the one that is read better.
void main() {
	vec2 p = vec2(originX, originY) + qt_TexCoord0 * vec2(wide, high);
	float under = solid * clamp(0.5 - honey(p, 0.0) / dot_(p), 0.0, 1.0);
	fragColor = mix(beside, over, smoothstep(0.4, 0.6, under)) * texture(source, qt_TexCoord0).a * qt_Opacity;
}
