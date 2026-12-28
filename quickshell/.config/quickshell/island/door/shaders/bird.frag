#version 440
#extension GL_GOOGLE_include_directive : require
#include "ink.glsl"
// The bird of docs/art/logo-*.svg as a round body with light on it. All lengths are the
// logo's own units, 256 to its side. It is seen straight on, without perspective, so from
// the front at rest every outline is where the logo has it; how deep it is, is new.
//
// `field` says how far a point is from the bird: a body turned on the lathe from the
// logo's line, two locks, two eyes, a beak, two wings, snow. main() walks along each
// line of sight until it is there, and then paints what it hit. Turn the head, and the
// whole of it turns, and one sees it from another side. (flat.frag is the same bird
// without depth, for the small mark.)
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float unit;      // pixels to one of the logo's
	float behind;    // 1: only what is behind the branch, the tail
	float lean;      // the whole bird, about its feet
	float roll;      // the face: head to one side
	float ball;      // 1 is asleep: low and round
	float fluff;     // bristling
	float tuft;      // -1 flat, 0 as in the logo, 1 raised
	float spread;    // the wings: 0 folded, 1 wide
	float flap;      // -1 down, 1 up
	float tail;      // how far it hangs, in radians
	float snow;      // on its head
	float joy;       // eyes that laugh
	float song;      // the beak open
	float blush;
	float feet;      // 1 on the branch, 0 drawn in
	float lit;       // how much of the sun's light is on its edge; 0 is the logo
	float ground;    // its shadow on what it stands on
	float dusk;      // 1: it sits in the dark, with the light behind it
	vec4 span;       // what of the logo's plane this covers: left, top, width, height
	vec2 squash;     // wide and high
	vec2 face;       // where it is turned to, -1 to 1
	vec2 look;       // where the eyes are turned to
	vec2 lids;       // how far each eye is open
	vec2 sun;        // from where the light comes
	vec4 ink;
	vec4 white;
	vec4 shade;
	vec4 sheen;
	vec4 black;
	vec4 cheek;
	vec4 grey;
	vec4 glow;
	vec4 frost;
	// The place's light. Without it (strength 0) it is the logo's own: white, and even.
	float strength;
	float slope;     // what it stands on goes down to the right, by so much for each unit
	vec4 keyLight;   // what comes from where the light is
	vec4 fillLight;  // what comes from all round: the sky, the water, the sand
	vec4 rimLight;   // what shines through the down at its edge
	vec4 shadow;     // its own, on what it stands on, and how dark
	vec4 bed;        // where that can lie: half as wide, half as high, from this height, down to this one
};

const vec2 MIDDLE = vec2(128.0, 132.0), GROUND = vec2(128.0, 202.0);
const float R = 72.0;
float px;                                      // one pixel, in the logo's units
float cover(float d) { return clamp(0.5 - d / px, 0.0, 1.0); }
// The place's light on what is turned to it by so much, 0 to 1. It only takes away, so white is
// never lit up by itself; and of what has a colour of its own, as the cheeks, `own` is how much of
// that the light leaves alone.
vec3 lamp(float by, float own) { vec3 l = mix(fillLight.rgb, keyLight.rgb, by); return mix(vec3(1.0), mix(l, vec3(dot(l, vec3(0.30, 0.59, 0.11))), own), strength); }
vec3 through(vec3 was) { return mix(was, rimLight.rgb, strength); }

// From here on: x to the right, y up, z towards who looks; 0 is the body's middle.
float line[9];                                 // the logo's line: its radius by the cosine from the top
mat3 turn;                                     // from the picture into the bird's own space
vec3 eyeAt, wingTurn;
float eyeOpen[2];
float dSmooth, dBody, dEye, dBeak, dWing, dSnow;        // what `field` found, part by part

float seven(vec2 p) { // the beak from the front
	p.x = abs(p.x);
	float d = 1e3; bool within = true; vec2 was = vec2(0.0, 125.0 - 128.0);
	for (int i = 1; i <= 10; i++) {
		vec2 now = i <= 4 ? square(vec2(-7, -1), vec2(0, -5), vec2(7, -1), 0.5 + float(i) / 8.0) : square(vec2(7, -1), vec2(6, 8), vec2(0, 11), float(i - 4) / 6.0);
		d = min(d, segment(p, was, now));
		vec2 e = now - was; if (e.x * (p.y - was.y) - e.y * (p.x - was.x) < 0.0) within = false;
		was = now;
	}
	return within ? -d : d;
}

float oval(vec3 p, vec3 r) { float a = length(p / r), b = length(p / (r * r)); return a < 1e-3 ? -min(r.x, min(r.y, r.z)) : a * (a - 1.0) / b; }
float melt(float a, float b, float k) { float h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }
vec2 spin(vec2 p, float a) { float c = cos(a), s = sin(a); return vec2(c * p.x - s * p.y, s * p.x + c * p.y); }

float body(vec3 h) {
	float l = length(h), c = h.y / max(l, 0.01), r = line[8], d = 0.0;
	for (int i = 7; i >= 0; i--) { d = d * c + r; r = r * c + line[i]; }
	float slope = d * sqrt(max(0.0, 1.0 - c * c)) / r;
	if (fluff > 0.01) { // bristling: tufts of down stand off
		float a = atan(h.y, abs(h.x)), b = acos(clamp(h.z / max(l, 0.01), -1.0, 1.0));
		float puff = smoothstep(0.75, 1.35, b) * fluff; dSmooth = (l - r) / sqrt(1.0 + slope * slope);
		r += puff * (4.6 * noise2(vec2(a * 9.0, b * 6.0)) + 2.4 * noise2(vec2(a * 23.0, b * 11.0)) - 0.6);
	} else dSmooth = (l - r) / sqrt(1.0 + slope * slope);
	return (l - r) / sqrt(1.0 + slope * slope);
}
// The wings, folded: they lie on its flanks and follow the head by half.
vec3 onWing(vec3 h) {
	h.xz = vec2(h.x * wingTurn.x + h.z * wingTurn.y, h.z * wingTurn.x - h.x * wingTurn.y);
	vec3 p = vec3(abs(h.x), h.y, h.z) - vec3(69.0 - 30.0 * wingTurn.z, -16.0, -20.0);
	p.xy = spin(p.xy, -0.2793);
	p.yz = vec2(0.829 * p.y - 0.559 * p.z, 0.559 * p.y + 0.829 * p.z); // long to the back and down
	return p;
}
float field(vec3 v) {
	vec3 h = turn * v;
	dBody = body(h);
	if (h.z > 20.0) { // the face: a small muzzle under the beak, hollows for the eyes, a brow over them
		float m = 3.0 * exp(-sq(h.x / 17.0) - sq((h.y + 5.0) / 11.0)) - 1.8 * exp(-(sq(abs(h.x) - eyeAt.x) + sq(h.y - eyeAt.y)) / 330.0) + 1.5 * exp(-sq((abs(h.x) - 30.0) / 20.0) - sq((h.y - 23.0) / 8.0));
		m *= smoothstep(20.0, 34.0, h.z); dBody -= m; dSmooth -= m;
	}
	// The tuft: two locks that grow out of the body.
	float high = 1.0 + (tuft > 0.0 ? 0.75 : 0.62) * tuft;
	if (h.y > 40.0) {
		vec3 t = h - vec3(0.0, 64.0 - 5.0 * ball, 2.0); t.y /= max(0.25, high); t.z += 0.15 * t.y;
		vec3 a = t - vec3(-6.9, 2.4, 0.0), b = t - vec3(9.6, 0.4, 0.0);
		a.xy = spin(a.xy, 0.12); b.xy = spin(b.xy, -0.14);
		dBody = melt(dBody, min(oval(a, vec3(7.9, 12.3, 8.0)), oval(b, vec3(7.0, 9.9, 7.0))) * min(1.0, high), 2.6 + 9.0 * max(tuft, 0.0));
	}
	float d = dBody;
	dEye = dBeak = dWing = dSnow = 1e3;
	if (h.z > 20.0) {
		int side = h.x < 0.0 ? 0 : 1; float o = eyeOpen[side];
		float e = length(vec2(abs(h.x), h.y) - eyeAt.xy) / 12.6; // a round lens let into the down
		o *= 1.0 - joy; dEye = e < 1.0 ? (dSmooth - mix(1.1 * sq(1.0 - e * e), 4.8 * sqrt(1.0 - e * e), o)) * mix(1.0, 0.7, o) : max(dSmooth, (e - 1.0) * 12.6) + 0.3;
		d = min(d, dEye);
		vec3 b = vec3(h.x, 4.0 - h.y, h.z - R - 0.8 - 3.8 * ball);
		if (abs(b.x) < 16.0 && b.y > -14.0 && b.y < 22.0) {
			b.y -= 0.10 * max(b.z, 0.0); b.y *= 1.0 + 0.5 * song * step(0.0, b.y);
			float s = seven(b.xy);
			dBeak = s < 0.0 ? (b.z - 8.0 * sqrt(1.0 - sq(1.0 - min(-s / 6.0, 1.0)))) * 0.55 : max(s, b.z * 0.55);
			d = min(d, dBeak);
		}
	}
	if (wingTurn.z < 0.98) { dWing = oval(onWing(h), vec3(19.0, 24.0, 40.0) * (1.0 - 0.4 * wingTurn.z)); d = min(d, dWing); }
	if (snow > 0.005 && h.y > 10.0) {
		float l = length(h), a = acos(clamp(h.y / l, -1.0, 1.0)), wide = (0.74 + 0.32 * noise2(h.xz * 0.055 + 7.3) + 0.07 * noise2(h.xz * 0.21 + 1.7)) * smoothstep(0.0, 0.25, snow), dome = 1.0 - sq(a / max(wide, 0.01));
		dSnow = dome > 0.0 ? (dSmooth + 2.0 - (4.0 + 15.0 * snow) * pow(dome, 0.55) * (0.72 + 0.5 * noise2(h.xz * 0.05 + 2.1)) - 0.40 * noise2(vec2(h.x * 0.31 + h.y * 0.12, h.y * 0.29 - h.z * 0.31))) * 0.6 : max(dSmooth, (a - wide) * l) + 0.5;
		d = min(d, dSnow);
	}
	return d;
}

// How the down lies: from the beak outwards, in locks and hairs.
float down(vec2 at) { return noise2(at * vec2(9.0, 6.0)) * 0.6 + noise2(at * vec2(21.0, 8.0) + 3.0) * 0.7 + noise2(at * vec2(64.0, 9.0) + 9.0) * 0.30; }

void main() {
	vec2 p = span.xy + qt_TexCoord0 * span.zw;
	px = 1.0 / unit;
	vec4 col = vec4(0.0);
	// The whole of it leans and is pressed about its feet.
	vec2 g = turned(p - GROUND, lean);
	vec2 w = vec2(g.x / squash.x, g.y / squash.y) + GROUND;
	float shrink = min(squash.x, squash.y);
	px /= shrink;
	// The sun stands behind it; the sky is above; the snow below throws a little back.
	vec3 back = normalize(vec3(sun.x, -sun.y, -0.35));

	if (behind > 0.5) { // the tail: a long flat feather, rounded
		vec2 root = vec2(164.0, 166.0) + vec2(-26.0 * face.x * 0.42, 0.0), t = turned(w - root, tail) + vec2(164.0, 166.0);
		float d = 1e3, stripe = 1e3, across = 0.0, along = 0.0; vec2 a = vec2(164.0, 166.0), b = vec2(176.0, 176.0);
		for (int i = 1; i <= 8; i++) {
			float k = float(i) / 8.0;
			vec2 na = cubic(vec2(164, 166), vec2(186, 184), vec2(206, 202), vec2(224, 216), k), nb = cubic(vec2(176, 176), vec2(194, 191), vec2(208, 203), vec2(219, 212), k);
			float s = segment(t, a, na);
			if (s < d) { d = s; vec2 e = normalize(na - a); across = dot(t - a, vec2(e.y, -e.x)) / 9.5; along = k * 78.0 + dot(t - na, e); }
			stripe = min(stripe, segment(t, b, nb)); a = na; b = nb;
		}
		float k = cover(d - 9.5);
		if (k > 0.0) {
			float barb = noise1((along - abs(across) * 9.0) * 1.7) - 0.5, fine = noise2(vec2((along - abs(across) * 13.0) * 2.6, across * 3.0)) - 0.5;
			vec3 n = normalize(vec3(across * 0.72 + barb * 0.16 + fine * 0.35, across * -0.72 + 0.12, sqrt(max(0.05, 1.0 - 0.8 * across * across))));
			vec3 tone = mix(ink.rgb, white.rgb, 0.92 * smoothstep(0.9, -0.9, stripe - 3.25 + barb * 0.5 + fine * 0.9));
			tone *= 0.52 + 0.42 * (0.5 + 0.5 * n.y) + 0.22 * max(0.0, n.z);
			tone += sheen.rgb * 0.16 * pow(max(0.0, dot(n, normalize(vec3(0.5, 0.65, 0.6)))), 12.0);
			tone *= lamp(0.5 + 0.5 * n.y, 0.3);
			tone += through(glow.rgb) * 0.45 * smoothstep(0.55, 1.0, abs(across)) * smoothstep(-0.1, 0.8, dot(n.xy, back.xy));
			tone *= 1.0 + 0.28 * fine;
			tone *= 0.55 + 0.45 * smoothstep(4.0, 34.0, along);   // under the body it is dark
			lay(col, tone, k);
		}
		fragColor = vec4(min(col.rgb, vec3(col.a)), col.a) * qt_Opacity;
		return;
	}

	vec2 q = vec2(w.x - MIDDLE.x, MIDDLE.y - w.y);
	// Its shadow on what it stands on: away from the light, soft, and dark right where the toes are.
	vec2 under1 = vec2(p.x - 128.0, p.y - 202.0 - slope * (p.x - 128.0));
	float there = ground * feet * smoothstep(bed.z, bed.z + 6.0, under1.y) * smoothstep(bed.w, bed.w - min(7.0, 0.5 * (bed.w - bed.z)), under1.y);
	if (there > 0.0) {
		float wide1 = smoothstep(1.0, 0.45, length((under1 - vec2(-14.0 * sun.x, -2.0)) / vec2(bed.x + 6.0 * ball, bed.y)));
		float toes = smoothstep(1.0, 0.2, length((vec2(abs(under1.x), under1.y) - vec2(19.0, 3.0)) / vec2(12.0, 5.0)));
		lay(col, shadow.rgb, max(shadow.a * wide1, 0.85 * strength * toes) * there);
	}
	// Turned out: seven feathers each side, one over the other, with the sun behind them.
	if (spread > 0.002) {
		vec2 m = vec2(abs(q.x), -q.y), at = m - mix(vec2(60.75, -12.84), vec2(50.0, -8.0), spread);
		float up = spread * (1.0 + 0.42 * flap);
		for (int i = 11; i >= 0; i--) {
			int j = i < 5 ? i : i - 5; bool small = i < 5;                 // the short ones on the shoulder lie on top
			float k = small ? (float(j) + 0.35) / 5.0 : float(j) / 6.0;
			float open = mix(0.2793, 0.62 + 1.92 * (1.0 - k) * (0.72 + 0.28 * up), clamp(up, 0.0, 1.0)) + 0.62 * flap * spread;
			float len = mix(60.0, mix(122.0, 66.0, k * k), spread), wide = mix(19.0, mix(19.0, 23.0, k), spread);
			if (small) { len *= mix(1.0, 0.56 - 0.06 * k, spread); wide *= mix(1.0, 0.86, spread); }
			vec2 f = turned(at, -open), e = f - vec2(0.0, len * 0.5);
			e.x += spread * 0.0016 * e.y * e.y * (1.0 - k * 0.5);
			float d = ellipse(e, vec2(wide, len * 0.5));
			if (d > 9.0) continue;
			col.rgb *= 1.0 - 0.66 * exp(-max(d, 0.0) / 4.0);          // its shadow on the one below
			float c = cover(d);
			if (c <= 0.0) continue;
			float x = e.x / wide, barb = noise1((e.y + abs(e.x) * 1.5) * 1.1 + float(i) * 9.0) - 0.5;
			vec3 n = normalize(vec3(turned(vec2(x * 0.95 + 0.22 * barb, -0.12), open) * vec2(sign(q.x), -1.0), 0.8));
			vec3 tone = mix(ink.rgb, sheen.rgb, small ? 0.10 : 0.02 + 0.06 * (1.0 - k)) * (small ? 0.95 : 0.80);
			tone = mix(tone, white.rgb, (small ? 0.0 : 0.92) * spread * smoothstep(0.35, 0.9, k) * smoothstep(1.1, -1.1, abs(e.x + wide * 0.45 + 0.7 * barb) - 2.6));
			tone *= 0.50 + 1.05 * smoothstep(-0.55, 0.75, dot(n.xy, normalize(vec2(sun.x, 0.75)))) + 0.13 * barb;
			tone += sheen.rgb * 0.16 * smoothstep(-2.4, -1.0, d) * smoothstep(0.2, -0.6, d) * smoothstep(-0.1, 0.7, n.y); // its own edge, a little thick
			tone += sheen.rgb * 0.30 * pow(max(0.0, dot(n, normalize(vec3(-0.35, 0.6, 0.7)))), 10.0);
			tone *= 1.0 - 0.35 * cover(abs(e.x) - 0.5) + 0.35 * cover(abs(e.x + 0.9) - 0.45); // the quill
			tone *= lamp(smoothstep(-0.55, 0.75, dot(n.xy, normalize(vec2(sun.x, 0.75)))), 0.2);
			tone += through(glow.rgb) * ((small ? 0.0 : 0.05) + (small ? 0.22 : 0.55) * smoothstep(-2.6, 0.0, d)) * smoothstep(-0.5, 0.8, dot(normalize(q + 0.01), back.xy) + 0.25);
			tone *= 0.50 + 0.50 * smoothstep(8.0, 60.0, f.y);
			lay(col, tone, c);
		}
	}

	// --- Along the line of sight ---
	const float M[9] = float[9](71.9103, -4.6238, 8.5290, 3.0540, -16.3576, 3.4976, 8.7392, -1.9328, -2.8160);
	const float N[9] = float[9](75.7, -6.1, -8.4, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0);
	for (int i = 0; i < 9; i++) line[i] = mix(M[i], N[i], ball);
	float yaw = face.x * 0.42, pitch = face.y * 0.30;
	float cy = cos(yaw), sy = sin(yaw), cp = cos(pitch), sp = sin(pitch), cr = cos(roll), sr = sin(roll);
	turn = mat3(cy, 0, sy, 0, 1, 0, -sy, 0, cy) * mat3(1, 0, 0, 0, cp, -sp, 0, sp, cp) * mat3(cr, sr, 0, -sr, cr, 0, 0, 0, 1);
	eyeAt = vec3(35.0, 2.0, mix(60.6, 61.6, ball));
	wingTurn = vec3(cos(yaw * 0.45), -sin(yaw * 0.45), smoothstep(0.0, 0.4, spread));
	eyeOpen[0] = lids.x; eyeOpen[1] = lids.y;

	float away = length(q);
	if (away < 104.0) {
		vec3 v = vec3(q, sqrt(104.0 * 104.0 - away * away)); float d = 0.0, near = 1e3, nearBody = 1e3; bool hit = false;
		for (int i = 0; i < 44; i++) {
			d = field(v); near = min(near, d); nearBody = min(nearBody, dBody);
			if (d < 0.12) { hit = true; break; }
			v.z -= max(d * 0.92, 0.10);
			if (v.z < -34.0) break;
		}
		hit = hit || (d < 0.8 && v.z > -34.0);
		// The finest down stands off beyond its edge, and the sun is in it.
		vec4 fringe = vec4(0.0);
		if (nearBody < 5.0 && (!hit || dWing < 0.5)) {
			float a = atan(q.y, abs(q.x)), tufts = noise1(a * 26.0 + 2.0), hair = 0.7 + 2.0 * tufts + 1.5 * noise1((a + 0.010 * nearBody) * 95.0) * tufts + 2.2 * fluff;
			vec3 tone = mix(mix(shade.rgb * mix(vec3(0.66, 0.66, 0.74), vec3(0.50, 0.48, 0.60), dusk), white.rgb * 0.86, smoothstep(-0.8, 0.3, q.y / away)) * lamp(smoothstep(-0.8, 0.6, q.y / away), 0.0), through(glow.rgb * 1.08), smoothstep(-0.4, 0.7, dot(q / away, back.xy)));
			fringe = vec4(clamp(tone, 0.0, 1.0), 0.80 * smoothstep(hair, 0.0, max(nearBody, 0.0)) * (0.6 + 0.4 * noise1((a + 0.012 * nearBody) * 170.0)));
			if (!hit) lay(col, fringe.rgb, fringe.a);
		}
		if (hit || near < px) {
			float seen = hit ? 1.0 : cover(near);
			// Its normal, how open it lies near by and further off, and what is here. One call
			// in a loop: written out seven times it takes the card twice as long to make ready.
			vec3 n = vec3(0.0); float close = 1.0, wideAo = 1.0;
			for (int i = 0; i < 7; i++) {
				vec3 o = i == 0 ? vec3(1.0, -1.0, -1.0) : i == 1 ? vec3(-1.0, -1.0, 1.0) : i == 2 ? vec3(-1.0, 1.0, -1.0) : i == 3 ? vec3(1.0) : i == 4 ? n * 3.5 : i == 5 ? n * 11.0 : vec3(0.0);
				float f = field(v + o * (i < 4 ? 0.45 : 1.0));
				if (i < 4) n += o * f;
				if (i == 3) n = normalize(n);
				if (i == 4) close = 0.5 + 0.5 * clamp(f / 3.5, 0.0, 1.0);
				if (i == 5) wideAo = clamp(f / 11.0, 0.0, 1.0);
			}
			float b = dBody, e = dEye, k = dBeak, s = dSnow, f = dWing;
			vec3 h = turn * v;
			if (e > b) close = mix(max(close, 0.96), close, smoothstep(3.0, 10.0, e - b)), wideAo = mix(max(wideAo, 0.92), wideAo, smoothstep(5.0, 22.0, e - b)); // no hard ring round the glass
			float ao = close * (0.55 + 0.45 * wideAo);
			if (e < b + 0.3) ao = mix(ao, 1.0, (h.x < 0.0 ? lids.x : lids.y) * (1.0 - joy));
			float edge = 1.0 - clamp(n.z, 0.0, 1.0);
			float sunny = smoothstep(-0.60, 0.90, dot(normalize(n.xy + 1e-4), back.xy));

			// --- Down ---
			float lon = atan(h.x, h.y), lat = acos(clamp(h.z / length(h), -1.0, 1.0));
			vec2 lie = vec2(lon, lat);
			float d0 = down(lie), dx = down(lie + vec2(0.02, 0.0)) - d0, dy = down(lie + vec2(0.0, 0.03)) - d0;
			float ring = max(0.25, sin(lat));
			vec3 out1 = vec3(sin(lon), cos(lon), 0.0), side = vec3(out1.y, -out1.x, 0.0);
			float lock = smoothstep(57.0, 66.0, h.y) * smoothstep(26.0, 18.0, abs(h.x)); // in the tuft the hairs stand up
			float soft = smoothstep(0.35, 1.25, lat) * smoothstep(0.0, 0.10, 3.1416 - abs(lon)) * (1.0 - lock);
			vec3 bump = (side * dx / 0.02 / ring * 0.017 + out1 * dy / 0.03 * 0.026) * soft;
			float strand = noise2(vec2(h.x * 0.85 + 0.02 * h.y * sin(h.x), h.y * 0.10)) - 0.5;
			bump.x += lock * (noise2(vec2(h.x * 0.85 + 0.3, h.y * 0.10)) - 0.5 - strand) * 1.6;
			vec2 short1 = vec2(h.x * (0.62 - 0.0022 * abs(h.y)), h.y * 0.17); float s0 = noise2(short1) + 0.6 * noise2(short1 * vec2(2.7, 1.8) + 5.0);
			float plain = (1.0 - smoothstep(0.35, 1.25, lat)) * (1.0 - lock) * step(0.0, h.z);
			bump += plain * vec3(noise2(short1 + vec2(0.3, 0.0)) + 0.6 * noise2((short1 + vec2(0.3, 0.0)) * vec2(2.7, 1.8) + 5.0) - s0, noise2(short1 + vec2(0.0, 0.3)) + 0.6 * noise2((short1 + vec2(0.0, 0.3)) * vec2(2.7, 1.8) + 5.0) - s0, 0.0) * 0.30;
			vec3 m = normalize(n - transpose(turn) * bump);
			float key = clamp((dot(m, normalize(vec3(0.95 * sun.x, 0.58 - 0.55 * smoothstep(-0.7, 0.7, sun.y), 0.44))) + 0.50) / 1.45, 0.0, 1.0), lit1 = smoothstep(0.04, 0.88, key);
			vec3 cool = mix(shade.rgb, white.rgb, 0.35) * vec3(0.77, 0.77, 0.84);
			vec3 downy = mix(cool * mix(vec3(0.80, 0.80, 0.86), vec3(0.72, 0.69, 0.80), dusk), white.rgb, smoothstep(0.04, 0.88, key));
			downy *= mix(vec3(0.42, 0.42, 0.54), vec3(1.0), ao);
			// The hollows the eyes sit in, deeper on the side away from the light, and the beak's shadow.
			if (h.z > 0.0) {
				vec2 y1 = vec2(abs(h.x) - eyeAt.x, h.y - eyeAt.y); y1.x *= sign(h.x); float r1 = length(y1);
				float open1 = mix(0.22, 1.0, (h.x < 0.0 ? lids.x : lids.y) * (1.0 - joy));
				downy *= 1.0 - vec3(0.24, 0.26, 0.21) * open1 * exp(-sq((r1 - 11.5) / 5.0)) * (0.55 + 0.45 * dot(y1 / max(r1, 0.1), normalize(vec2(sun.x, 0.7))));
				downy *= 1.0 - vec3(0.20, 0.22, 0.17) * smoothstep(1.6, 0.2, length((h.xy - vec2(-5.0 * sun.x, -7.5)) / vec2(9.5, 9.0)));
			}
			downy *= 0.96 + (0.07 + 0.30 * smoothstep(0.35, 0.0, key)) * (smoothstep(0.3, 1.3, d0) - 0.25) * soft + 0.02 * soft + 0.09 * lock * strand + 0.03 * plain * (s0 - 0.8);
			downy *= mix(vec3(1.0), mix(vec3(0.86, 0.85, 0.93), vec3(0.99, 0.975, 0.975), smoothstep(-66.0, 34.0, v.y)), 0.35 + 0.65 * dusk); // the light is behind it
			downy += vec3(0.03, 0.035, 0.05) * smoothstep(0.2, 1.0, -m.y);                       // the snow's light from below
			downy = mix(downy, downy * vec3(0.80, 0.82, 0.92), 0.42 * smoothstep(-36.0, -74.0, v.y));
			downy *= lamp(lit1, 0.0);
			vec2 a = vec2(h.x, -h.y);                                                              // on its face, as the logo is drawn
			if (h.z > 0.0) {
				float u = sq(a.x / 64.0);
				float low = 54.0 - 19.0 * u - 14.0 * u * u, top = 43.5 - 12.4 * u - 11.0 * u * u;
				downy = mix(downy, shade.rgb * vec3(0.80, 0.83, 0.94) * lamp(lit1, 0.0), 0.30 * smoothstep(-6.0, 8.0, low - a.y) * smoothstep(-16.0, 10.0, a.y - top) * smoothstep(1.1, 0.7, u));
				float red = smoothstep(1.22, 0.62, length((vec2(abs(a.x), a.y) - vec2(51.0, 15.0)) / vec2(14.0, 8.0)) + 0.16 * (d0 - 0.9));
				downy = mix(downy, cheek.rgb * (0.50 + 0.52 * max(key, 0.5 * strength)) * mix(0.8, 1.0, ao) * mix(vec3(1.0), lamp(lit1, 0.65), 0.5), min(1.0, 0.72 * blush) * red);
			}
			// Velvet: at its edge one looks along the hairs, and the light comes through them.
			downy = mix(downy, vec3(0.93, 0.94, 1.0) * 0.95 * lamp(1.0, 0.0), 0.30 * pow(edge, 3.0) * smoothstep(-0.1, 0.8, m.y));
			vec3 rim1 = through(mix(glow.rgb, vec3(1.0, 0.92, 0.75), 0.68) * 1.08);
			downy = mix(downy, rim1, clamp((1.9 * pow(edge, 3.6) + 0.24 * pow(edge, 1.7)) * sunny * (1.0 - 0.75 * smoothstep(44.0, 60.0, h.y) * smoothstep(34.0, 14.0, abs(h.x))) + 0.42 * lock * smoothstep(66.0, 80.0, h.y), 0.0, 0.95));
			vec3 tone = downy;

			// --- The wings ---
			if (f < 3.0) {
				vec3 g1 = onWing(h); 
				// Long feathers that run down and back, each over the next, and short ones on the shoulder.
				vec2 lies = vec2(-g1.z, g1.y); float taper = sqrt(max(0.06, 1.0 - sq(g1.z / 42.0)));
				float shoulder = smoothstep(4.0, -2.0, lies.x + 0.030 * sq(lies.y)), row = lies.y / (7.6 * taper) + 0.5;
				vec2 scale1 = vec2(lies.x / 7.0, lies.y / 6.4); scale1.y += 0.5 * mod(floor(scale1.x), 2.0);
				float scallop = fract(scale1.x) - 1.0 + 2.6 * sq(fract(scale1.y) - 0.5), over = fract(scallop + 1.0);
				float tier = mix(fract(row), over, shoulder), rim = mix(smoothstep(0.86, 0.95, tier), smoothstep(0.72, 0.96, tier), shoulder);
				float barb = noise2(mix(vec2((lies.x + fract(row) * 6.0) * 1.3, floor(row) * 7.0 + 3.0), vec2(lies.y * 2.2, lies.x * 0.3), shoulder));
				vec3 dark = mix(ink.rgb, sheen.rgb, 0.05);
				dark *= 0.42 + 0.62 * (0.5 + 0.5 * n.y) + 0.20 * barb - 0.20 * smoothstep(0.30, 0.0, mix(tier, 0.5, shoulder));
				dark += sheen.rgb * (0.055 * rim + 0.26 * pow(clamp(dot(n, normalize(vec3(sign(n.x) * 0.75, 0.42, 0.5))), 0.0, 1.0), 9.0));
				dark *= lamp(0.5 + 0.5 * n.y, 0.2);
				dark = mix(dark, through(glow.rgb * 0.95), 0.75 * pow(edge, 3.2) * sunny);
				dark *= mix(0.45, 1.0, ao);
				tone = mix(tone, dark, clamp(0.5 + (b - f) / (1.6 * px), 0.0, 1.0));
			}
			// --- The eyes: a ball of wet glass each, dark within ---
			if (e < 3.0) {
				float o = h.x < 0.0 ? lids.x : lids.y;
				vec3 c = vec3(h.x < 0.0 ? -eyeAt.x : eyeAt.x, eyeAt.yz);
				vec2 y = vec2(h.x - c.x, c.y - h.y);
				float lid = 16.0 - length(y - vec2(0.0, mix(-7.6, -29.5, o))), under = 16.0 - length(y - vec2(0.0, mix(29.5, 6.4, joy)));
				float glass = cover(length(y) - 12.5) * step(0.0, h.z) * cover(max(lid, under));
				if (glass > 0.0) {
					vec3 t = (v - transpose(turn) * c) / 12.7; vec2 z = vec2(t.x, -t.y) * 12.7;                 // as seen, so the lights stay where the lights are
					vec2 deep = y - look * vec2(3.4, 2.8) - vec2(n.x, -n.y) * -1.5;
					float far1 = length(deep);
					vec3 iris = mix(vec3(0.33, 0.19, 0.13), glow.rgb * 0.62, 0.25);
					vec3 g2 = mix(black.rgb * 0.55, iris, 0.85 * smoothstep(6.4, 8.6, far1) * smoothstep(13.0, 9.6, far1) * 0.62 * (0.12 + 0.75 * smoothstep(-6.0, 9.0, deep.y)));
					g2 += glow.rgb * 0.20 * smoothstep(7.0, 0.0, length(z - vec2(2.2, 7.4)) * 1.1);             // light gathered behind the lens
					float glance = pow(clamp(1.0 - n.z, 0.0, 1.0), 2.2);
					g2 += mix(vec3(0.16, 0.18, 0.26), vec3(0.50, 0.58, 0.78), smoothstep(-0.2, 0.7, n.y)) * glance * 0.75; // the sky in it
					g2 *= lamp(0.6, 0.5);
					g2 += through(glow.rgb) * 0.55 * glance * sunny;
					float awake = smoothstep(0.25, 0.7, o) * (1.0 - joy);
					vec2 l1 = z - look * vec2(2.0, 1.6) - vec2(-4.5, -5.0), l2 = z - look * vec2(1.2, 1.0) - vec2(4.5, 4.5);
					g2 = mix(black.rgb * 0.8, g2, smoothstep(0.05, 0.3, o));
					g2 = mix(g2, vec3(1.0, 0.995, 0.98), awake * smoothstep(1.0, -1.3, length(l1 + vec2(0.0, 0.012 * l1.x * l1.x)) - 4.5));
					g2 += awake * 0.40 * mix(vec3(1.0), glow.rgb, 0.5) * smoothstep(0.9, 0.0, abs(length(y) - 11.3)) * smoothstep(4.0, 11.0, y.y + 0.4 * y.x); // the wet edge of the lid
					g2 = mix(g2, mix(vec3(1.0), glow.rgb, 0.22), awake * 0.75 * smoothstep(0.6, -0.6, length(l2) - 2.2));
					g2 *= mix(0.55, 1.0, smoothstep(0.0, 2.6, -max(max(lid, under), -3.0)));                     // the lid's shadow
					tone = mix(tone, g2, glass);
				}
				// A lid on its way: the face's own down, with lashes on its edge.
				float edge1 = max(lid, under), half1 = 4.0 * o * (1.0 - o) + 4.0 * joy * (1.0 - joy);
				tone = mix(tone, black.rgb, cover(length(y) - 12.4) * step(0.0, h.z) * smoothstep(1.7, 0.7, abs(edge1 - 0.9)) * clamp(half1, 0.0, 1.0));
				tone *= mix(vec3(1.0), vec3(0.90, 0.85, 0.86), clamp(half1, 0.0, 1.0) * smoothstep(15.0, 9.0, length(y)) * step(0.0, h.z) * (1.0 - glass));
				// A wet line where the glass meets the down.
				tone = mix(tone, tone * 0.62, 0.75 * smoothstep(1.6, 0.0, abs(e - b)) * (1.0 - glass) * smoothstep(0.1, 0.5, o) * (1.0 - joy) * smoothstep(2.5, 0.0, edge1));
			}
			// --- The beak ---
			if (song > 0.01 && h.z > 0.0) {
				float m1 = ellipse(a - vec2(0.0, 1.0 + 6.5 * song), vec2(5.6, 3.0 + 5.5 * song));
				tone = mix(tone, mix(black.rgb, cheek.rgb, 0.42) * (0.55 + 0.05 * (a.y + 4.0)), cover(m1) * step(0.5, k));
			}
			if (k < 3.0) {
				vec3 horn = mix(black.rgb, grey.rgb, 0.16 + 0.42 * smoothstep(0.1, 0.95, n.y) + 0.10 * smoothstep(0.75, 1.0, n.z));
				horn += vec3(0.55, 0.60, 0.72) * 0.55 * pow(clamp(dot(n, normalize(vec3(-0.38, 0.62, 0.68))), 0.0, 1.0), 22.0);
				horn *= 0.62 + 0.95 * smoothstep(-0.5, 0.7, dot(n.xy, normalize(vec2(sun.x, 0.45))));
				horn *= lamp(0.5 + 0.5 * n.y, 0.3);
				horn += through(glow.rgb) * 0.35 * pow(edge, 2.0) * sunny;
				tone = mix(tone, horn * mix(0.6, 1.0, close), clamp(0.5 + (min(b, e) - k) / (1.6 * px), 0.0, 1.0));
			}
			// --- Snow on its head ---
			if (s < 3.0) {
				float light1 = clamp((dot(n, normalize(vec3(-0.3, 0.8, 0.5))) + 0.5) / 1.5, 0.0, 1.0), grain = hash12(floor(h.xy * 1.6) + 40.0);
				vec3 cold = mix(shade.rgb, frost.rgb, 0.4) * vec3(0.76, 0.81, 0.92), pack = mix(cold, frost.rgb, smoothstep(0.15, 0.85, light1)) * mix(vec3(0.74, 0.78, 0.92), vec3(1.0), ao);
				pack *= mix(vec3(1.0), vec3(1.0, 0.985, 0.955), dusk);
				pack += 0.07 * step(0.985, grain) * light1;
				pack *= lamp(light1, 0.0);
				pack = mix(pack, through(glow.rgb * 1.15), 0.80 * pow(edge, 3.0) * sunny * smoothstep(26.0, 6.0, v.z));
				tone = mix(tone, pack, clamp(0.5 + (min(b, min(e, f)) - s) / (1.6 * px), 0.0, 1.0));
			}
			if (hit && f <= min(b, min(s, e)) + 0.2) tone = mix(tone, fringe.rgb * mix(0.75, 1.0, ao), fringe.a);
			lay(col, clamp(tone, 0.0, 1.0), seen);
		}
	}

	// Its feet stay where they are, whatever the rest does: toes that hold the branch.
	if (feet > 0.01) {
		vec2 t = p; t.x = 128.0 + abs(p.x - 128.0);
		float up = (1.0 - feet) * 7.0, thick1 = (2.75 - 0.9 * smoothstep(203.0, 208.5, p.y)) * smoothstep(0.0, 0.5, feet), pxl = 1.0 / unit;
		for (int i = 0; i < 2; i++) {
			vec2 a = i == 0 ? vec2(143, 196.0 - up) : vec2(151, 196.0 - up), b = i == 0 ? vec2(141, 206.0 - up) : vec2(153, 206.0 - up);
			float d = segment(t, a, b), k = clamp(0.5 - (d - thick1) / pxl, 0.0, 1.0) * smoothstep(193.6, 197.0, t.y + 2.2 * noise1(p.x * 1.9));
			float x = (t.x - mix(a.x, b.x, clamp((t.y - a.y) / 10.0, 0.0, 1.0))) / 2.75 * (p.x < 128.0 ? -1.0 : 1.0), z = sqrt(max(0.0, 1.0 - x * x));
			vec3 tone = mix(ink.rgb, grey.rgb, 0.25) * (0.55 + 0.55 * z - 0.25 * x) * (0.94 + 0.06 * smoothstep(0.2, 0.5, abs(fract(t.y * 0.42) - 0.5))) * (1.0 - 0.35 * smoothstep(205.5, 207.5, t.y)) * (0.60 + 0.40 * smoothstep(194.0, 201.0, t.y));
			tone += vec3(0.30, 0.33, 0.42) * smoothstep(0.35, 0.0, abs(x + 0.35)) * 0.35;
			tone *= lamp(0.5 - 0.5 * x, 0.2);
			lay(col, tone, k);
		}
	}
	fragColor = vec4(min(col.rgb, vec3(col.a)), col.a) * qt_Opacity;
}
