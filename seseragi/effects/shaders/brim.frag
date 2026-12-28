#version 440
#extension GL_GOOGLE_include_directive : enable
// A thick liquid in a pill, whose surface is what was just heard: see Brim.qml. Lengths in
// logical pixels.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float dots;      // dots of the screen to a pixel
	float radius;    // of the pill
	float front;     // where it ends, from the left, or from the bottom in a glass
	float source;    // where the sound comes in
	float rest;      // how deep it lies
	float swing;     // how far a loud sound lifts it
	float phase;
	float spot;      // from one number to the next
	float reach;     // how far a wave gets
	float lean;      // how it heaps up at the front as it runs
	float both;      // 1: the sound comes in at its middle
	float glass;     // 1: it stands in a glass, and rises
	float clear;     // above this height it is thin, for what is written there
	float thin;
	vec2 area;
	mat4 pastA;
	mat4 pastB;
	vec4 color;
	vec4 deep;
	vec4 shine;
	vec4 film;       // what lies ahead of it
};
#include "../../shaders/lump.glsl"
#include "bands.glsl"

float cover(float d) { return clamp(0.5 - d * dots, 0.0, 1.0); }

void main() {
	vec2 p = qt_TexCoord0 * area;
	float mask = cover(lump(p, area * 0.5, area * 0.5, radius).x);
	// Where it goes both ways from its middle the two halves meet in a round top, not in a crease.
	float far = p.x - source, soft = both * spot * 1.6, bow = sqrt(far * far + soft * soft), s = bow - soft;
	float side = both > 0.5 ? far / bow : far < 0.0 ? -1.0 : 1.0, fade = exp(-s / reach);
	vec2 w = curve(pastA, pastB, clamp(s / spot - phase + 1.0, 0.0, 31.0));
	float wave = w.x * fade, slope = side * fade * (w.y / spot - w.x / reach);
	// The lower it sinks the harder that gets: it never runs dry in a trough.
	float floor_ = 0.6 * (glass > 0.5 ? front : rest) / max(swing, 0.01);
	if (wave < 0.0) { float k = max(floor_, 0.01); slope *= exp(wave / k); wave = -k * (1.0 - exp(wave / k)); }
	vec4 c = vec4(0.0);
	float up = area.y - p.y, d;
	if (glass > 0.5) {
		float h = front + swing * wave;
		d = (up - h) / sqrt(1.0 + swing * swing * slope * slope);
	} else {
		float off = (p.x - front + 7.0) / 15.0, heap = lean * exp(-off * off);
		float h = rest + swing * wave + heap;
		float dy = (up - h) / sqrt(1.0 + swing * swing * slope * slope);
		// Its front is as round as it is deep there.
		float r = min(h * 0.96, 9.0), belly = up / max(h, 1.0) - 0.42, dx = p.x - front + 3.4 * belly * belly;
		vec2 q = vec2(dx, dy) + r;
		d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
		// Ahead of it lies a film that is moved a little too.
		float hf = 1.6 + 0.22 * swing * (wave + fade);
		c = film * cover(up - hf);
	}
	float in_ = max(0.0, -d), body = cover(d);
	// Thick: light goes in at the surface, and it is darker and full below.
	vec3 tone = mix(color.rgb, deep.rgb, smoothstep(0.5, glass > 0.5 ? 26.0 : 7.5, in_));
	float full = glass > 0.5 ? mix(0.55, 0.88, smoothstep(0.0, 30.0, in_)) : mix(1.0, thin, smoothstep(clear - 1.0, clear + 4.0, up));
	float rim = smoothstep(1.9, 0.5, in_);
	// The lamp stands over it to the left: what rises towards it is lighter.
	float towards = clamp(0.62 + 1.6 * swing * slope, 0.25, 1.0);
	tone = mix(tone, shine.rgb, rim * towards);
	full = mix(full, 1.0, rim * mix(0.45, 0.9, step(up, clear + 1.0)));
	// A drop of light in the round of its front.
	if (glass < 0.5) {
		vec2 at = (p - vec2(front - 5.0, area.y - rest * 0.52)) / vec2(2.6, 1.1);
		tone = mix(tone, mix(shine.rgb, vec3(1.0), 0.25), 0.7 * smoothstep(1.0, 0.2, length(at)) * smoothstep(1.2, 2.4, in_) * shine.a);
	}
	c = mix(c, vec4(tone, 1.0), body * full);
	fragColor = c * mask * qt_Opacity;
}
