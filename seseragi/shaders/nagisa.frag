#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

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
	// Only the lock and the login set these (door/places/Nagisa.qml); on the desktop they are 0.
	vec4 perch;    // where the bird stands: x, y as below, one of its own units, and how dark its shadow is
	float tide;    // a wave comes up, 0 to 1
	float raked;   // how much further than at rest the sand is raked in rings round the great stone
	float ripple;  // a ring on its way through the sand: how far from the stone it is,
	float swept;   // and how strong
	float away;    // the plovers fly out over the sea and come round again, 0 to 1
	float hushed;  // where something is written the sea has no lines
	vec4 hush;     // there: the middle and half the size, as shares of the picture
};

// The bird's shadow, away from the light: `low` is how far below its feet the ground is.
float under(vec2 p, float low) {
	if (perch.w <= 0.0) return 0.0;
	vec2 d = (p - perch.xy - vec2(0.75569, 0.65493) * low) / perch.z;
	float far = smoothstep(1.12, 0.84, length((d - vec2(30.0, 6.0)) / vec2(66.0, 36.0)));
	return perch.w * far;
}

// Nagisa, the water's edge. The shore from above: the fans of the sea break loose and run out over raked sand.
// By night the surf glows with umihotaru, the blue sea sparks of Japan's coasts.
const float PI = 3.14159265;

// Chance for a cell of a grid: two whole numbers stirred together.
float chance(vec2 cell, int which) {
	uint a = uint(int(cell.x) + 40000), b = uint(int(cell.y) + 40000);
	uint h = a * 2654435769u + uint(which) * 3144134277u;
	h = (h ^ (h >> 14) ^ b) * 1779033703u;
	h = (h ^ (h >> 15)) * 2246822519u;
	h = (h ^ (h >> 12)) * 3266489917u;
	return float((h ^ (h >> 16)) >> 8) / 16777216.0;
}
float noise(vec2 p, int which) {
	vec2 i = floor(p), f = p - i;
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(chance(i, which), chance(i + vec2(1, 0), which), f.x),
		mix(chance(i + vec2(0, 1), which), chance(i + 1.0, which), f.x), f.y);
}
float cloud(vec2 p, int which) {
	return noise(p, which) * 0.53 + noise(p * 2.03 + 7.1, which + 1) * 0.27 + noise(p * 4.1 + 3.7, which + 2) * 0.13 + noise(p * 8.3, which + 3) * 0.07;
}
vec3 hex(int c) { return vec3(float((c >> 16) & 255), float((c >> 8) & 255), float(c & 255)) / 255.0; }
// Each colour for the two sets, by `dress`: Catppuccin first, then Rosé Pine.
vec3 pick(int one, int two) { return hex(dress < 0.5 ? one : two); }
vec3 duo(int night, int day) { return light < 0.5 ? hex(night) : hex(day); }
vec3 duo(int night, int day, int night2, int day2) { return light < 0.5 ? pick(night, night2) : pick(day, day2); }
float lum(vec3 c) { c = mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c)); return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

// Cells of foam: how far a spot is from the wall between two bubbles.
float wall(vec2 p, int which) {
	vec2 i = floor(p), f = p - i;
	float a = 9.0, b = 9.0;
	for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
		vec2 g = vec2(x, y);
		vec2 d = g + 0.12 + 0.76 * vec2(chance(i + g, which), chance(i + g, which + 1)) - f;
		float l = length(d);
		if (l < a) { b = a; a = l; } else b = min(b, l);
	}
	return b - a;
}

// A plover on the wing, wings 1 to each side. Below 0 inside.
float bird(vec2 q, float beat) {
	float x = abs(q.x), bend = beat * (0.80 * x - 0.95 * x * x);
	float wing = abs(q.y + bend - 0.22 * x * x) - 0.21 * (1.0 - x) * (0.75 + 1.1 * x);
	float body = (length(vec2(q.x / 0.13, (q.y - 0.10) / 0.42)) - 1.0) * 0.13;
	return min(max(wing, x - 1.0), body);
}

// `stands` is the bird's shadow on the stone, and how dark. Nobody writes there, so it comes after the rest.
vec4 finish(vec3 col, vec2 uv, vec4 stands) {
	// By day no spot may be darker than writing on it can bear.
	if (light > 0.5) { float l = lum(col); if (l < 0.580) {
		vec3 c = mix(col / 12.92, pow((col + 0.055) / 1.055, vec3(2.4)), step(0.04045, col));
		c = mix(c, vec3(1.0), (0.580 - l) / (1.0 - l));
		col = 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055;
	} }
	col = mix(col, stands.rgb, stands.a);
	vec2 px = floor(uv * area);
	col += (chance(px, 90) + chance(px, 91) - 1.0) / 255.0;
	return vec4(clamp(col, 0.0, 1.0), 1.0) * qt_Opacity;
}

// The edge of a sheet of water: round lobes with sharp corners between them. `w` is
// about as wide as one lobe.
float lobes(float s, float w, int which) {
	float i = floor(s / w), m = -9.0;
	for (float k = -1.0; k <= 1.0; k++) {
		float a = chance(vec2(i + k, 3.0), which), b = chance(vec2(i + k, 8.0), which);
		float c = (i + k + 0.5 + 0.34 * (a - 0.5)) * w;
		m = max(m, 0.40 * b * w - (s - c) * (s - c) / (w * (0.95 + 0.4 * a)));
	}
	return m;
}

const vec2 ALONG = vec2(0.849896, -0.526936), DOWN = vec2(0.526936, 0.849896);
// Across the shore: below 0 the sea, above 0 the sand.
float across(vec2 p) {
	float s = dot(p, ALONG);
	return dot(p, DOWN) + 0.085 * sin(s * 2.6 + 0.5) - 0.05 * s * s - 0.02;
}

void main() {
	vec2 uv = qt_TexCoord0;
	bool day = light > 0.5;
	float H = max(1.0, area.y), R = area.x / H;
	// An upright screen sees more of the shore, not a narrow piece of it.
	float zoom = max(1.0, 1.30 / R);
	float aa = 1.2 * zoom / H;
	vec2 p = vec2((uv.x - 0.5) * R, uv.y - 0.5) * zoom;
	float s = dot(p, ALONG), n = across(p);

	// ---- What moves. All of it is 0 at rest but the tide's level, which the hour sets.
	// A change of workspace lets the tide run in, whichever way it goes, and the swell
	// travels along the shore in that direction. It draws back to where it was.
	float side = clamp(parallax, -1.2, 1.2), part = clamp(partAmt, -1.2, 1.2), wake = clamp(wakeAmt, 0.0, 1.0);
	float gust = 1.0 + 0.25 * clamp(windBias, 0.0, 1.0);
	float rush = side * side / (side * side + 0.02) * gust;
	float swell = 0.72 + 0.42 * sin(s * 2.6 - mistFlow * 3.4);
	// Where a window closed the water rises; over sand, at the nearest water.
	vec2 at = vec2((origin.x - 0.5) * R, origin.y - 0.5) * zoom;
	at -= DOWN * max(0.0, across(at) + 0.10);
	float off = (s - dot(at, ALONG)) / 0.20;
	float run = 0.270 * rush * swell + 0.170 * part * exp(-off * off) + 0.290 * wake * (0.85 + 0.15 * sin(s * 5.0 + 1.0));
	if (tide > 0.0) run += 0.150 * tide * (0.92 + 0.08 * sin(s * 5.0 + 1.0));
	float level = 0.018 * clamp(sunShift, -1.0, 1.0);

	// ---- The sheets of water, the thinnest first. The thin one runs furthest.
	float edge[3] = float[3](9.0, 9.0, 9.0);
	float m = n - level;
	if (m - run < 0.26) edge[0] = m - 0.045 - run - lobes(s + 0.07 - side * 0.10, 0.44, 61);
	if (m - run < 0.14) edge[1] = m + 0.045 - run * 0.78 - lobes(s + 0.31 - side * 0.06, 0.33, 65);
	if (m - run < 0.04) edge[2] = m + 0.125 - run * 0.55 - lobes(s - side * 0.03, 0.25, 69);

	// ---- The sea: fans that lie over each other like waves coming in, the later one on
	// top. The last row is -2; past it there is only the sheet.
	const float WIDE = 0.30, ROW = 0.235;
	vec2 q = vec2(s - side * 0.05, m + 0.245 - run * 0.40) / WIDE;
	vec3 fan = vec3(9.0, 0.0, 0.0);
	float first = ceil((q.y - 0.5) / ROW);
	for (float k = 0.0; k < 5.0; k++) {
		float j = first + k;
		if (j > -2.0) break;
		float o = mod(j, 2.0) * 0.5;
		float l = length(q - vec2(floor(q.x - o + 0.5) + o, j * ROW)) * 2.0;
		if (l <= 1.0) { fan = vec3(l, j, 1.0); break; }
	}
	bool sea = fan.z > 0.5;

	vec3 col = vec3(0.0), glow = vec3(0.0);
	vec4 stands = vec4(0.0);
	const vec2 SUN = vec2(-0.75569, -0.65493);

	// ---- Raked sand and its three stones
	int stone = 0;
	float sd = 9.0;
	const vec2 STONES[3] = vec2[3](vec2(0.47, 0.20), vec2(0.60, 0.115), vec2(0.115, 0.415));
	const float SIZES[3] = float[3](0.088, 0.034, 0.030);
	if (!sea && edge[2] > -0.02) {
		vec2 g = DOWN, g0 = DOWN;
		float sd0 = 9.0;
		for (int i = 0; i < 3; i++) {
			vec2 d = (p - STONES[i]) * vec2(1.0, 1.12);
			float l = length(d);
			if (l > SIZES[i] * 1.2 + 0.12 + (i == 0 ? raked + 2.0 * swept : 0.0)) continue;
			float an = atan(d.y, d.x), f = float(i);
			l -= SIZES[i] * (1.0 + 0.10 * sin(an * 2.0 + f * 2.0 + 0.6) + 0.05 * sin(an * 3.0 + 1.0) + 0.025 * sin(an * 5.0 + 2.0));
			if (i == 0) { sd0 = l; g0 = normalize(d); }
			if (l < sd) { sd = l; stone = i; g = normalize(d); }
		}
		const float SPACING = 0.0165;
		// Raked further, the great stone's rings go round behind the small ones' own.
		if (stone > 0 && sd > SPACING * 3.0 && sd0 < max(SPACING * 6.0 * min(1.0, raked / 0.05) + raked, 2.0 * swept)) { sd = sd0; g = g0; stone = 0; }
		float line = n + 0.004 * noise(p * 6.0, 5);
		// The ring lifts the sand it passes, be it raked straight or round.
		float lift = 0.0;
		if (stone == 0 && swept > 0.0) {
			float d = (sd - ripple) / 0.030;
			lift = swept * exp(-d * d);
			line += 0.013 * lift;
		}
		if (sd < SPACING * (stone == 0 ? 6.0 : 3.0) + (stone == 0 ? raked : 0.0)) line = sd - 0.010 * lift; else g = DOWN;
		float ph = fract(line / SPACING);
		float lit = 0.5 + 0.5 * cos(ph * 2.0 * PI) * dot(g, SUN);
		vec3 groove = duo(0x0f0f19, 0xe9c9c3, 0x13111c, 0xe8cfc8);
		col = mix(duo(0x232136, 0xfaeae2, 0x26233a, 0xf8efe6), duo(0x474360, 0xfffaf5, 0x54465a, 0xfffaf3), smoothstep(0.55, 1.0, lit) * 0.85);
		col = mix(col, groove, smoothstep(0.5, 0.0, lit) * 0.85);
		col = mix(col, groove, (1.0 - smoothstep(0.0, 0.10, abs(ph - 0.5))) * 0.45);
		if (lift > 0.0) col = mix(col, duo(0x7d78a6, 0xffffff, 0xb08f9c, 0xffffff), 0.42 * lift * smoothstep(0.3, 1.0, lit));
		if (quality > 0.0) col += quality * (chance(floor(p * H / (1.6 * zoom)), 31) - 0.5) * 0.022;
		col = mix(col, duo(0x11111b, 0xf3d3d6, 0x191724, 0xf3d9d0), smoothstep(0.30, 0.95, n) * 0.55);
		float shade = length(p - STONES[stone] + SUN * SIZES[stone] * 0.35) - SIZES[stone] * 1.02;
		col = mix(col, duo(0x09090f, 0xd9c3d6, 0x0b0912, 0xd6c3d4), max(smoothstep(0.012, -0.012, shade) * 0.75, under(p, 0.034) * 0.72));
		// Sand the water has just left stays wet for a while.
		float wet = m - 0.080 - 0.012 * noise(vec2(s * 9.0, 1.0), 71) - lobes(s + 0.07, 0.44, 61) - run - 0.05 * sqrt(max(run, 0.0));
		col = mix(col, duo(0x12121d, 0xe6cbd3, 0x171320, 0xe6cdca), smoothstep(aa * 2.0, -0.01, wet) * (day ? 0.6 : 0.72));
	}

	// ---- The wash
	if (!sea) for (int i = 0; i < 3; i++) {
		float e = edge[i];
		if (e > 0.0) {
			if (e > 0.2) continue;
			if (day) col = mix(col, dress < 0.5 ? vec3(0.80, 0.72, 0.84) : hex(0xd8b0b8), exp(-e / 0.010) * 0.42);
			else glow += pick(0x3f8cff, 0xeb6f92) * exp(-e / 0.030) * 0.22 + pick(0x89dceb, 0xf2b5b0) * exp(-e / 0.008) * 0.18;
			continue;
		}
		float d = -e;
		vec3 thin = i == 0 ? duo(0x14203a, 0xb4f2ee, 0x2e2644, 0xc3dce2) : i == 1 ? duo(0x14284a, 0x94e6ea, 0x2a3152, 0x9fd0d5) : duo(0x122a55, 0x66d6ea, 0x1f4358, 0x8fcdd3);
		float body = i == 0 ? (day ? 0.85 : 0.62) : i == 1 ? 0.84 : 0.92;
		if (dress > 0.5) {
			// By day the shallow water pales towards its own foam. By night no rose light shines through from the sheet below.
			if (day && i < 2) thin = mix(i == 0 ? hex(0xe6dfe6) : hex(0xc8e2e2), thin, smoothstep(0.02, 0.20, d));
			glow *= exp(-d / 0.010);
			// Nor does that sheet's foam.
			if (!day && i > 0) col = mix(col, thin, 0.85 * exp(-abs(edge[i - 1]) / 0.025));
		}
		// Clear just behind the foam, and deeper from there.
		col = mix(col, thin, body * mix(0.55, 1.0, smoothstep(0.0, 0.11, d)));
		// Lace: walls between bubbles, solid at the edge and torn behind it.
		if (d < 0.098 && (i == 2 || edge[i + 1] > -0.05)) {
			vec2 fp = vec2(s - side * 0.05 + mistFlow * 0.02, e - 0.6 * run) + 0.010 * vec2(noise(p * 16.0, 80), noise(p * 16.0, 81));
			float w = min(wall(fp * 46.0, 83 + i * 4), wall(fp * 25.0 + 3.0, 85 + i * 4) * 0.8);
			float thick = 1.1 * exp(-d / 0.010) + 0.26 * exp(-d / 0.045) - 0.03;
			vec3 fc = mix(duo(0x49b6ff, 0xffffff, 0x7fc6d3, 0xfffaf3), duo(0xd9fbff, 0xffffff, 0xffd8d2, 0xffffff), exp(-d / 0.012));
			if (!day) {
				float near = exp(-d / 0.035);
				if (dress < 0.5) fc *= mix(0.35, 1.0, near);
				else fc = mix(hex(0x31748f), fc, near);
			}
			col = mix(col, fc, smoothstep(thick + 60.0 * aa, thick - 60.0 * aa, w));
		}
		if (!day) glow += pick(0x2f7bff, 0x7f62b8) * exp(-d / 0.05) * 0.30;
	}

	// ---- The stones stand above the water that reaches them.
	if (sd < aa * 2.0) {
		vec2 b = (p - STONES[stone]) / SIZES[stone];
		float facet = dot(b, SUN) + 0.35 * (cloud(b * 1.8 + float(stone) * 9.0, 40) - 0.5);
		vec3 st = mix(duo(0x181825, 0xc3c4e4, 0x1f1d2e, 0xcfc0da), duo(0x45475a, 0xdfe0f4, 0x524f67, 0xe6dbe6), smoothstep(-0.35, 0.05, facet));
		st = mix(st, duo(0x6c7086, 0xf4f4fc, 0x8a7a8c, 0xf6eef0), smoothstep(0.42, 0.47, facet + 0.10 * noise(b * 7.0, 44)));
		if (perch.w > 0.0) {
			vec2 d = (p - perch.xy) / perch.z;
			// Firm where its feet are, softer where it only stands over the stone.
			float feet = smoothstep(1.0, 0.30, length((vec2(abs(d.x) - 16.0, d.y - 5.0) - vec2(2.0, 0.5)) / vec2(17.0, 9.0)));
			stands = vec4(mix(duo(0x0b0b13, 0x9a9acc, 0x0e0c16, 0xa893b8), duo(0x050509, 0x5a5a94, 0x07060b, 0x6f5a88), feet), max(under(p, 0.0) * 0.62, feet * perch.w * 0.86) * smoothstep(aa, -aa, sd));
		}
		col = mix(col, st + (cloud(b * 14.0, 47) - 0.5) * 0.06, smoothstep(aa, -aa, sd));
	}

	// ---- The ring a window leaves in the water, and the fans themselves
	float ringed = 0.0;
	if (abs(part) > 0.002 && edge[0] < 0.0) {
		float d = length(p - at);
		ringed = smoothstep(0.93, 0.985, cos(d * 30.0 - mistFlow * 18.0)) * exp(-d / 0.17) * min(1.0, abs(part) * 2.6);
	}
	if (sea) {
		float deep = clamp((-fan.y - 2.0) / 9.0, 0.0, 1.0);
		vec3 a = mix(duo(0x1c5596, 0x58d2ea, 0x285f76, 0x8acbd1), duo(0x122044, 0x9cc6fb, 0x2f274c, 0xcdc0e4), smoothstep(0.0, 0.55, deep));
		a = mix(a, duo(0x0d0f1c, 0xc3c2fb, 0x171421, 0xf0cbc6), smoothstep(0.45, 1.0, deep));
		col = mix(mix(a, duo(0x0b0c16, 0xeafaff, 0x110f1a, 0xfff6ef), day ? 0.55 : 0.80), a, smoothstep(0.25, 1.0, fan.x));
		float la = 2.4 * aa / WIDE, lines = 0.0;
		// The lines in each fan open a little as the swell goes under it.
		float open = 0.045 * min(1.0, rush + abs(part) * exp(-off * off) + wake) * sin(fan.y * 1.1 + s * 3.0 - mistFlow * 5.0);
		for (int i = 0; i < 4; i++) {
			float f = float(i), r = 0.40 + 0.215 * f - 0.0183 * f * f + open * (1.0 - 0.25 * f), th = 0.004 + 0.003 * f;
			lines = max(lines, smoothstep(th + la, th - la, abs(fan.x - r)) * (0.35 + 0.2 * f));
		}
		lines = max(lines, smoothstep(-la, la, fan.x - mix(0.945, 0.975, deep) + 0.03 * smoothstep(0.5, 0.0, deep) * noise(p * 30.0, 77)));
		float quiet = hushed > 0.0 ? hushed * smoothstep(0.10, 0.0, length(max((abs(uv - hush.xy) - hush.zw) * vec2(R, 1.0), 0.0))) : 0.0;
		lines *= 1.0 - 0.90 * quiet;
		vec3 ink = mix(duo(0x7fe0ff, 0xffffff, 0x9ccfd8, 0xfffdfa), duo(0x35437a, 0xf5f3ff, 0x6b5a94, 0xfff5f0), smoothstep(0.0, 0.6, deep));
		col = mix(col, ink, lines * mix(1.0, 0.45, smoothstep(0.0, 0.8, deep)));
		col = mix(col, duo(0x05060c, 0x8fb4ee, 0x08070d, 0xb8a4dc), smoothstep(0.62, 0.0, fan.x) * 0.35);
		glow += pick(0x2f7bff, 0x4487a0) * exp(-deep * 9.0) * (0.25 * smoothstep(0.6, 1.0, fan.x) + 0.05) * (1.0 - 0.7 * quiet);
	}
	if (ringed > 0.0) col = mix(col, duo(0xa8ecff, 0xffffff, 0xf8d5cc, 0xffffff), ringed * 0.85);

	// ---- Umihotaru, the sea sparks: more of them light up when the water is stirred.
	if (!day) {
		glow += pick(0x3f8cff, 0xc4a7e7) * ringed * 0.4;
		float stir = clamp(rush * 0.8 + wake + abs(part) * exp(-off * off), 0.0, 1.0);
		float close_ = exp(-abs(m + 0.03 - run * 0.8) / (0.10 + 0.05 * stir));
		if (close_ > 0.05) for (int k = 0; k < 2; k++) {
			float size = k == 0 ? 34.0 : 70.0;
			vec2 sp = (p - ALONG * side * 0.06 - DOWN * run * 0.6) * size, c = floor(sp);
			float chanceOf = chance(c, 120 + k), lit = close_ * close_ * (0.30 + 0.25 * stir);
			if (chanceOf < lit) {
				float l = length(sp - c - 0.22 - 0.56 * vec2(chance(c, 130 + k), chance(c, 135 + k))) / size, z = (0.0014 + 0.0016 * chance(c, 133)) * (k == 0 ? 1.0 : 0.72);
				// The light round it ends within its own cell, or it would be cut off square.
				float halo = max(0.0, 1.0 - l * size / 0.22);
				// It comes and goes softly as the tide passes.
				glow += (pick(0xbdf3ff, 0xffd48a) * smoothstep(z, z * 0.3, l) + pick(0x3f8cff, 0xe09a5e) * halo * halo * 0.65) * smoothstep(0.0, 0.04, lit - chanceOf);
			}
		}
		col = 1.0 - (1.0 - col) * (1.0 - min(glow, 0.9));
	}

	// ---- Three plovers over the surf, their shadows below. They go with the swell.
	const vec3 FLY[3] = vec3[3](vec3(-0.235, -0.125, 0.034), vec3(-0.165, -0.170, 0.027), vec3(-0.300, -0.070, 0.025));
	vec2 flown = ALONG * (side * 0.17 + 0.05 * wake) - DOWN * 0.05 * (rush + wake);
	// Out over the sea, and round again to where they were.
	float round_ = 2.0 * PI * away, gone = 0.5 - 0.5 * cos(round_);
	if (away > 0.0) flown += ALONG * 0.20 * sin(round_) - DOWN * 0.34 * gone;
	if (length(p - flown - vec2(-0.215, -0.10)) < 0.20 + 0.30 * gone) for (int i = 0; i < 3; i++) {
		float f = float(i), an = 0.75 + 0.22 * (f - 1.0) - 0.35 * side, z = FLY[i].z * (1.0 + 0.25 * gone);
		if (away > 0.0) an += round_ * smoothstep(0.0, 0.25, away);
		mat2 turn = mat2(cos(an), -sin(an), sin(an), cos(an));
		float beat = 0.35 + 0.45 * min(1.0, rush + wake + abs(part)) * sin(mistFlow * 26.0 + f * 1.7);
		beat += 0.5 * min(1.0, 5.0 * gone) * sin(away * 75.0 + f * 1.7);
		vec2 b = turn * (p - FLY[i].xy - flown * (1.0 + 0.12 * f)) / z, below = b - turn * vec2(0.030, 0.042) / z;
		col = mix(col, duo(0x04050b, 0x8fb0ea, 0x08060e, 0xa58fc0), 0.55 * smoothstep(0.10, -0.10, bird(below, beat)));
		vec3 wing = mix(duo(0xe6ebff, 0xffffff, 0xfaf0ec, 0xffffff), duo(0x8b93c8, 0xc3c4f4, 0xb096d0, 0xecb9b3), smoothstep(0.45, 0.95, abs(b.x)));
		col = mix(col, wing, smoothstep(aa / z, -aa / z, bird(b, beat)));
	}

	fragColor = finish(col, uv, stands);
}
