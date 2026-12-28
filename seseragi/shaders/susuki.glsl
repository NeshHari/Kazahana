// What susuki.vert and susuki.frag share, and meadow.vert and meadow.frag: the numbers from the springs, and
// where every blade of grass and every firefly is.
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float light;
	float quality;
	float mistFlow;
	float parallax;
	float partAmt;
	float wakeAmt;
	float sunShift;
	float windBias;
	float dress;     // which of the scene's two sets of colours, 0 or 1 (LivingScene.qml)
	vec2 area;
	vec2 origin;
#ifdef MEADOW
	vec4 room;       // which part of the picture this is, in shares of it
	vec4 tuft;       // some blades more: about which root, how far to either side, and how much of them is there
#endif
};

// A colour of the scene, by night and by day, in its first set and in its second.
vec3 worn(vec3 night, vec3 day, vec3 night2, vec3 day2) { return mix(mix(night, day, light), mix(night2, day2, light), dress); }
// Ukiyo's, then Gruvbox's. These are the ones the nearest grass is drawn with: the moon or the sun, its glow, and the blades.
vec3 discColour() { return worn(vec3(0.941, 0.898, 0.784), vec3(0.812, 0.290, 0.173), vec3(0.945, 0.831, 0.592), vec3(0.804, 0.318, 0.125)); }
vec3 glowColour() { return worn(vec3(0.255, 0.464, 0.637), vec3(0.941, 0.698, 0.525), vec3(0.502, 0.369, 0.157), vec3(0.949, 0.757, 0.408)); }
vec3 nearColour() { return worn(vec3(0.014, 0.040, 0.073), vec3(0.184, 0.165, 0.200), vec3(0.063, 0.071, 0.063), vec3(0.243, 0.169, 0.110)); }
// In the second set the plumes have a colour of their own, and each layer catches another light: here rust and orange.
vec3 nearBody(vec3 blade, float plume) { return blade + dress * plume * mix(vec3(0.390, 0.196, 0.050), vec3(0.290, 0.095, 0.000), light); }
vec3 nearRim(vec3 rimC) { return mix(rimC, mix(vec3(0.918, 0.545, 0.275), vec3(0.835, 0.400, 0.110), light), dress); }
// The nearest grass at a distance d from the disc, lit by so much. Before the second set's sun, orange itself, it stays dark.
vec3 nearGrass(float plume, float d, float rad, vec3 rimC, float lit) {
	float before = dress * light * (1.0 - smoothstep(rad * 0.98, rad * 1.22, d));
	return mix(nearBody(nearColour(), plume * (1.0 - 0.30 * before)), nearRim(rimC), lit * (1.0 - 0.92 * before));
}

// Pure hash & smooth value noise (no textures, zero tiling repeat, crisp at any DPI)
float hash12(vec2 p) {
	vec3 p3 = fract(vec3(p.xyx) * 0.1031);
	p3 += dot(p3, p3.yzx + 33.33);
	return fract((p3.x + p3.y) * p3.z);
}

// Four of a blade's own numbers at once: hash12 of (cell, row) beside four places.
vec4 hash4(float cell, float row) {
	vec4 px = fract((cell + vec4(1.7, 7.3, 19.1, 29.7)) * 0.1031), py = fract((row + vec4(3.1, 11.9, 5.3, 17.3)) * 0.1031);
	vec4 d = px * (py + 33.33) + py * (px + 33.33) + px * (px + 33.33);
	return fract(((px + d) + (py + d)) * (px + d));
}

// Local grass-bend wind at root coordinate rx:
// Combines prevailing breeze, real weather windBias, travelling horizontal wave
// across neighbouring blades (workspace switch), and radial parting away from origin.x.
float layerWind(float rx, float baseWind, float layerPhase, float waveAmp, float gustX) {
	float w = baseWind + windBias * 0.40 + clamp(parallax * 0.30, -0.52, 0.52);
	// Travelling horizontal phase delay: mistFlow carries travel direction smoothly
	float wave = sin(rx * 5.2 - mistFlow * 7.2 + layerPhase)
	           + 0.35 * sin(rx * 10.6 - mistFlow * 10.4 + layerPhase * 1.6);
	w += wave * waveAmp * 0.38;
	// Radial window-close/open gust parting blades outward away from origin.x
	float dxG = rx - gustX;
	float gBell = exp(-(dxG * dxG) / (0.32 * 0.32));
	float pClamped = clamp(partAmt, -1.2, 1.35);
	w += (dxG / (0.10 + abs(dxG))) * gBell * pClamped * 1.40;
	return clamp(w, -1.35, 1.85);
}

// One layer of the meadow. Far, middle and near.
struct Layer {
	float seed, cellW;
	int blades;               // in a cell
	float hMin, hMax, baseY, baseWind, widthNorm, plumeProb, plumeScale, phase, gust, depth;
};
Layer layerOf(int i) {
	if (i == 0) return Layer(711.0, 0.082, 4, 0.16, 0.31, 0.94, 0.52, 0.00167, 0.26, 0.056, 0.4, 0.82, 0.032);
	if (i == 1) return Layer(722.0, 0.092, 3, 0.20, 0.42, 0.99, 0.68, 0.00233, 0.44, 0.076, 1.9, 1.00, 0.068);
#ifdef MEADOW
	if (i == 3) return Layer(746.0, 0.080, 3, 0.300, 0.405, 1.03, 0.70, 0.00290, 0.62, 0.070, 2.6, 1.08, 0.108);
#endif
	return Layer(733.0, 0.118, 3, 0.22, 0.48, 1.03, 0.78, 0.00325, 0.48, 0.092, 3.4, 1.12, 0.115);
}
float waves() { return clamp(abs(parallax) * 0.72 + windBias * 0.24 + abs(partAmt) * 0.12 + wakeAmt * 0.10, 0.0, 1.0); }
float windAt(float rx, Layer l, float R) { return layerWind(rx, l.baseWind, l.phase, waves() * l.gust, origin.x * R + parallax * l.depth); }

struct Blade {
	float bx, by, hgt, bend;  // the root, and how high and how far over the tip is
	float plume, r0, r1, r3;  // the plume's length, and what makes it this one
};
Blade bladeOf(Layer l, float cell, int b, float R) {
	vec4 rnd = hash4(cell, float(b) * 13.7 + l.seed);
	Blade g;
	g.r0 = rnd.x; g.r1 = rnd.y; g.r3 = rnd.w;
	// Stratified organic root placement within the cell
	g.bx = (cell + (float(b) + 0.10 + 0.80 * rnd.x) / float(l.blades)) * l.cellW;
	g.by = l.baseY + rnd.y * 0.068;
	// Natural tussock height stagger: primary stalks rise tall, companion blades stay lower
	g.hgt = b == 0 ? mix(l.hMin * 1.14, l.hMax, rnd.z) : mix(l.hMin, l.hMax * 0.92, rnd.z);
	g.bend = windAt(g.bx, l, R) * g.hgt * (0.42 + 0.50 * rnd.w);
	g.plume = l.plumeScale * (0.72 + 0.56 * rnd.y);
	return g;
}
// Its fifth number: how thick it is, and whether it has a plume.
float fifth(Layer l, float cell, int b) { return hash12(vec2(cell + 41.3, float(b) * 13.7 + l.seed + 23.9)); }
vec2 plumeDir(Blade g) { return normalize(vec2(g.bend * 1.85, -g.hgt * 0.34)); }

// Smooth radial gust displacement for fireflies & sakura petals around window close/open
vec2 moteGust(vec2 p, vec2 ev, float pClamped) {
	vec2 dm = p - ev;
	float r2 = dot(dm, dm);
	float mBell = exp(-r2 / (0.42 * 0.42));
	vec2 outDir = dm * inversesqrt(r2 + 0.016);
	vec2 swirlDir = vec2(-outDir.y, outDir.x) * mix(-0.65, 1.0, light);
	return (outDir * 0.088 + vec2(0.0, -0.072) + swirlDir * 0.036) * mBell * pClamped;
}

// Fireflies (night) and petals (day): one in a cell, or none.
const float MOTES = 0.16;
vec2 moteDrift() {
	// Slow gentle breeze drift + depth parallax (zero at rest!)
	return vec2(
		-parallax * 0.082 + mistFlow * mix(0.055, 0.115, light) + windBias * mix(0.045, 0.095, light),
		mistFlow * mix(0.0, 0.022, light)
	);
}
float moteTop() { return mix(0.40, 0.14, light); }
float moteEnd() { return mix(0.94, 0.88, light); }
bool moteIn(vec2 cid) { return hash12(cid + vec2(751.3, 19.7)) >= mix(0.24, 0.42, light); }
float moteSize(vec2 cid) { return hash12(cid + vec2(83.7, 51.1)); }
float motePhase(vec2 cid) { return hash12(cid + vec2(131.1, 89.7)); }
// Where it is without the gust.
vec2 moteBase(vec2 cid) {
	vec2 jit = vec2(hash12(cid + vec2(11.3, 73.1)), hash12(cid + vec2(47.9, 29.3))) * 0.62 + 0.19;
	vec2 at = (cid + jit) * MOTES + moteDrift();
	// Soft night hover bob while in motion
	if (light < 0.5) at.y -= 0.014 * sin(mistFlow * 2.2 + motePhase(cid) * 6.283185) * clamp(abs(parallax) + abs(partAmt) + wakeAmt, 0.0, 1.0);
	return at;
}
float moteReach(float size) { return light < 0.5 ? (0.0023 + 0.0036 * size) * 10.2 : (0.0052 + 0.0044 * size) * 2.3; }
