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
	float glow; float glowSize; float dye;
	vec4 color;
	vec4 was;
	vec4 end;
	vec4 wasEnd;
	vec4 trail;
};
#include "honey.glsl"

// As in effects/shaders/depth.frag, so that a Glow can take over when it rests.
float soft(float d, float sigma) {
	float x = d / (sigma * 1.41421356);
	float a = abs(x), t = 1.0 + a * (0.278393 + a * (0.230389 + a * (0.000972 + a * 0.078108)));
	t *= t; t *= t;
	return 0.5 - 0.5 * sign(x) * (1.0 - 1.0 / t);
}
float grain(vec2 p) { return (fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0; }

void main() {
	vec2 p = vec2(originX, originY) + qt_TexCoord0 * vec2(wide, high);
	// From its near side to its far one, and what hangs back behind it goes over to the
	// colour of the trail, the more the farther it is pulled out.
	float across = clamp((p.x - headX) / max(2.0 * headW, 1.0) + 0.5, 0.0, 1.0);
	vec4 ink = mix(mix(was, wasEnd, across), mix(color, end, across), dye);
	vec2 back = vec2(tailX - headX, tailY - headY);
	float drawn = length(back);
	if (drawn > 1.0) {
		float along = clamp(dot(p - vec2(headX, headY), back) / (drawn * drawn), 0.0, 1.0);
		ink = mix(ink, trail, along * clamp(drawn / 48.0, 0.0, 1.0));
	}
	vec4 all = ink * clamp(0.5 - honey(p, 0.0) / dot_(p), 0.0, 1.0);
	if (glow > 0.0 && all.a < 1.0) {
		float a = glow * soft(honey(p - vec2(0.0, 3.0), glowSize), glowSize);
		a = clamp(a + grain(gl_FragCoord.xy) * step(0.003, a), 0.0, 1.0);
		all += ink * a * (1.0 - all.a);
	}
	fragColor = all * qt_Opacity;
}
