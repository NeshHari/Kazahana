// The vertex shader of the meadow, for susuki.vert and meadow.vert.
layout(location = 0) in vec4 qt_Vertex;
layout(location = 1) in vec2 qt_MultiTexCoord0;
layout(location = 0) out vec2 qt_TexCoord0;
layout(location = 1) flat out uvec4 near;
layout(location = 2) flat out vec4 cells;
layout(location = 3) flat out float mote;

// The picture is drawn in tiles (GRID, as the mesh in LivingScene.qml and
// still.qml). For each, this finds the few blades and fireflies that reach into
// it, so that the pixels there need not go through all thirty and nine. Which
// corner speaks for a tile is up to the graphics system, so each looks a whole
// tile around itself.
#ifdef MEADOW
const vec2 GRID = vec2(32.0, 20.0);   // the mesh in the island's door/places/Meadow.qml
const int FIRST = 2, LAST = 3;
#else
const vec2 GRID = vec2(64.0, 40.0);
const int FIRST = 0, LAST = 2;
#endif

void main() {
	gl_Position = qt_Matrix * qt_Vertex;
	qt_TexCoord0 = qt_MultiTexCoord0;
	float H = max(1.0, area.y), R = area.x / H, aa = 1.35 / H;
	vec2 here = qt_MultiTexCoord0 * vec2(R, 1.0), box = vec2(R, 1.0) / GRID + 0.001;
#ifdef MEADOW
	here = (room.xy + qt_MultiTexCoord0 * room.zw) * vec2(R, 1.0); box = room.zw * vec2(R, 1.0) / GRID + 0.001;
#endif
	uint found[4] = uint[4](0u, 0u, 0u, 0u);
	float base[4] = float[4](0.0, 0.0, 0.0, 0.0);

	float push = abs(clamp(partAmt, -1.2, 1.35));
	for (int i = FIRST; i <= LAST; i++) {
		Layer l = layerOf(i);
		vec2 p = here + vec2(parallax * l.depth, 0.0);
		// The root of the blade that would pass here, from the wind here.
		float up = max(0.0, l.baseY + 0.03 - p.y);
		float lean = 0.67 * (0.15 * up + 0.85 * up * up / (0.5 * (l.hMin + l.hMax)));
		float w = windAt(p.x - windAt(p.x, l, R) * lean, l, R);
		float bias = clamp(w, -1.0, 1.0) * l.plumeScale * 0.26 * smoothstep(l.hMin * 0.45, l.hMax, up);
		int guess = int(floor((p.x - w * lean - bias) / l.cellW)), first = 0;
		if (p.y + box.y < l.baseY - l.hMax - l.plumeScale * 1.7) continue;
		// Where a window opens or closes the blades part, and beside each other stand some whose roots are far
		// apart. So the harder the gust, the more cells are asked, each first by the wind at its two sides: how far
		// a blade in it can lean at the height of this tile, and its plume beyond that.
		float top = min(up + 0.038 + box.y, l.hMax), low = clamp(l.baseY - p.y - box.y, 0.0, l.hMax);
		float most = 0.92 * top, least = 0.42 * low * (0.15 + 0.85 * low / l.hMax), slack = box.x + 0.012;
		int from = guess - 4 - int(ceil(4.0 * push)), to = guess + 5 + int(ceil(6.0 * push));
		float right = windAt(float(from) * l.cellW, l, R);
		for (int c = from; c <= to; c++) {
			float cell = float(c), left = right;
			right = windAt((cell + 1.0) * l.cellW, l, R);
			float lo = min(left, right) - 0.08, hi = max(left, right) + 0.08;
			if (p.x < cell * l.cellW + lo * (lo < 0.0 ? most : least) - l.plumeScale * (lo < 0.0 ? 1.6 : 0.7) - slack) continue;
			if (p.x > (cell + 1.0) * l.cellW + hi * (hi > 0.0 ? most : least) + l.plumeScale * (hi > 0.0 ? 1.6 : 0.7) + slack) continue;
			if (found[i] == 0u) first = c;
			// As many cells as a number has bits for: never more than that reach one tile.
			if ((c - first + 1) * l.blades > 32) break;
			for (int b = 0; b < l.blades; b++) {
				Blade g = bladeOf(l, cell, b, R);
#ifdef MEADOW
				if (i == 3 && abs(g.bx - tuft.x) > tuft.y) continue;
#endif
				bool hit = false;
				// The stalk, between the heights of this tile.
				float t0 = (g.by - p.y - box.y) / g.hgt, t1 = (g.by - p.y + box.y) / g.hgt;
				if (t1 >= 0.0 && t0 <= 1.05) {
					vec2 t = clamp(vec2(t0, t1), 0.0, 1.0);
					vec2 at = g.bx + g.bend * t * (0.15 + 0.85 * t) - p.x;
					float slope = g.bend * 1.85 / g.hgt;
					float wide = (l.widthNorm * 1.25 + 0.00032 + aa * 1.48) * sqrt(1.0 + slope * slope) + box.x;
					hit = min(at.x, at.y) < wide && max(at.x, at.y) > -wide;
				}
				// The plume, along its own direction and across it.
				vec2 q = p - vec2(g.bx + g.bend, g.by - g.hgt), dir = plumeDir(g);
				float along = dot(q, dir) / g.plume, across = abs(dot(q, vec2(-dir.y, dir.x))) / g.plume;
				float slackA = dot(box, abs(dir)) / g.plume, slackB = dot(box, abs(dir.yx)) / g.plume;
				if (along > -0.07 - slackA && along < 1.13 + slackA && across < 0.70 + slackB && fifth(l, cell, b) < l.plumeProb) hit = true;
				if (hit) found[i] |= 1u << uint((c - first) * l.blades + b);
			}
		}
		base[i] = float(first);
	}

	vec2 ev = vec2(origin.x * R, origin.y), drift = moteDrift();
	push = clamp(partAmt, -1.2, 1.35);
	vec2 q = here - drift;
	vec2 cid0 = floor((q - moteGust(q, ev - drift, push)) / MOTES) - 2.0;
	uint motes = 0u;
	if (FIRST == 0 && here.y > moteTop() - 0.12 - box.y && here.y < moteEnd() + 0.12 + box.y)
		for (int k = 0; k < 25; k++) {
			vec2 cid = cid0 + vec2(float(k % 5), float(k / 5));
			if (!moteIn(cid)) continue;
			vec2 at = moteBase(cid);
			vec2 far = abs(at + moteGust(at, ev, push) - here) - box;
			if (max(far.x, far.y) < moteReach(moteSize(cid))) motes |= 1u << uint(k);
		}
	near = uvec4(found[0], found[1], found[2], motes);
	cells = vec4(base[0], base[1], base[2], cid0.x);
	mote = cid0.y;
#ifdef MEADOW
	near.x = found[3]; cells.x = base[3];
#endif
}
