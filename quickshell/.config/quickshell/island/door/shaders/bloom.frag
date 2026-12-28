#version 440
#extension GL_GOOGLE_include_directive : require
#include "ink.glsl"
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float open;
	float turn;
	float seed;
	float aa;
	vec4 petal;
	vec4 deep;
	vec4 heart;
	vec4 bark;
};

float cover(float d) { return clamp(0.5 - d / aa, 0.0, 1.0); }

void main() {
	vec2 p = (qt_TexCoord0 * 2.0 - 1.0) * 1.25;
	float o = clamp(open, 0.0, 1.0);
	// Each looks a little another way: round as a bud, and leaning once it is open.
	vec2 f = turned(p, turn), lean = turned(f, seed * 2.4);
	lean.y /= 1.0 - 0.26 * o * hash11(seed + 3.0);
	f = turned(lean, -seed * 2.4);
	vec4 col = vec4(0.0);
	// The cup it sits in: under a bud, and gone behind the petals of a flower.
	float cup = 1.0 - smoothstep(0.1, 0.6, o);
	lay(col, bark.rgb, cover(length(f - vec2(0.0, 0.16)) - 0.33 * cup) * step(0.01, cup));
	float away = mix(0.05, 0.53, o), r = mix(0.33, 0.445, o), one = 9.0, two = 9.0;
	for (int i = 0; i < 5; i++) {
		float a = 6.283185 * float(i) / 5.0;
		float d = length(f - vec2(sin(a), -cos(a)) * away) - r * (0.94 + 0.12 * hash11(seed * 5.0 + float(i)));
		if (d < one) { two = one; one = d; } else two = min(two, d);
	}
	// Deeper towards the middle, as the colour is wiped on the block, and a line where two meet.
	vec3 tone = mix(deep.rgb, petal.rgb, smoothstep(0.08, 0.72, length(f)) * mix(0.55, 1.0, o));
	tone = mix(tone, deep.rgb, 0.75 * o * (1.0 - smoothstep(0.02, 0.06 + aa, two - one)));
	lay(col, tone, cover(one));
	// A bud keeps its cup in front, at the foot.
	lay(col, bark.rgb, cup * cover(max(one, 0.14 - f.y + 0.5 * f.x * f.x)));
	float in1 = smoothstep(0.45, 0.95, o);
	if (in1 > 0.0) {
		for (int i = 0; i < 6; i++) {
			float a = 6.283185 * (float(i) + 0.5 * hash11(seed + float(i))) / 6.0;
			vec2 e = vec2(sin(a), cos(a)) * 0.34 * in1;
			lay(col, heart.rgb, 0.7 * in1 * cover(segment(f, vec2(0.0), e) - 0.012));
			lay(col, heart.rgb, in1 * cover(length(f - e) - 0.055));
		}
		lay(col, heart.rgb, in1 * cover(length(f) - 0.10));
	}
	fragColor = col * qt_Opacity;
}
