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
	// Only the lock and the login set these (door/places/Garyu.qml); on the desktop they are 0.
	vec4 perch;    // where the bird stands: x, y as below, one of its own units, and how dark its shadow is
	vec2 nest;     // how far along the body that is, and which embers wake
	float warm;    // how far they are awake
	float glide;   // the light that runs from its feet down the whole body, 0 to 1
	float stirs;   // the sleeper breathes in, as on arrival
	float hushed;  // where something is written the clouds have no lines
	vec4 hush;     // there: the middle and half the size, as shares of the picture
	vec4 hush2;
	float before;  // nothing but 1: these two of the mane, for before the bird; 2: they and the back,
	vec2 spines;   // for before its tail
};

// Garyu, the sleeping dragon. Its back is the mountain range: it comes out of a sea of
// cloud in arches, and embers glow between its scales. A pagoda under the great
// arch says how large it is.
//
// Changing workspace, a light runs down the body from scale to scale and the
// scales it passes lift a little. A closing window warms the scales near it and
// sparks rise from the place. On arrival the sleeper breathes in once.

// Our own scramble of a cell's two whole numbers: two rounds of multiply and fold.
uint fold(vec2 c) {
	uvec2 k = uvec2(ivec2(floor(c)) + 65536);
	uint h = k.x * 0x5A17C3B5u ^ (k.y + 0x3C6E9A21u) * 0x2D8F4E6Bu;
	h = (h ^ (h >> 14)) * 0x71B9D2E3u;
	h = (h ^ (h >> 17)) * 0x4F35A8C7u;
	return h ^ (h >> 15);
}
float rnd(vec2 c) { return float(fold(c) >> 8) / 16777216.0; }
vec2 rnd2(vec2 c) { uint h = fold(c); return vec2(float(h & 65535u), float(h >> 16)) / 65536.0; }

float sq(float v) { return v * v; }
float sat(float v) { return clamp(v, 0.0, 1.0); }
float noise(vec2 p) {
	vec2 i = floor(p), f = p - i;
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(rnd(i), rnd(i + vec2(1.0, 0.0)), f.x), mix(rnd(i + vec2(0.0, 1.0)), rnd(i + vec2(1.0, 1.0)), f.x), f.y);
}
vec3 hex(int c) { return vec3(float((c >> 16) & 255), float((c >> 8) & 255), float(c & 255)) / 255.0; }
// A colour by night and by day. Written so that the compiler works out both constants, and one multiply and add
// is left for each pixel: there are many of these, and two sets of them.
vec3 nd(int n, int d) { return hex(n) + (hex(d) - hex(n)) * light; }
// The same with the scene's second set of colours, Rosé Pine by night and Dawn by day.
vec3 nd(int n, int d, int n1, int d1) { return dress < 0.5 ? nd(n, d) : nd(n1, d1); }
vec3 worn(vec3 a, vec3 b) { return dress < 0.5 ? a : b; }

// The place looked at, in heights of the screen, x from the middle; the width of
// an edge; how strongly the running light shows; the event, in the same measure.
float X, Y, aa, run, part, breath, quiet;
vec2 ev;
vec3 col;

// How much an ember glows at u along the body. At rest in a few places only.
float ember(float u) {
	float at = u + 0.30 * sin(mistFlow * 1.3);
	float h = 0.92 * smoothstep(0.47, 0.80, noise(vec2(at * 3.1 + 1.3, 3.0)));
	// The light that runs: one crest every 2.6, and as far a way for one change of
	// workspace (0.52 of mistFlow). It rests in the clouds between two arches.
	float d = (fract((u - mistFlow * 5.0) / 2.6) - 0.5) * 2.6;
	h += run * 1.25 * exp(-sq(d / 0.26));
	return h;
}

// What the bird wakes: embers near its feet, in patches that grow into each other, and at
// the end the light it leaves by, away from its feet both ways.
float woken(float u, float s) {
	float h = 0.0;
	if (warm > 0.0) {
		float d = length((vec2(X, Y) - perch.xy - vec2(0.0, 0.035)) * vec2(0.80, 1.0));
		h = warm * smoothstep(-0.10, 0.42, (0.42 + 0.80 * warm) * exp(-sq(d / 0.17)) - 0.62 * noise(vec2(u * 17.0 + nest.y, s * 3.4 + nest.y)));
	}
	if (glide > 0.0 && glide < 1.0) {
		float d = abs(u - nest.x) - 3.5 * glide;
		h += 1.15 * smoothstep(0.0, 0.10, glide) * smoothstep(1.0, 0.75, glide) * exp(-sq(d / (d < 0.0 ? 0.42 : 0.11)));
	}
	return h;
}

// One arch of the body: part of a circle round c. w is half its width, along where
// on the body its top is. far mixes it with the air.
struct Arch { float u, v, wd, body; };
Arch place(vec2 c, float r, float w, float along) {
	vec2 p = vec2(X, Y) - c;
	float l = length(p);
	Arch a;
	a.wd = 0.0; a.body = -9.0; a.u = 0.0; a.v = 9.0;
	w *= 1.0 + 0.035 * breath;
	if (abs(l - r) > w * 1.7 || p.y > 0.14) return a;
	float an = atan(p.x, -p.y);
	a.u = an * r + along;
	a.wd = w * (1.0 - 0.10 * an);
	a.v = (l - r) / a.wd;
	a.body = a.wd - abs(l - r);
	return a;
}

// The mane: flames that lean towards the tail, more so in the wind.
void mane(Arch a, float w, float far, vec3 air) {
	if (a.v < 0.84 || a.v > 1.55) return;
	float n = 0.733 * w, k = a.u / n, best = -9.0, lit = 0.0;
	for (int j = -1; j <= 1; j++) {
		float i = floor(k) + float(j);
		if (before > 0.0 && i != spines.x && i != spines.y) continue;
		float t = (a.v - 0.86) / (0.42 + 0.22 * rnd(vec2(i, 917.0)));
		if (t < 0.0 || t > 1.0) continue;
		float m = i + 0.5 + (0.95 + 0.22 * windBias + 0.30 * parallax) * t * t;
		float e = (0.62 * (1.0 - t) * (1.0 - 0.35 * t) - abs(k - m)) * n;
		if (e > best) { best = e; lit = t; }
	}
	if (best < -aa) return;
	float heat = min(ember(a.u) + woken(a.u, 1.0), 1.3);
	vec3 f = mix(nd(0x4f2834, 0xf8d9ca, 0x5a2b45, 0xe3a5a3), nd(0x96574c, 0xffcca2, 0xb0607a, 0xeab09f), lit);
	f = mix(f, mix(nd(0x7c3636, 0xfbd2b4, 0x8f3f5c, 0xe2a08f), nd(0xffbd84, 0xffc185, 0xf0b398, 0xefb27c), lit), min(heat, 1.0) * 0.85);
	f = mix(f, nd(0xffd9a0, 0xffe6b8, 0xf8d3a0, 0xfbe3c0), smoothstep(0.0035, 0.0, best) * (0.35 + 0.45 * min(heat, 1.0)));
	col = mix(col, mix(f, air, far), smoothstep(-aa, aa, best));
}

void body(Arch a, float w, float far, vec3 air) {
	if (a.body < -aa) return;
	float big = w / 0.12, s = asin(clamp(a.v, -1.0, 1.0)) / 1.5708;
	float heat = ember(a.u);
	// Near a window that closed the embers wake.
	heat += 2.4 * part * exp(-sq(length(vec2(X, Y) - ev) / 0.20));
	heat = max(0.0, heat - 0.12 * a.v * heat) + 0.30 * breath;
	float fresh = min(woken(a.u, s), 1.2);
	heat += 0.6 * fresh;
	float hot = min(heat, 1.25), h1 = min(heat, 1.0);
	vec3 dark = nd(0x0b0a13, 0xd0d7fa, 0x130e1b, 0xe8c5ca), lift = nd(0x37324f, 0xffffff, 0x4f3854, 0xfff8f2);
	vec3 seam = mix(nd(0x4a3547, 0xf3d9b4, 0x6b4560, 0xdca3a0), nd(0xffb478, 0xfac05c, 0xf6c177, 0xe9a544), h1);
	// Fresh only under the bird: on the desktop that is nowhere.
	if (fresh > 0.0) seam = mix(seam, nd(0xffe6ae, 0xf08b3a, 0xffe7bb, 0xc9606f), min(fresh, 1.0));
	vec3 b;
	if (s > -0.50) {
		// Scales, each laid over the next, as seigaiha turned along the body. Of
		// those that reach here the one nearest the head lies on top.
		float A = 0.55 * w, jv = s * 5.2, ku = a.u / A, first = 1e9, ds = 1.0, miss = 9.0, by = 1e9;
		vec2 id = vec2(0.0), q = vec2(0.0);
		float open_ = 1.02 + 0.05 * min(run, 1.0) * h1;
		for (int j = -1; j <= 1; j++) {
			float row = floor(jv + 0.5) + float(j), off = 0.5 * mod(row, 2.0), y = jv - row;
			for (int m = -1; m <= 1; m++) {
				float i = floor(ku - off) + float(m) + off, x = ku - i;
				if (x < -0.6 || i >= first) continue;
				float dd = length(vec2(x * 0.80, y * 0.96)) + 0.10 * max(x, 0.0) * (0.5 - abs(y));
				if (dd < open_) { first = i; ds = dd; q = vec2(x, y); id = vec2(i * 2.0, row); }
				else if (dd - open_ < miss) { miss = dd - open_; by = i; }
			}
		}
		float tone = rnd(id + 60.0), edge = max(0.0, open_ - ds) * A;
		b = mix(dark, lift, smoothstep(-0.1, 1.1, q.x) * (0.30 + 0.70 * tone));
		// A rib, and fine lines cut along the rim.
		b = mix(b, lift, 0.35 * smoothstep(0.05, 0.0, abs(q.y)) * smoothstep(1.0, 0.0, q.x));
		float cut = abs(fract(edge / (0.0052 * big)) - 0.5) * 0.0052 * big;
		b = mix(b, mix(lift, seam, 0.4), 0.30 * smoothstep(aa, 0.0, cut - 0.0002) * smoothstep(0.022 * big, 0.006 * big, edge) * smoothstep(0.0030, 0.0018, aa / big));
		b = mix(b, nd(0x0b0a13, 0xd0d7fa, 0x130e1b, 0xd8bfd4), 0.65 * smoothstep(0.35, -0.5, s));
		if (light < 1.0) b += (1.0 - light) * worn(vec3(0.784, 0.314, 0.184), vec3(0.760, 0.270, 0.330)) * hot * (0.80 * exp(-edge / (0.0085 * big)) + 0.15);
		if (light > 0.0) b = mix(b, nd(0xffffff, 0xffe2bd, 0xffffff, 0xfbdcab), light * 0.55 * h1 * exp(-edge / (0.012 * big)));
		if (fresh > 0.0) b = mix(b, nd(0xff9a52, 0xffc98c, 0xf08c80, 0xf2b5a0), min(fresh, 1.0) * 0.80 * exp(-edge / (0.0070 * big)));
		float lw = (0.0011 + 0.0017 * h1 + 0.0009 * fresh) * sqrt(big);
		// The outer half of a rim lies on the scale below it.
		float rim = by < first ? min(edge, miss * A) : edge;
		b = mix(b, seam, smoothstep(lw + aa, lw - aa, edge));
		b = mix(b, seam, rim < edge ? smoothstep(aa, 0.0, rim) : 0.0);
	} else {
		// The belly: broad plates.
		float k = a.u / (0.433 * w) + 1.6 * (s + 0.5), f = fract(k), wide = aa / (0.433 * w);
		b = mix(nd(0x4e2f38, 0xfde6cb, 0x5c3a4a, 0xfae5c4), nd(0x1e1520, 0xf7d6b2, 0x26192b, 0xf0cd9c), f);
		b = mix(b, nd(0xa55a42, 0xfddca9, 0xb8736a, 0xf6d294), 0.60 * h1 * (1.0 - f));
		b = mix(b, nd(0xffc489, 0xfff3da, 0xf6c98a, 0xfff6e2), smoothstep(0.10, 0.0, f) * smoothstep(0.0, wide, f) * (0.25 + 0.75 * h1));
		b = mix(b, dark, smoothstep(-0.62, -1.0, s) * 0.55);
	}
	// Round: turned to the sky above.
	b = mix(b, nd(0x7f70a6, 0xffffff, 0x7396ae, 0xfffdfa), 0.45 * smoothstep(0.55, 1.0, s));
	b = mix(b, mix(seam, nd(0xb98272, 0xf9d08a, 0xc08f86, 0xecb765), 0.5), smoothstep(aa * 2.6, aa * 0.6, a.body) * 0.7);
	// The bird's shadow, down over the scales and away from the light, and firm where its feet are. Last of
	// all, or the light on the ridge, where it stands, would wash it out.
	if (perch.w > 0.0) {
		vec2 d = (vec2(X, Y) - perch.xy) / perch.z;
		float under = 0.66 * smoothstep(1.0, 0.25, length((d - vec2(9.0, 8.0)) / vec2(80.0, 36.0)));
		float feet = 0.92 * smoothstep(1.0, 0.30, length((vec2(abs(d.x) - 18.0, d.y - 5.5)) / vec2(17.0, 9.5)));
		b = mix(b, nd(0x07060c, 0x7576ba, 0x08060d, 0x8d6a8c), under * perch.w * (1.0 - 0.45 * min(fresh, 1.0)));
		b = mix(b, nd(0x040308, 0x4c4a86, 0x050309, 0x5c4166), feet * perch.w);
	}
	col = mix(col, mix(b, air, far), smoothstep(-aa, aa, a.body));
}

// A bank of cloud with round heads, the way they are cut in wood: how far inside.
float bank(float y0, float n, float seed, float shift) {
	float x = X - shift, fill = Y - y0 - 0.12 * n;
	if (fill < -2.0 * n) return -9.0;
	if (fill > 0.45 * n) return fill;
	// Two neighbours always meet: 0.76 twice is more than the 1.4 between them.
	float i0 = floor(x / n);
	for (int a = -1; a <= 1; a++) {
		float i = i0 + float(a);
		vec2 r = rnd2(vec2(i, seed));
		vec2 c = vec2((i + 0.3 + 0.4 * r.y) * n, y0 + n * 0.55 * (rnd(vec2(i, seed + 3.0)) - 0.2));
		fill = max(fill, n * (0.76 + 0.24 * r.x) - length(vec2(x, Y) - c));
	}
	return fill;
}
void cloud(float k, float y0, float n, vec3 top, vec3 low, vec3 line) {
	if (k < -aa) return;
	vec3 c = mix(top, low, smoothstep(-0.8 * n, 0.9 * n, Y - y0));
	float w = 0.0010;
	// The lines end before the heads part, as a cut that runs out.
	float cut = smoothstep(0.28 * n, 0.0, Y - y0) * (1.0 - quiet);
	c = mix(c, line, smoothstep(w + aa, w - aa * 0.3, k) * 0.95 * cut);
	float rings = 0.55 * smoothstep(aa + w * 0.7, 0.0, abs(k - n * 0.13)) + 0.30 * smoothstep(aa + w * 0.7, 0.0, abs(k - n * 0.24));
	c = mix(c, line, rings * cut);
	col = mix(col, c, smoothstep(-aa, aa, k));
}

// The rock with the pagoda, x from its middle.
void rock(float x) {
	if (abs(x) > 0.19 || Y < 0.49) return;
	float h = 0.640 + 1.15 * abs(x) * (x > 0.0 ? 1.5 : 1.0) - 0.060 * exp(-sq((x - 0.085) / 0.028));
	h += 0.030 * (noise(vec2(x * 16.0, 5.0)) - 0.5) + 0.018 * (noise(vec2(x * 50.0, 6.0)) - 0.5);
	float m = Y - max(h, 0.644);
	if (m > -aa) {
		vec3 c = mix(nd(0x1b1626, 0xc6cbf6, 0x161a29, 0xa998c0), nd(0x4d3550, 0xe9e6fc, 0x3d4d66, 0xddd0e2), smoothstep(0.0, 0.13, m));
		c = mix(c, nd(0x3a2c44, 0xe0e2fc, 0x2c354c, 0xcbbcd6), smoothstep(0.52, 0.56, noise(vec2(x * 60.0 + Y * 25.0, Y * 16.0))) * 0.6);
		col = mix(col, c, smoothstep(-aa, aa, m));
	}
	float base = 0.648;
	// Its lamps in the haze.
	if (light < 1.0) {
		float glow = exp(-length(vec2(x, Y - base + 0.05)) / 0.05);
		col += (1.0 - light) * worn(vec3(0.784, 0.376, 0.227), mix(vec3(1.40, 0.24, 0.42), vec3(1.75, 0.92, 0.42), glow)) * 0.22 * (1.0 + 0.8 * breath) * glow * smoothstep(0.19, 0.12, abs(x)) * smoothstep(0.49, 0.53, Y);
	}
	if (abs(x) > 0.034) return;
	float pag = min(0.0011 - abs(x), min(base - 0.094 - Y, Y - base + 0.150)), win = -9.0;
	for (int k = 0; k < 5; k++) {
		float f = float(k), z = 1.0 - 0.115 * f, foot = base - 0.0235 * f * (1.0 - 0.035 * f), top = foot - 0.0215;
		if (Y < top - 0.004 || Y > foot + 0.002) continue;
		float eave = 0.0265 * z, up = 0.0045 * sq(abs(x) / eave);
		float wall = min(0.0125 * z - abs(x), min(foot - Y, Y - top + 0.003));
		float roof = min(mix(0.010, 0.0275, sat((Y - top + up) / 0.0085)) * z - abs(x), min(Y - top, foot - 0.0130 - up - Y));
		pag = max(pag, max(wall, roof));
		win = max(win, min(0.0045 * z - abs(x), min(foot - 0.0015 - Y, Y - foot + 0.0095)));
	}
	col = mix(col, nd(0x14101c, 0xffb9a3, 0x110f19, 0x5c93a3), smoothstep(-aa * 0.8, aa * 0.8, pag));
	col = mix(col, nd(0xffc98f, 0xfff0d0, 0xf6c98a, 0xfbe6bd), smoothstep(-aa * 0.8, aa * 0.8, win));
}

void spark(float d, float s, float reach, float a) {
	float dot_ = smoothstep(s + aa, s - aa, d) * a;
	col = mix(col, nd(0xffd0a0, 0xfac05c, 0xfbd49a, 0xea9d34), dot_);
	col += (1.0 - light) * worn(vec3(0.847, 0.416, 0.235), vec3(0.850, 0.430, 0.300)) * 0.42 * a * exp(-d / (s * 2.0)) * smoothstep(reach, reach * 0.4, d);
}

void main() {
	// Where the front cloud covers everything nothing else is drawn, and it is laid over this.
	col = vec3(0.0);
	vec2 uv = qt_TexCoord0;
	float H = max(1.0, area.y), R = area.x / H;
	// On an upright screen all is drawn smaller, stands on the foot of the picture
	// and moves over, so that the great arch and what is under it stay in view.
	float zoom = clamp(R / 1.25, 0.62, 1.0), over = 0.62 * (1.0 - zoom);
	vec2 to = vec2(1.0 / zoom);
	X = (uv.x - 0.5) * R * to.x - over;
	Y = 1.0 - (1.0 - uv.y) * to.y;
	aa = 1.2 / (H * zoom);
	ev = vec2((origin.x - 0.5) * R * to.x - over, 1.0 - (1.0 - origin.y) * to.y);
	part = clamp(partAmt, 0.0, 1.2);
	// In and out again, on arrival.
	breath = clamp(wakeAmt, 0.0, 1.2);
	breath += stirs;
	run = parallax * parallax / (parallax * parallax + 0.02);
	quiet = 0.0;
	if (hushed > 0.0) {
		vec2 k = vec2(R, 1.0), a = (abs(uv - hush.xy) - hush.zw) * k, b = (abs(uv - hush2.xy) - hush2.zw) * k;
		quiet = hushed * max(smoothstep(0.075, 0.0, length(max(a, 0.0))), smoothstep(0.075, 0.0, length(max(b, 0.0))));
	}

	float drift = mistFlow * 0.10 + windBias * 0.04;
	// The clouds sink a little where a window closed.
	float sink = 0.030 * part * exp(-sq((X - ev.x) / 0.30));
	float y1 = 0.765 + 0.5 * sink, y2 = 0.840 + 0.8 * sink, y3 = 0.955 + sink;
	vec3 air = nd(0x2b2238, 0xdfe0fa, 0x243044, 0xe2e3e6);

	if (before > 0.0) {
		bool near = X < 0.30;
		Arch a = near ? place(vec2(-0.36 - parallax * 0.085, 0.95), 0.60, 0.135, 0.0) : place(vec2(0.63 - parallax * 0.045, 0.90), 0.41, 0.088, 1.9);
		if (a.wd <= 0.0) { fragColor = vec4(0.0); return; }
		float w = near ? 0.135 : 0.088, far = near ? 0.0 : 0.18, x = (X - perch.x) / perch.z, y = (Y - perch.y) / perch.z;
		// 1: the spines, as far as they stand clear of the back. 2: beyond its feet they and the back.
		// Drawn on black and on white: what differs is what shows through.
		float clear = smoothstep(aa, -aa, a.body), back_ = smoothstep(38.0, 50.0, x) * step(x, 122.0) * step(y, 34.0);
		vec3 on[2];
		for (int i = 0; i < 2; i++) {
			vec3 ground = vec3(float(i));
			col = ground; mane(a, w, far, air);
			if (before < 1.5) on[i] = mix(ground, col, clear);
			else { body(a, w, far, air); on[i] = mix(ground, col, back_); }
		}
		fragColor = vec4(on[0], 1.0 - on[1].g + on[0].g) * qt_Opacity;
		return;
	}

	// From the front backwards, as far as something hides the rest.
	float k3 = bank(y3, 0.150, 37.0, drift * 1.6 - parallax * 0.16);
	float k2 = -9.0, k1 = -9.0;
	Arch great = Arch(0.0, 9.0, 0.0, -9.0), second = great, tail = great, first = great; // nothing of it here, as place() says it
	bool all_ = k3 < aa, mid = false, back = false;
	if (all_) {
		great = place(vec2(-0.36 - parallax * 0.085, 0.95), 0.60, 0.135, 0.0);
		mid = great.body < aa;
	}
	if (mid) {
		k2 = bank(y2, 0.125, 23.0, drift * 1.1 - parallax * 0.065);
		back = k2 < aa;
	}
	if (back) {
		// Sky.
		float dawn = 0.04 * sunShift;
		float yy = uv.y;
		col = mix(nd(0x0d0d17, 0xf9d9c9, 0x0f0d17, 0xf8e6d8), nd(0x231f36, 0xf7ecec, 0x211e33, 0xfaf4ed), smoothstep(0.0, 0.5, yy));
		col = mix(col, nd(0x58394f, 0xd3dbfb, 0x35586b, 0xc9dedd), smoothstep(0.35 + dawn, 0.85 + dawn, yy));
		if (light < 0.5 && yy < 0.5) {
			vec2 g = vec2(uv.x * R, yy) * 38.0, i = floor(g);
			if (rnd(i + 77.0) > 0.93) {
				vec2 r = rnd2(i);
				col += worn(vec3(0.80, 0.84, 0.96), vec3(0.70, 0.88, 0.93)) * smoothstep(0.075, 0.02, length(g - i - 0.2 - 0.6 * r)) * 0.6 * r.x * (1.0 - smoothstep(0.1, 0.5, yy)) * (1.0 + 0.4 * breath) * (1.0 - quiet);
			}
		}
		k1 = bank(y1, 0.100, 11.0, drift * 0.7 - parallax * 0.025);
		cloud(k1, y1, 0.100, nd(0x5a3d58, 0xf1edfd, 0x3a5068, 0xebe2ee), nd(0x34293f, 0xdcdffb, 0x27304a, 0xd5cbe0), nd(0x8d6276, 0xffffff, 0x6c9cad, 0xfffaf6));
		float px = parallax * 0.045;
		second = place(vec2(0.63 - px, 0.90), 0.41, 0.088, 1.9);
		if (second.wd > 0.0) { mane(second, 0.088, 0.18, air); body(second, 0.088, 0.18, air); }
		// On a very wide screen there is more of it.
		if (X > 1.0) {
			tail = place(vec2(1.36 - px, 0.86), 0.24, 0.050, 3.4);
			if (tail.wd > 0.0) { mane(tail, 0.050, 0.30, air); body(tail, 0.050, 0.30, air); }
		} else if (X < -1.0) {
			first = place(vec2(-1.42 - px, 0.88), 0.30, 0.062, -1.9);
			if (first.wd > 0.0) { mane(first, 0.062, 0.30, air); body(first, 0.062, 0.30, air); }
		}
		rock(X + 0.36 + parallax * 0.035);
	}
	if (mid) {
		cloud(k2, y2, 0.125, nd(0x4c3450, 0xffffff, 0x4a4163, 0xfffaf3), nd(0x261f33, 0xe4e4fb, 0x37304f, 0xe4d9e6), nd(0xa97070, 0xfad9b0, 0xa48dc8, 0xdda5a2));
		if (great.wd > 0.0) mane(great, 0.135, 0.0, air);
	}
	if (all_ && great.wd > 0.0) body(great, 0.135, 0.0, air);
	cloud(k3, y3, 0.150, nd(0x2c2236, 0xfffaf5, 0x2b2440, 0xfffaf3), nd(0x0f0d17, 0xe9e4f6, 0x13111c, 0xf2e6e2), nd(0xd08a68, 0xf9cf94, 0xd9a3a4, 0xe8b97c));

	// A few sparks hang over the back of it.
	if (light < 0.5 && Y < 0.62) for (int k = 0; k < 2; k++) {
		float n = 8.0 + 7.0 * float(k);
		vec2 off = vec2(mistFlow * 0.20 + windBias * 0.06 + parallax * 0.05, 0.02 * breath) * (1.0 + 0.4 * float(k));
		vec2 p = vec2(X, Y) - off, i = floor(p * n + 13.0 * float(k)), r = rnd2(i + 5.0);
		vec2 at = (i + 0.25 + 0.5 * r - 13.0 * float(k)) / n;
		float near = exp(-length((at + off - vec2(0.26, 0.20)) * vec2(0.8, 1.0)) / 0.14);
		float a = smoothstep(0.0, 0.10, near - rnd(i + 15.0)) * (1.0 - quiet);
		if (a > 0.0) spark(length(p - at), 0.0013 + 0.0018 * r.x, 0.25 / n, a);
	}
	// Those that rise where a window closed: they climb with the air, sway, go out.
	if (part > 0.004) {
		float up = ev.y - Y + 0.02;
		float wide = 0.030 + 0.42 * max(up, 0.0);
		if (up > 0.0 && up < 0.50 && abs(X - ev.x) < wide + 0.10) {
			float n = 20.0;
			vec2 off = vec2(0.018 * sin(up * 17.0 + mistFlow * 5.0) + windBias * 0.20 * up, -0.85 * mistFlow);
			vec2 p = vec2(X, Y) - off, i = floor(p * n), r = rnd2(i + 205.0), at = (i + 0.3 + 0.4 * r) / n;
			float dx = (at.x + off.x - ev.x) / wide;
			float a = rnd(i + 215.0) < 0.62 ? exp(-dx * dx * 2.2) * smoothstep(0.0, 0.05, up) * smoothstep(0.50, 0.12, up) : 0.0;
			a *= smoothstep(0.02, 0.45, part);
			if (a > 0.01) spark(length(p - at), (0.0017 + 0.0032 * r.x * a) * (1.0 + 0.4 * light), 0.28 / n, a);
		}
	}

	vec2 px = uv * area;
	vec2 g = rnd2(px);
	if (quality > 0.0) col += quality * (rnd(px * 0.5 + 911.0) - 0.5) * 0.007;
	col += (g.x + g.y - 1.0) / 255.0;
	fragColor = vec4(clamp(col, 0.0, 1.0), 1.0) * qt_Opacity;
}
