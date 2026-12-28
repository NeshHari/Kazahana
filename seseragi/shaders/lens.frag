#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float roundness;
	vec2 area;
	// What of the picture lies in the middle, and how much of it is seen.
	vec2 midst;
	vec2 fit;
	// How big the body is before it gives way, and how: water.mjs, WOBBLE. The sway is
	// in pixels here.
	vec2 body;
	vec2 sway;
	vec2 drawn;
	vec2 pear;
	vec4 tint;
	vec4 edge;
	vec4 shade;
	float shadeSize;
	float shadeDrop;
	float settled;     // 1: the picture lies as flat and as large as in the fluid under it
};
layout(binding = 1) uniform sampler2D picture;

// How much farther or nearer the rim is than on the plain body the way c points, and how
// that changes as one goes round.
vec2 give(vec2 c) {
	vec2 e = c / max(length(c), 0.001);
	vec2 two = vec2(e.x * e.x - e.y * e.y, 2.0 * e.x * e.y);
	vec2 three = vec2(e.x * two.x - e.y * two.y, e.y * two.x + e.x * two.y);
	return vec2(1.0 + dot(drawn, two) + dot(pear, three),
		2.0 * (drawn.y * two.x - drawn.x * two.y) + 3.0 * (pear.y * three.x - pear.x * three.y));
}
// How far it is to the rim, below nothing inside.
float rimmed(vec2 c, vec2 g, float radius) {
	vec2 q = abs(c / g.x) - body * 0.5 + radius;
	float d = length(max(q,0.0)) + min(max(q.x,q.y),0.0) - radius;
	return d * g.x / sqrt(1.0 + g.y * g.y / (g.x * g.x));
}

// A shallow meniscus. Bend the image most at the rim. As it spreads
// back into the tile both refraction and the two glints disappear.
void main() {
	vec2 p = (qt_TexCoord0 - 0.5) * area, c = p - sway;
	vec2 h = body * 0.5, g = give(c);
	float radius = mix(min(14.0, min(h.x,h.y)), min(h.x,h.y), roundness);
	float d = rimmed(c, g, radius);
	float inside = 1.0 - smoothstep(-1.2,0.0,d);
	vec4 under = vec4(0.0);
	if (inside < 1.0) {
		vec2 low = c - vec2(0.0, shadeDrop);
		float s = 1.0 - smoothstep(-shadeSize * 0.5, shadeSize, rimmed(low, give(low), radius));
		float line = 1.0 - smoothstep(0.0, 1.2, d);
		under = shade * s * s;
		under = edge * line + under * (1.0 - edge.a * line);
	}
	if (inside <= 0.0) { fragColor = under * qt_Opacity; return; }
	vec2 n = c / g.x / max(h,vec2(1.0));
	float lip = exp(min(0.0,d) / max(1.0, radius*0.105));
	// The middle of the picture stays under the hand; the farther out, the more it goes
	// with the rim.
	float outer = min(1.0, dot(n, n));
	vec2 at = (p - sway * mix(outer, 1.0, settled)) / mix(1.0, g.x, outer) / max(h,vec2(1.0));
	vec2 uv = midst + at * 0.5 * fit * (1.0 - roundness*(0.035*(1.0-settled) + 0.18*lip));
	// Beyond its picture there is more of the same, but not of the window's border.
	float brim = 0.02 * settled;
	vec3 base = texture(picture, clamp(uv, brim, 1.0 - brim)).rgb;
	vec2 ray = normalize(n + vec2(0.00001));
	float sun = dot(ray,vec2(-0.6,-0.8));
	float shine = pow(max(0.0,sun),9.0) + 0.65*pow(max(0.0,-sun),14.0);
	float rim = exp(-abs(d + 2.0)*0.7);
	vec3 glass = mix(base,tint.rgb,0.28*lip) * (1.0 - lip*0.46);
	// Broad sky reflection above, a narrow caustic on the opposite side.
	vec2 glint = (n - vec2(-0.37,-0.70)) * vec2(4.0,10.0);
	glint.y += glint.x*0.95;
	glass = mix(glass, vec3(1.0), 0.64*exp(-dot(glint,glint)));
	float arc = exp(-abs(d+radius*0.085)*0.29);
	glass += tint.rgb * arc * 0.37 * pow(max(0.0,-sun),5.0);
	glass += vec3(0.14 + 0.8*shine)*rim + (0.35*shine)*lip;
	fragColor = (vec4(mix(base,glass,roundness),1.0) * inside + under * (1.0 - inside)) * qt_Opacity;
}
