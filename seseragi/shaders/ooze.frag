#version 440
#extension GL_GOOGLE_include_directive : enable
// A drop of something thick that runs out in its basin: see Ooze.qml. Everything about its
// shape is worked out once a frame (oozeForm in water.mjs); here is only how it looks.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
// Colours come multiplied by their alpha.
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float corner;
	float spread;      // how far the sides stand out, for a drop wider than its basin
	float meet;        // how round it meets the sides
	float high;        // how high it stands, 1 to 0
	float gather;      // how much smaller the picture is in it than it lies there
	float hasPicture;
	vec2 area;
	vec2 lean;
	vec4 disc;         // middle, how far it has run, from its edge to its top
	vec3 along;        // the way it was drawn out, and how far it has run across that
	vec4 sides;
	vec4 seen;         // where the picture lies
	vec4 ink;
	vec4 shine;
	vec4 shade;
	vec4 bare;
};
layout(binding = 1) uniform sampler2D picture;
#include "lump.glsl"

vec4 over(vec4 top, vec4 under) { return top + under * (1.0 - top.a); }

void main() {
	vec2 p = qt_TexCoord0 * area;
	vec2 h = sides.zw * 0.5, q = p - sides.xy - h;
	float side = lump(q, vec2(0.0), h, corner).x, held = clamp(0.5 - side, 0.0, 1.0);
	if (held <= 0.0) { fragColor = vec4(0.0); return; }
	vec2 c = p - disc.xy;
	// How far off its edge is: exactly where it is round, and near its edge where it is not yet.
	vec2 t = vec2(dot(c, along.xy), dot(c, vec2(-along.y, along.x))), wide = vec2(disc.z, along.z);
	float f = length(t / wide), g = length(t / (wide * wide));
	vec2 up = g > 0.0 ? t / (wide * wide * g) : vec2(0.0, -1.0);
	vec3 front = vec3(g > 0.0 ? f * (f - 1.0) / g : -along.z, up.x * along.xy + up.y * vec2(-along.y, along.x));
	// What is in all of them: the front run together with the sides, from within. First the
	// upright ones, then the level ones: a box has a fold on its diagonal, and it would show.
	vec3 across = vec3(abs(q.x) - h.x, q.x < 0.0 ? -1.0 : 1.0, 0.0), down = vec3(abs(q.y) - h.y, 0.0, q.y < 0.0 ? -1.0 : 1.0);
	vec3 d = -run(run(-front, -across, meet), -down, meet);
	// Its round shoulder is where its edge is free; at the sides it only leans on them.
	float free = smoothstep(0.0, 0.3 * disc.w, d.x - across.x) * smoothstep(0.0, 0.3 * disc.w, d.x - down.x);
	float there = clamp(0.5 - d.x / clamp(length(d.yz), 0.5, 1.0), 0.0, 1.0);
	// The ground keeps to the basin, also where the drop still stands out of it.
	float ground = (1.0 - there) * clamp(0.5 - side - spread, 0.0, 1.0);
	vec4 all = bare * ground;

	if (there < 1.0 && d.x < disc.w) {
		// Its shadow, away from the light, on what it has not reached.
		float s = max(0.0, d.x - 5.0 * high * dot(d.yz, vec2(0.45, 0.89)));
		all = over(shade * 0.42 * high * exp(-s / (3.0 + 0.1 * disc.w)) * ground, all);
	}
	if (there > 0.0) {
		// How far in from its edge, 0 to 1 at the top, and how steep it is here: thick stuff
		// is round at its front and nearly flat behind. It is higher where it is thrown to.
		float x = clamp(-d.x / disc.w, 0.0, 1.0), y = 1.0 - x;
		float tall = high * (1.0 + 0.5 * dot(d.yz, lean)) * mix(0.2, 1.0, free);
		float steep = tall * y * y * (1.0 + 1.4 * y * y);
		vec4 fluid = vec4(0.0);
		if (hasPicture > 0.5) {
			// As through a thick lens: at the edge one sees what lies further in. It gives way by
			// less than a dot for each dot, or the letters there would be seen turned round.
			float bend = tall * y * y * disc.w * 0.33;
			float clear = max(smoothstep(0.4, 3.0, bend), smoothstep(1.0, 1.04, gather));
			if (clear > 0.0) {
				vec2 middle = seen.xy + seen.zw * 0.5, was = disc.xy;
				float k = clamp((gather - 1.0) * 2.0, 0.0, 1.0);
				vec2 at = mix(p, middle + (p - was) * gather, k) - d.yz * bend * gather;
				at = (at - seen.xy) / seen.zw;
				fluid = vec4(texture(picture, clamp(at, 0.0, 1.0)).rgb, 1.0) * clear;
			}
		}
		// Its own colour, deeper where it is thick, and dark where it turns from the light.
		float thick = high * (1.0 - y * y * y);
		fluid = over(ink * clamp(0.3 * thick + 0.6 * steep, 0.0, 1.0), fluid);
		vec3 n = normalize(vec3(d.yz * steep * 1.5, 1.0));
		float away = max(0.0, dot(n.xy, vec2(0.45, 0.89)));
		fluid = over(shade * 0.5 * away * away, fluid);
		// The lamp on its shoulder, wide and soft, and the light that gathers on the far side.
		float lamp = max(0.0, dot(n, normalize(vec3(-0.36, -0.62, 0.95))));
		float gloss = smoothstep(0.93, 1.0, lamp) * smoothstep(0.02, 0.3, steep) * 0.85;
		float glow = away * smoothstep(0.0, 0.3, x) * y;
		vec4 own = mix(ink / max(ink.a, 0.001), vec4(1.0), 0.25) * min(1.0, 1.3 * ink.a);
		fluid = over(own * clamp(glow, 0.0, 1.0), fluid);
		fluid = over(shine * gloss, fluid);
		all = over(fluid * there, all);
	}
	fragColor = all * held * qt_Opacity;
}
