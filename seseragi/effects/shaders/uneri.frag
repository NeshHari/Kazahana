#version 440
#extension GL_GOOGLE_include_directive : enable
// A ring of something thick that swells with the music: see Uneri.qml. Lengths are in
// radii of the ring, and angles go from the bottom, where the deep notes are, up on both sides.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float unit;      // a radius, in dots
	float night;
	float sounds;
	float bass;
	float level;
	float flow;
	float drift;
	float dust;
	vec2 area;
	vec2 centre;     // where its middle is, as a share
	mat4 nowA;       // 32 bands, deep to high
	mat4 nowB;
	mat4 lateA;      // the same, as they were a little while ago
	mat4 lateB;
	mat4 dropsA;     // x, y, radius
	mat4 dropsB;
	vec4 colour;     // the accent, and its neighbours on either side
	vec4 warm;
	vec4 cool;
	vec4 ground;
	vec4 ink;
	vec4 crest;      // where it is loudest, and what it throws off; their alpha says how much
	vec4 spray;
};

const float PI = 3.14159265;

#include "bands.glsl"
// How high it stands at a share of the way up, and how steeply that changes: it has no corner
// where the two sides meet.
vec2 height(mat4 a, mat4 b, float t) { return curve(a, b, t * 31.0) * vec2(1.0, 31.0 / PI); }
// The slow waves it has by itself, and their slope.
vec2 waves(float a) {
	float s = sounds;
	return s * vec2(0.022 * sin(3.0 * a + flow) + 0.016 * sin(5.0 * a - flow * 1.3) + 0.011 * sin(2.0 * a + flow * 0.7),
		0.066 * cos(3.0 * a + flow) + 0.080 * cos(5.0 * a - flow * 1.3) + 0.022 * cos(2.0 * a + flow * 0.7));
}
#include "../../shaders/lump.glsl"
// The dome of something thick that lies on a surface, `wide` from its edge to its top.
vec2 dome(float d, float wide) {
	float x = clamp(1.0 + d / wide, 0.0, 1.0);
	return vec2(sqrt(max(0.0, 1.0 - x * x)), x);
}
float hash(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

void main() {
	vec2 p = (qt_TexCoord0 - centre) * area / unit;
	float far = length(p), dot_ = 1.0 / unit;
	vec2 up = far > 0.0 ? p / far : vec2(0.0, -1.0), along = vec2(up.y, -up.x);
	float a = atan(p.x, p.y), t = abs(a) / PI, side = a < 0.0 ? -1.0 : 1.0;

	vec2 wave = waves(a), now = height(nowA, nowB, t), late = height(lateA, lateB, t);
	float base = 1.0 + 0.05 * bass;

	// What is under it: the ground, and its own light on it. By day that is a wash of colour.
	float away = max(0.0, far - base - 0.5 * late.x);
	float halo = exp(-away * mix(3.4, 2.1, night)) * (far < base ? smoothstep(0.35, 1.0, far) : 1.0);
	vec3 c = mix(ground.rgb, mix(colour.rgb, crest.rgb, crest.a * 0.6), halo * (mix(0.05, 0.07, night) + (mix(0.13, 0.26, night)) * bass * sounds + 0.10 * level));

	// Dust that the deep notes blow outward.
	if (dust > 0.001 && far > base) {
		for (int k = 0; k < 2; k++) {
			float n = k == 0 ? 72.0 : 44.0, s = k == 0 ? 9.0 : 6.0;
			vec2 q = vec2((a / PI * 0.5 + 0.5) * n, log(far) * s - drift * (k == 0 ? 2.2 : 3.4));
			vec2 cell = floor(q), id = vec2(mod(cell.x, n), cell.y) + float(k) * 71.0;
			float h = hash(id);
			if (h < 0.30) {
				vec2 at = cell + 0.25 + 0.5 * vec2(hash(id + 17.3), hash(id + 41.9));
				vec2 gone = (q - at) * vec2(2.0 * PI / n, 1.0 / s) * far;
				float size = (k == 0 ? 0.0055 : 0.0085) * (0.6 + h * 2.4);
				float there = smoothstep(size + dot_, size - dot_, length(gone));
				there *= smoothstep(base, base + 0.35, far) * exp(-(far - base) * 0.75) * dust;
				c = mix(c, mix(k == 0 ? mix(colour.rgb, crest.rgb, crest.a) : mix(colour.rgb, spray.rgb, spray.a), ink.rgb, 0.45), there * mix(0.62, 0.65, night));
			}
		}
	}

	// Two thinner bodies behind it, that follow later.
	for (int k = 0; k < 2; k++) {
		float f = k == 0 ? 1.0 : 0.0;
		vec2 w = waves(a + (k == 0 ? 1.9 : 4.1));
		float edge = base + 0.02 + w.x * 1.6 + mix(0.57, 0.62, f) * mix(mix(now.x, late.x, 0.6), late.x, f) + 0.035 * sounds * f;
		float slope = w.y * 1.6 + 0.58 * late.y * side;
		float d = (far - edge) / sqrt(1.0 + slope * slope / (far * far + 1e-4));
		float there = smoothstep(dot_, -dot_, d) * smoothstep(0.86, 0.93, far) * sounds;
		vec2 o = dome(d, 0.16);
		vec3 tone = mix(k == 0 ? cool.rgb : warm.rgb, colour.rgb, 0.25);
		tone = k == 0 ? mix(tone, spray.rgb, 0.85 * spray.a) : mix(tone, crest.rgb, 0.7 * crest.a);
		tone = mix(tone, mix(tone * 0.72, tone * 1.12, night), pow(o.y, 5.0));
		c = mix(c, tone, there * mix(0.34, 0.42, night) * (k == 0 ? 0.75 : 1.0));
	}

	// The body: a ring, higher outside than inside, and what it has let go of.
	float outer = base + wave.x + 0.56 * now.x, inner = 0.86 + 0.02 * bass - wave.x * 0.5 - 0.05 * now.x;
	float so = (wave.y + 0.56 * now.y * side) / max(far, 0.3), si = (-0.5 * wave.y - 0.05 * now.y * side) / max(far, 0.3);
	vec3 o = vec3((far - outer) / sqrt(1.0 + so * so), normalize(up - along * so));
	vec3 i = vec3((inner - far) / sqrt(1.0 + si * si), normalize(-up + along * si));
	// Inside, its edges are round: the greater of both, without a corner.
	float h = clamp(0.5 + 0.5 * (o.x - i.x) / 0.05, 0.0, 1.0);
	vec3 d = vec3(mix(i.x, o.x, h) + 0.05 * h * (1.0 - h) * 0.4, normalize(mix(i.yz, o.yz, h) + 1e-5));
	float wide = 0.17 + 0.12 * now.x;
	float thrown = 0.0;
	if (far > 0.8) for (int k = 0; k < 8; k++) {
		vec4 b = k < 4 ? dropsA[k] : dropsB[k - 4];
		if (b.z <= 0.0) continue;
		vec2 q = p - b.xy;
		float l = length(q);
		wide = mix(wide, b.z * 1.05, smoothstep(-0.04, 0.04, d.x - l + b.z));
		thrown = max(thrown, smoothstep(0.06, -0.03, l - b.z));
		d = melt(d, vec3(l - b.z, q / max(l, 1e-4)), 0.13);
	}

	float body = smoothstep(dot_, -dot_, d.x);
	// By day what lies on paper has a soft shade under it, away from the light.
	c = mix(c, mix(colour.rgb * 0.55, ground.rgb * 0.3, night), exp(-max(0.0, d.x - 0.012 * dot(d.yz, vec2(0.5, 0.86))) * 26.0) * mix(0.22, 0.35, night) * step(0.0, d.x + dot_));
	if (body > 0.0) {
		// How thick it is here, 0 at its edge: it is round all over, not flat with a rim.
		vec2 lie = dome(d.x, wide);
		vec3 n = normalize(vec3(d.yz * lie.y * 1.25, lie.x + 0.16));
		// Streams of its neighbours' colours that are drawn out along it and fold into each other.
		float r = far * 5.0, w = sin(2.0 * a + flow * 0.31) * 1.5 + sin(3.0 * a - flow * 0.43 + r * 0.6);
		float s = sin(r * 1.5 + w * 1.25 + 3.4 * now.x - flow * 0.5), q = sin(r * 2.7 - w * 1.7 + 2.0 * a + flow * 0.37);
		vec3 tone = mix(colour.rgb, warm.rgb, smoothstep(0.05, 0.95, s) * 0.60);
		tone = mix(tone, cool.rgb, smoothstep(0.25, 1.0, -s) * 0.32);
		// The loud notes come up in their own colour, most of it at the outer edge.
		tone = mix(tone, crest.rgb, crest.a * smoothstep(0.08, 0.42, now.x) * mix(0.35, 1.0, smoothstep(0.9, outer, far)));
		tone = mix(tone, spray.rgb, spray.a * thrown);
		float vein = smoothstep(0.55, 1.0, q) * 0.5;
		vec3 lamp = normalize(vec3(-0.45, -0.78, 0.55));
		float lit = dot(n, lamp), under = max(0.0, dot(d.yz, vec2(0.50, 0.86)));
		// Thick, it is deep; thin, the light goes through.
		vec3 deep = mix(tone * tone * 0.74, tone * tone * 0.50, night);
		vec3 fluid = mix(tone, deep, smoothstep(0.25, 1.0, lie.x) * mix(0.55, 0.66, night));
		fluid = mix(fluid, tone * 1.06, vein * 0.42);
		fluid *= mix(0.80, 1.10, clamp(0.5 + 0.6 * lit, 0.0, 1.0));
		fluid += tone * pow(lie.y, 2.5) * under * mix(0.20, 0.42, night);
		// The lamp, sharp, and the sky over it, wide and faint.
		float shine = dot(n, normalize(lamp + vec3(0.0, 0.0, 1.0)));
		fluid = mix(fluid, vec3(1.0), smoothstep(0.972, 0.996, shine) * 0.78);
		fluid = mix(fluid, vec3(1.0), pow(max(shine, 0.0), 14.0) * 0.16);
		fluid = mix(fluid, vec3(1.0), smoothstep(0.90, 1.0, dot(n, normalize(vec3(0.52, 0.80, 0.30)))) * mix(0.20, 0.26, night));
		c = mix(c, fluid, body);
	}
	// Less than a step of 255, so that no light has bands.
	c += (hash(gl_FragCoord.xy) - 0.5) / 255.0;
	fragColor = vec4(c, 1.0) * qt_Opacity;
}
