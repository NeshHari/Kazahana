#version 440
#extension GL_GOOGLE_include_directive : require
#include "ink.glsl"
#include "brush.glsl"
layout(location = 0) in vec2 at;
layout(location = 1) in vec2 size;
layout(location = 2) in vec2 up;
layout(location = 0) out vec4 fragColor;

// Flat ink, as a print has it: the brush presses at the knots, and where it is lifted off at
// the end its hairs part. No bark, no shade.
void main() {
	float w = size.x, x = at.x / unit, t = at.x / size.y, s = at.y / w;
	float knot = pow(noise1(x * 0.045 + seed * 7.0), 4.0);
	float edge = w * (0.86 + 0.62 * knot + 0.20 * (noise1(x * 0.11 + seed * 31.0 + (s < 0.0 ? 5.0 : 0.0)) - 0.5));
	// It ends in a point, wherever the hand is by now.
	float end = max(0.0, drawn * size.y - at.x);
	edge *= sqrt(clamp(end / (w * 5.0), 0.0, 1.0));
	float cover = clamp((edge - abs(at.y)) * dpr + 0.5, 0.0, 1.0) * step(0.001, end);
	// The hairs of the brush, all along it, and where they begin to part.
	float hair = noise2(vec2(x * 0.018 + seed * 3.0, (s + 2.0) * 4.3 + seed));
	float dry = smoothstep(0.80, 1.0, t / max(drawn, 0.01)) * 0.55;
	cover *= 1.0 - dry * smoothstep(0.52, 0.72, hair);
	vec3 tone = mix(ink.rgb, wash.rgb, 0.55 * smoothstep(0.45, 0.85, hair) * (0.4 + 0.6 * t));
	// The light of the disc on the edge that looks at it: a line, no more.
	float side = smoothstep(0.1, 0.9, dot(up * sign(at.y), sun));
	float rim = smoothstep(edge - 1.5 * unit, edge, abs(at.y)) * side;
	tone = mix(tone, glow.rgb, lit * rim);
	fragColor = vec4(tone * cover, cover) * qt_Opacity;
}
