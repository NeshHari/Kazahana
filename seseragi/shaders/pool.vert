#version 440
#extension GL_GOOGLE_include_directive : require
#include "pool.glsl"
#ifdef MORE
const int BOXES = 11;
#else
const int BOXES = 6;
#endif
// Where the necks of Pool's boxes are, once for each corner of the picture and not
// for each pixel. Here and not in JavaScript: what that throws away on every step has
// to be cleaned up, and a clean-up is a frame that comes late.
// seseragi/tests/liquid.mjs runs this very text, so it keeps to plain sums.
layout(location = 0) in vec4 qt_Vertex;
layout(location = 1) in vec2 qt_MultiTexCoord0;
layout(location = 0) out vec2 qt_TexCoord0;
layout(location = 1) flat out vec4 neckB;
layout(location = 2) flat out vec4 neckC;
layout(location = 3) flat out vec4 neckD;
layout(location = 4) flat out vec4 neckE;
layout(location = 5) flat out vec4 neckF;
// How much each box gives, and how far from an edge a neck can change anything.
layout(location = 6) flat out vec4 lessAD;
layout(location = 7) flat out vec4 lessEF;

#ifdef MORE
layout(location = 8) flat out vec4 neckG;
layout(location = 9) flat out vec4 neckH;
layout(location = 10) flat out vec4 neckI;
layout(location = 11) flat out vec4 neckJ;
layout(location = 12) flat out vec4 neckK;
layout(location = 13) flat out vec4 lessGJ;
#endif

vec4 box[BOXES];
float pull[BOXES];
// x and y: the middle of the neck to the nearest box before; z: how far to the side
// it is strong; w: its reach, 0 for none.
vec4 neck[BOXES];
// How much each side of a box draws in for the necks it has.
float by[BOXES];

// They let go of each other at this share of the reach, and then the ends draw in,
// until at this one nothing is left of it.
const float TEARS = 0.3333333;
const float GONE = 0.38;
// The thinnest a neck gets, as a share of the reach.
const float LEAST = 0.3;
// The most a side draws in, in pixels.
const float MOST = 1.5;

// How far a box stands out of another, at the side where it does the most.
float beyond(vec4 p, vec4 q) {
	return max(max(q.x - p.x, p.x + p.z - q.x - q.z), max(max(q.y - p.y, p.y + p.w - q.y - q.w), 0.0));
}
void necks(float volume) {
	for (int i = 0; i < BOXES; i++) { neck[i] = vec4(0.0, 0.0, 0.0, 0.0); by[i] = 0.0; }
	for (int i = 1; i < BOXES; i++) {
		vec4 p = box[i];
		float reach = pull[i];
		if (p.z <= 0.5 || p.w <= 0.5 || reach <= 0.0) continue;
		int to = -1;
		float gap = 0.0, deep = 0.0, side = 0.0, x = 0.0, y = 0.0;
		for (int j = 0; j < i; j++) {
			vec4 q = box[j];
			if (q.z <= 0.5 || q.w <= 0.5) continue;
			// Along each axis: the stretch they share, or the gap when it is negative.
			float x0 = max(q.x, p.x), x1 = min(q.x + q.z, p.x + p.z), y0 = max(q.y, p.y), y1 = min(q.y + q.w, p.y + p.w);
			float gx = max(0.0, x0 - x1), gy = max(0.0, y0 - y1), g = sqrt(gx * gx + gy * gy), in_ = max(0.0, min(x1 - x0, y1 - y0));
			if (to >= 0 && (g > gap || g == gap && in_ <= deep)) continue;
			to = j; gap = g; deep = in_; x = (x0 + x1) / 2.0; y = (y0 + y1) / 2.0;
			side = max(0.0, x1 - x0 < y1 - y0 ? y1 - y0 : x1 - x0) / 2.0;
		}
		if (to < 0 || gap >= reach * GONE) continue;
		// 0 where they touch, 1 where it tears.
		float part = min(1.0, gap / (reach * TEARS)), thin = reach * LEAST;
		float strong = thin + (side + reach - thin) * (1.0 - part) * (1.0 - part) + 4.0 * deep;
		// One that lies wholly in the other, or as good as, is a part of it: there is
		// no edge of its own to run together with.
		float own = min(1.0, min(beyond(box[to], p), beyond(p, box[to])) / (reach * 0.5));
		// Torn, its two ends draw in at once: what has parted is whole.
		float left = min(1.0, (GONE - gap / reach) / (GONE - TEARS)), back = left * left * (3.0 - 2.0 * left);
		neck[i] = vec4(x, y, strong, reach * own * back);
		// How much is in it, fitted to what is filled: the corners, and between two
		// long sides the most when it is half drawn out.
		float much = volume * own * back * max(0.0, 1.0 - deep / reach) * reach * reach * (0.14 - 0.04 * part + 0.42 * min(2.8, side / reach) * part * (1.0 - part));
		// Half from each, all round but for the side that the neck is on.
		by[i] = min(MOST, by[i] + much / 2.0 / (2.0 * (p.z + p.w) - 2.0 * side));
		by[to] = min(MOST, by[to] + much / 2.0 / (2.0 * (box[to].z + box[to].w) - 2.0 * side));
	}
}
void main() {
	box[0] = u.a; box[1] = u.b; box[2] = u.c; box[3] = u.d; box[4] = u.e; box[5] = u.f;
	pull[0] = 0.0; pull[1] = u.reachB; pull[2] = u.reachC; pull[3] = u.reachD; pull[4] = u.reachE; pull[5] = u.reachF;
#ifdef MORE
	for (int i = 0; i < 4; i++) box[6 + i] = u.four[i];
	box[10] = u.last;
	for (int i = 6; i < 11; i++) pull[i] = u.moreReach;
#endif
	necks(u.volume);
	neckB = neck[1]; neckC = neck[2]; neckD = neck[3]; neckE = neck[4]; neckF = neck[5];
	float widest = max(max(max(neckB.w, neckC.w), max(neckD.w, neckE.w)), neckF.w);
#ifdef MORE
	neckG = neck[6]; neckH = neck[7]; neckI = neck[8]; neckJ = neck[9]; neckK = neck[10];
	widest = max(widest, max(max(max(neckG.w, neckH.w), max(neckI.w, neckJ.w)), neckK.w));
	lessGJ = vec4(by[6], by[7], by[8], by[9]);
	lessEF = vec4(by[4], by[5], widest > 0.0 ? widest / 6.0 + 2.0 : 0.0, by[10]);
#else
	lessEF = vec4(by[4], by[5], widest > 0.0 ? widest / 6.0 + 2.0 : 0.0, 0.0);
#endif
	lessAD = vec4(by[0], by[1], by[2], by[3]);
	qt_TexCoord0 = qt_MultiTexCoord0;
	gl_Position = u.qt_Matrix * qt_Vertex;
}
