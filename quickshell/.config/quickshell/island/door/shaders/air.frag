#version 440
#extension GL_GOOGLE_include_directive : require
#include "ink.glsl"
// What is in the air before everything: fog, snow, or rain as straight as Hiroshige cut it.
// It hangs still. `fall` says how far it has come down, and only what happens moves it.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float unit;
	float snow;
	float rain;
	float fall;
	float wind;
	vec2 area;
	vec4 calm1;   // where there is small writing: only small flakes hang there
	vec4 calm2;
	vec4 calm3;
	vec4 flake;
	vec4 drop;
	vec4 mist;
	vec4 calm4;   // where the time is: no fog before it
	float fog;
};
// 0 inside, 1 well outside.
float clear(vec2 p, vec4 r, float far) { vec2 d = max(max(r.xy - p, p - r.xy - r.zw), 0.0); return r.z > 0.0 ? smoothstep(0.0, far, length(d)) : 1.0; }
void main() {
	vec2 p = qt_TexCoord0 * area / unit;
	vec4 col = vec4(0.0);
	// Fog lies in long flat banks, as on a print, thicker towards the ground, and thin over writing.
	if (fog > 0.01) {
		float bank = noise2(vec2(p.x * 0.9 + wind * 0.12, p.y * 5.5)) * 0.65 + noise2(vec2(p.x * 2.3 - wind * 0.2, p.y * 13.0) + 7.0) * 0.35;
		float writing = clear(p, calm4, 0.20) * clear(p, calm2, 0.20) * clear(p, calm3, 0.12);
		lay(col, mist.rgb, fog * 0.62 * smoothstep(0.30, 0.78, bank + 0.22 * smoothstep(0.2, 0.9, qt_TexCoord0.y)) * mix(0.18, 1.0, writing) + (hash12(floor(qt_TexCoord0 * area)) - 0.5) / 255.0);
	}
	if (snow > 0.01) for (int i = 0; i < 4; i++) {
		float k = float(i), grid = 19.0 - 4.2 * k;
		vec2 g = p * grid + vec2(k * 5.3 + wind * (0.6 + 0.4 * k), k * 2.9 - fall * (0.55 + 0.45 * k));
		vec2 c = floor(g); float h = hash12(c + 31.0 * k);
		if (h > snow * (0.66 - 0.13 * k)) continue;
		float sway = 0.12 * sin(fall * 1.7 + h * 40.0 + c.y);
		vec2 at = g - c - 0.5 - 0.27 * (2.0 * vec2(hash12(c + 3.3), hash12(c + 9.1)) - 1.0) - vec2(sway, 0.0);
		// Cut by hand: no two are round.
		float a = atan(at.x, at.y), r = (0.022 + 0.040 * sq(hash12(c + 5.7))) * (1.0 + 0.16 * sin(a * 3.0 + h * 90.0) + 0.10 * sin(a * 5.0 + h * 50.0)), soft = 0.7 * grid / unit;
		// Asked of its middle, so that none is cut.
		vec2 o = p - at / grid;
		r = mix(min(r, 0.0019 * grid), r, clear(o, calm1, 0.05) * clear(o, calm2, 0.05) * clear(o, calm3, 0.05));
		lay(col, flake.rgb, flake.a * smoothstep(r + soft, r - soft, length(at)) * (0.55 + 0.13 * k));
	}
	if (rain > 0.01) for (int i = 0; i < 2; i++) {
		float k = float(i);
		vec2 q = turned(p, 0.13 + 0.06 * k + wind * 0.02);
		float n = floor(q.x * (74.0 - 22.0 * k)), h = hash11(n + 90.0 * k);
		if (h > rain * 0.62) continue;
		float at = fract(q.x * (74.0 - 22.0 * k)) - 0.5, run = fract((q.y - fall * 0.55 * (1.0 + 0.4 * k)) * (1.1 + 0.5 * h) + h * 17.0);
		float w = (0.55 + 0.3 * k) * (74.0 - 22.0 * k) / unit;
		lay(col, drop.rgb, drop.a * smoothstep(w, w * 0.4, abs(at)) * smoothstep(0.0, 0.06, run) * smoothstep(0.62, 0.5, run) * (0.5 + 0.3 * k));
	}
	fragColor = col * qt_Opacity;
}
