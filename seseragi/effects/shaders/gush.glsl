// How something thick and clear looks in the light, for what is colour and not picture (Plunge).
// The light comes from where it does for Ooze. lump.glsl has how it runs together.
#include "../../shaders/lump.glsl"
const vec2 AWAY = vec2(0.45, 0.89);
vec4 over(vec4 top, vec4 under) { return top + under * (1.0 - top.a); }

// How much of its shadow falls there, 0 to 1. d: how far its edge is, negative inside, and which way
// that falls. `deep` is how far in it is at its highest, `tall` how high that is, `dot_` how big a
// dot is. All in one unit. It runs out to nothing, or its end was seen as an edge on bright ground.
float gloom(vec3 d, float deep, float tall, float dot_) {
	float s = max(0.0, d.x - 0.35 * deep * tall * dot(d.yz, AWAY)), end = 1.6 * deep + 10.0 * dot_;
	return exp(-s / (0.35 * deep + 3.0 * dot_)) * (1.0 - smoothstep(0.4 * end, end, d.x));
}

// The same, with the light in it. `shade` is the shadow that lies under it.
vec4 gush(vec3 d, float deep, float tall, float dot_, vec4 color, vec4 shine, vec4 shade) {
	float there = clamp(0.5 - d.x / dot_, 0.0, 1.0);
	vec4 all = there < 1.0 ? shade : vec4(0.0);
	if (there <= 0.0) return all;
	float y = 1.0 - clamp(-d.x / deep, 0.0, 1.0), high = sqrt(max(0.0, 1.0 - y * y));
	vec3 n = normalize(vec3(d.yz * y * y * tall * 1.6, high + 0.35));
	float away = dot(n.xy, AWAY);
	// Deep where it is thick, clear where one looks straight through it.
	vec3 ink = mix(color.rgb, color.rgb * color.rgb * 0.8, smoothstep(-0.3, 0.9, away));
	// The light that went through it gathers on the far side.
	ink = mix(ink, mix(color.rgb, vec3(1.0), 0.4), smoothstep(0.25, 0.8, away) * smoothstep(1.0, 0.7, y) * 0.8);
	// It comes from above, wide and soft, and with one small lamp in it.
	float lamp = max(0.0, dot(n, normalize(vec3(-0.40, -0.72, 0.75))));
	ink = mix(ink, vec3(1.0), 0.22 * smoothstep(0.75, 1.0, lamp));
	vec4 fluid = vec4(ink, 1.0) * mix(color.a, 0.97, y * y * y * y);
	fluid = over(shine * smoothstep(0.965, 0.995, lamp) * 0.9, fluid);
	return over(fluid * there, all * (1.0 - there));
}
