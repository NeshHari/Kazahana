#version 440
#extension GL_GOOGLE_include_directive : require
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	// All lengths are in heights of the screen. Which part of it this is, how wide it is, and how big a dot.
	vec4 part;
	float ratio;
	float pixel;
	// How far the front has come, and where the hollow behind it begins: below nothing it is not open.
	float front;
	float hollow;
	// How far the rim swings, and what turns that.
	float sway;
	float turn;
	float clock;
	// 1 is honey, less is clear. What of the colour stays behind for a moment, and how the picture is drawn in.
	float thick;
	float film;
	float pull;
	// How large the drop is that the picture has in it.
	float below;
	// 1: the picture lies all round it. 0: there is only the drop.
	float old;
	float cast_;
	vec2 at;
	vec4 color;
	vec4 shine;
	vec4 shade;
};
layout(binding = 1) uniform sampler2D before;
#include "gush.glsl"

vec3 seen(vec2 p) { return texture(before, clamp(p / vec2(ratio, 1.0), 0.0, 1.0)).rgb; }
// How far the rim is out that way, and how that changes as one goes round: a few slow waves
// that run against each other. Powers of the direction, so that no angle has to be found.
vec2 swing(vec2 e) {
	vec2 two = vec2(e.x * e.x - e.y * e.y, 2.0 * e.x * e.y), three = vec2(e.x * two.x - e.y * two.y, e.y * two.x + e.x * two.y);
	vec2 five = vec2(two.x * three.x - two.y * three.y, two.y * three.x + two.x * three.y);
	vec3 a = vec3(turn + clock * 4.6, turn * 1.7 - clock * 3.4, turn * 0.6 + clock * 5.2), c = cos(a), s = sin(a), k = vec3(0.45, 0.35, 0.2);
	vec3 up = vec3(two.y, three.y, five.y), on = vec3(two.x, three.x, five.x);
	return sway * vec2(dot(k, up * c + on * s), dot(k * vec3(2.0, 3.0, 5.0), on * c - up * s));
}

// What was there lies all round as a picture, and opens behind the ring of a thick clear liquid:
// through the ring one sees the picture bent, behind it lies what is there now.
void main() {
	vec2 p = part.xy + qt_TexCoord0 * part.zw, c = p - at;
	float r = length(c);
	vec2 dir = r > 1e-5 ? c / r : vec2(0.0, 1.0), side = vec2(-dir.y, dir.x), w = swing(dir);
	float out_ = r - front - w.x, in_ = hollow + 0.5 * w.x - r;
	bool ahead = out_ > in_;
	vec2 up = normalize(dir - side * w.y / max(r, 0.04));
	vec3 d = ahead ? vec3(out_, up) : vec3(in_, -up);
	float deep = max(0.5 * (front - hollow), 1e-3), there = clamp(0.5 - d.x / pixel, 0.0, 1.0);
	vec3 ink = color.rgb / max(color.a, 0.001);
	vec4 all = vec4(0.0);
	if (there < 1.0) {
		// At the very rim the liquid draws the picture in.
		if (!ahead) all = vec4(ink, 1.0) * film * exp(-in_ * 9.0);
		else if (old > 0.5) all = vec4(seen(p - up * pull * exp(-max(out_, 0.0) * 30.0)), 1.0);
		all = over(shade * cast_ * gloom(d, deep, 1.0, pixel), all);
	}
	if (there > 0.0) {
		float y = 1.0 - clamp(-d.x / deep, 0.0, 1.0), high = sqrt(max(0.0, 1.0 - y * y)), rim = y * y * y * y;
		// Where the hollow is just about to open, light would run together in one dot.
		vec3 n = normalize(vec3(d.yz * y * y * 1.6 * smoothstep(0.0, 0.03, r), high + 0.35));
		float away = dot(n.xy, AWAY);
		// The light in it is that of Plunge: from above, gathered again on the far side, and one small lamp.
		vec3 deepest = mix(ink, ink * ink * 0.8, smoothstep(-0.3, 0.9, away));
		deepest = mix(deepest, mix(ink, vec3(1.0), 0.45), smoothstep(0.25, 0.8, away) * smoothstep(1.0, 0.7, y) * 0.8);
		float lamp = max(0.0, dot(n, normalize(vec3(-0.40, -0.72, 0.75))));
		deepest = mix(deepest, vec3(1.0), 0.2 * smoothstep(0.75, 1.0, lamp));
		vec3 body = deepest;
		if (thick < 1.0) {
			// A lens: the nearer the rim, the further in is what one sees, and the colours part a little.
			vec2 bend = -d.yz * y * y * deep * 0.62;
			vec3 through = vec3(seen(p + bend * 0.97).r, seen(p + bend).g, seen(p + bend * 1.03).b);
			// Over the picture's own drop it stays honey, or that one's edge was seen in it.
			float much = mix(1.0, thick, smoothstep(below * 0.95, below * 1.5 + 0.001, length(p + bend - at)));
			body = mix(through, deepest, mix(much, max(much, 0.5), rim));
		}
		vec4 fluid = over(shine * smoothstep(0.955, 0.995, lamp) * 0.9, vec4(body, 1.0));
		all = fluid * there + all * (1.0 - there);
	}
	fragColor = all * qt_Opacity;
}
