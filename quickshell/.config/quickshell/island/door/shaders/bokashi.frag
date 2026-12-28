#version 440
#extension GL_GOOGLE_include_directive : require
#include "ink.glsl"
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float dark;      // how much of it there is where it is deepest
	float begins;    // down to where it grows deeper, in shares of its height
	float ends;      // across to where it is even, and from there it fades to nothing at 1
	vec2 area;
	vec4 tone;
};

// The band of colour that is wiped away towards one side on the block, as at the foot of a print's
// water. Its grain is less than one step of a colour and keeps the band from showing in stripes.
void main() {
	float down = smoothstep(0.0, begins, qt_TexCoord0.y), over = ends >= 1.0 ? 1.0 : 1.0 - smoothstep(ends, 1.0, qt_TexCoord0.x);
	vec2 px = floor(qt_TexCoord0 * area);
	float a = clamp(dark * down * over + (hash12(px) + hash12(px + 17.3) - 1.0) / 255.0 * step(0.001, down * over), 0.0, 1.0);
	fragColor = vec4(tone.rgb * a, a) * qt_Opacity;
}
