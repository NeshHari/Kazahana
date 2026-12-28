#version 440
#extension GL_GOOGLE_include_directive : require
#define MEADOW
// The nearest blades of susuki.frag once more, and a tuft of the same grass, so that something can stand in
// the meadow and not before it: blade for blade the same, whatever the wind does.
#include "susuki.glsl"
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 1) flat in uvec4 near;
layout(location = 2) flat in vec4 cells;
layout(location = 3) flat in float mote;
layout(location = 0) out vec4 fragColor;

#include "grass.glsl"

void main() {
	float H = max(1.0, area.y), R = area.x / H, aa = 1.35 / H;
	vec2 uv = room.xy + qt_TexCoord0 * room.zw;
	float x = uv.x * R, y = uv.y;
	vec2 g = near.z == 0u ? vec2(0.0) : grass(2, near.z, x, y, aa, R);
	if (near.x != 0u && tuft.z > 0.0) g = max(g, grass(3, near.x, x, y, aa, R) * tuft.z);
	// Its colour as in susuki.frag.
	vec3 rimC = mix(glowColour(), discColour(), mix(0.54, 0.48, light));
	vec2 dd = vec2(x - R * (0.29 + 0.07 * sunShift) + parallax * 0.008, y - 0.49 - 0.04 * sunShift * sunShift);
	float d = length(dd), wakeRim = 1.0 + 0.16 * wakeAmt;
	float stalkBk = rim(d, 0.36) * 0.26 * wakeRim;
	float plumeBk = (rim(d, 0.36) * 0.56 + rim(d, 0.64) * 0.18) * wakeRim;
	vec3 tone = nearGrass(g.y, d, min(0.172, R * 0.24), rimC, clamp(mix(stalkBk, max(stalkBk, plumeBk), g.y), 0.0, 0.72));
	vec4 col = vec4(tone * g.x, g.x);
	// It begins softly where this part of the picture does.
	vec2 far = min(qt_TexCoord0, 1.0 - qt_TexCoord0) * room.zw * vec2(R, 1.0);
	float soft = smoothstep(0.0, 0.03, qt_TexCoord0.x < 0.5 && room.x <= 0.0 ? 1.0 : far.x) * smoothstep(0.0, 0.03, qt_TexCoord0.y > 0.5 ? 1.0 : far.y);
	fragColor = col * soft * qt_Opacity;
}
