#version 440
#extension GL_GOOGLE_include_directive : require
#include "pool.glsl"
#include "lump.glsl"
// Up to six rounded boxes of one liquid. MOTION.md, "Liquid", says how its necks
// form and tear; where they are, pool.vert has worked out.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(location = 1) flat in vec4 neckB;
layout(location = 2) flat in vec4 neckC;
layout(location = 3) flat in vec4 neckD;
layout(location = 4) flat in vec4 neckE;
layout(location = 5) flat in vec4 neckF;
// How much each box gives, and how far from an edge a neck can change anything.
layout(location = 6) flat in vec4 lessAD;
layout(location = 7) flat in vec4 lessEF;
#ifdef MORE
layout(location = 8) flat in vec4 neckG;
layout(location = 9) flat in vec4 neckH;
layout(location = 10) flat in vec4 neckI;
layout(location = 11) flat in vec4 neckJ;
layout(location = 12) flat in vec4 neckK;
layout(location = 13) flat in vec4 lessGJ;
#endif

// How far it is to a box, less what that gives for its necks; below nothing inside.
float box(vec2 p, vec4 r, float radius, float less) {
	vec2 h = r.zw * 0.5;
	float round = min(radius, min(h.x, h.y));
	vec2 q = abs(p - r.xy - h) - h + round;
	return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - round + less;
}
// The same, with the way it grows in yz. That is worked out, not read off the
// pixels beside it: read off, it is one for every two by two of them, and the edge
// trembles as it moves.
vec3 sloped(vec2 p, vec4 r, float radius, float less) {
	vec2 h = r.zw * 0.5;
	return lump(p, r.xy + h, h, radius) + vec3(less, 0.0, 0.0);
}
// One more box for the liquid. The two run together where they are nearer than the
// neck's reach. That is strongest in the middle of the neck and gone beside it, and
// nothing where both face the same way: two edges in one line have no corner to
// fill, and would only swell.
void add(inout vec3 d, vec2 p, vec4 r, float radius, float less, vec4 neck) {
	if (r.z <= 0.5) return;
	vec3 b = sloped(p, r, radius, less);
	if (abs(d.x - b.x) >= neck.w) { d = d.x < b.x ? d : b; return; }
	d = run(d, b, neck.w * (1.0 - smoothstep(neck.z * 0.4, neck.z + neck.w, distance(p, neck.xy))));
}
vec3 pool(vec2 p) {
	vec3 d = u.a.z > 0.5 ? sloped(p, u.a, u.radiusA, lessAD.x) : vec3(1e4, 0.0, 1.0);
	add(d, p, u.b, u.radiusB, lessAD.y, neckB);
	add(d, p, u.c, u.radiusC, lessAD.z, neckC);
	add(d, p, u.d, u.radiusD, lessAD.w, neckD);
	add(d, p, u.e, u.radiusE, lessEF.x, neckE);
	add(d, p, u.f, u.radiusF, lessEF.y, neckF);
#ifdef MORE
	add(d, p, u.four[0], u.moreRadius, lessGJ.x, neckG);
	add(d, p, u.four[1], u.moreRadius, lessGJ.y, neckH);
	add(d, p, u.four[2], u.moreRadius, lessGJ.z, neckI);
	add(d, p, u.four[3], u.moreRadius, lessGJ.w, neckJ);
	add(d, p, u.last, u.moreRadius, lessEF.w, neckK);
#endif
	return d;
}
// Without necks: enough for all that is not at an edge.
float bare(vec2 p) {
	float d = u.a.z > 0.5 ? box(p, u.a, u.radiusA, lessAD.x) : 1e4;
	if (u.b.z > 0.5) d = min(d, box(p, u.b, u.radiusB, lessAD.y));
	if (u.c.z > 0.5) d = min(d, box(p, u.c, u.radiusC, lessAD.z));
	if (u.d.z > 0.5) d = min(d, box(p, u.d, u.radiusD, lessAD.w));
	if (u.e.z > 0.5) d = min(d, box(p, u.e, u.radiusE, lessEF.x));
	if (u.f.z > 0.5) d = min(d, box(p, u.f, u.radiusF, lessEF.y));
#ifdef MORE
	if (u.four[0].z > 0.5) d = min(d, box(p, u.four[0], u.moreRadius, lessGJ.x));
	if (u.four[1].z > 0.5) d = min(d, box(p, u.four[1], u.moreRadius, lessGJ.y));
	if (u.four[2].z > 0.5) d = min(d, box(p, u.four[2], u.moreRadius, lessGJ.z));
	if (u.four[3].z > 0.5) d = min(d, box(p, u.four[3], u.moreRadius, lessGJ.w));
	if (u.last.z > 0.5) d = min(d, box(p, u.last, u.moreRadius, lessEF.w));
#endif
	return d;
}
// And for the shadow: they run together evenly, so it has no necks and no creases.
float soft(float d, vec2 p, vec4 r, float radius, float less) {
	float reach = u.shadeSize * 0.7, b = box(p, r, radius, less), h = max(0.0, 1.0 - abs(d - b) / max(reach, 0.001));
	return min(d, b) - h * h * h * reach / 6.0;
}
float shaded(vec2 p) {
	float d = u.a.z > 0.5 ? box(p, u.a, u.radiusA, lessAD.x) : 1e4;
	if (u.b.z > 0.5) d = soft(d, p, u.b, u.radiusB, lessAD.y);
	if (u.c.z > 0.5) d = soft(d, p, u.c, u.radiusC, lessAD.z);
	if (u.d.z > 0.5) d = soft(d, p, u.d, u.radiusD, lessAD.w);
	if (u.e.z > 0.5) d = soft(d, p, u.e, u.radiusE, lessEF.x);
	if (u.f.z > 0.5) d = soft(d, p, u.f, u.radiusF, lessEF.y);
#ifdef MORE
	if (u.four[0].z > 0.5) d = soft(d, p, u.four[0], u.moreRadius, lessGJ.x);
	if (u.four[1].z > 0.5) d = soft(d, p, u.four[1], u.moreRadius, lessGJ.y);
	if (u.four[2].z > 0.5) d = soft(d, p, u.four[2], u.moreRadius, lessGJ.z);
	if (u.four[3].z > 0.5) d = soft(d, p, u.four[3], u.moreRadius, lessGJ.w);
	if (u.last.z > 0.5) d = soft(d, p, u.last, u.moreRadius, lessEF.w);
#endif
	return d;
}
// Each box has a colour of its own, and they mix where the boxes meet.
void dye(inout vec4 ink, inout float d, vec2 p, vec4 r, float radius, float less, vec4 tone) {
	if (r.z <= 0.5) return;
	float b = box(p, r, radius, less);
	ink = mix(ink, tone, smoothstep(-5.0, 7.0, d - b));
	d = min(d, b);
}
vec4 inks(vec2 p) {
	vec4 ink = u.color;
	if (u.toned < 0.5) return ink;
	float d = u.a.z > 0.5 ? box(p, u.a, u.radiusA, lessAD.x) : 1e4;
	dye(ink, d, p, u.b, u.radiusB, lessAD.y, u.toneB);
	dye(ink, d, p, u.c, u.radiusC, lessAD.z, u.toneC);
	dye(ink, d, p, u.d, u.radiusD, lessAD.w, u.toneD);
	dye(ink, d, p, u.e, u.radiusE, lessEF.x, u.toneE);
	dye(ink, d, p, u.f, u.radiusF, lessEF.y, u.toneF);
#ifdef MORE
	dye(ink, d, p, u.four[0], u.moreRadius, lessGJ.x, u.color);
	dye(ink, d, p, u.four[1], u.moreRadius, lessGJ.y, u.color);
	dye(ink, d, p, u.four[2], u.moreRadius, lessGJ.z, u.color);
	dye(ink, d, p, u.four[3], u.moreRadius, lessGJ.w, u.color);
	dye(ink, d, p, u.last, u.moreRadius, lessEF.w, u.color);
#endif
	return ink;
}
void main() {
	vec2 p = qt_TexCoord0 * u.area;
	// How big a pixel of the screen is here: half a unit on a screen of scale 2.
	float pixel = max(abs(dFdx(p.x)) + abs(dFdx(p.y)), 1e-4);
	float d = bare(p);
	// Deep inside there is only the colour. That is most of a panel.
	if (d < -3.5) { fragColor = inks(p) * u.qt_Opacity; return; }
	// A neck only ever adds, a sixth of its reach at most, so only a band along the
	// edges has to be looked at closely, and none where nothing holds on to anything.
	if (lessEF.z > 0.0 && d < lessEF.z) {
		vec3 f = pool(p);
		// Where two run together the field is flatter: make it a distance again.
		d = f.x / clamp(length(f.yz), 0.35, 1.0);
	}
	float fill = clamp(0.5 - d / pixel, 0.0, 1.0);
	vec4 result = vec4(0.0);
	if (fill > 0.0) {
		vec4 ink = inks(p);
		// The outline is two units wide, soft on both sides, and lies inside.
		// Colours come with their opacity already in them.
		float line = clamp(0.5 + (1.0 - abs(d + 1.0)) / pixel, 0.0, 1.0) * step(0.001, u.edge.a);
		result = mix(ink, u.edge + ink * (1.0 - u.edge.a), line) * fill;
	}
	if (u.shade.a > 0.0 && fill < 1.0 && d < u.shadeSize * 1.2 + abs(u.shadeDrop)) {
		float s = 1.0 - smoothstep(-u.shadeSize * 0.5, u.shadeSize, shaded(p - vec2(0.0, u.shadeDrop)));
		result += u.shade * s * s * (1.0 - result.a) * (1.0 - fill);
	}
	fragColor = result * u.qt_Opacity;
}
