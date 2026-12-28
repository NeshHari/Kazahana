#version 440
#extension GL_GOOGLE_include_directive : require
#include "susuki.glsl"
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 1) flat in uvec4 near;   // which blades and fireflies are here,
layout(location = 2) flat in vec4 cells;   // counted from these cells (susuki.vert)
layout(location = 3) flat in float mote;
layout(location = 0) out vec4 fragColor;

#include "grass.glsl"

// The noise at the four corners of a cell: hash12 of each, with what they share
// worked out once.
vec4 corners(vec2 i, vec2 s) {
	vec2 a = fract((i + s) * 0.1031), b = fract((i + 1.0 + s) * 0.1031);
	vec4 px = vec4(a.x, b.x, a.x, b.x), py = vec4(a.y, a.y, b.y, b.y);
	vec4 d = px * (py + 33.33) + py * (px + 33.33) + px * (px + 33.33);
	return fract(((px + d) + (py + d)) * (px + d));
}

float vnoise2(vec2 p, float seed) {
	vec2 i = floor(p);
	vec2 f = p - i;
	vec2 u = f * f * (3.0 - 2.0 * f);
	vec4 c = corners(i, vec2(seed, seed * 0.71));
	vec2 m = mix(c.xz, c.yw, u.x);
	return mix(m.x, m.y, u.y);
}

float fbm2(vec2 p, float seed, int oct) {
	float acc = 0.0, amp = 0.5, tot = 0.0, f = 1.0;
	for (int o = 0; o < 4; o++) {
		if (o >= oct) break;
		acc += amp * vnoise2(p * f, seed + float(o) * 31.17);
		tot += amp;
		amp *= 0.5;
		f *= 2.02;
	}
	return acc / tot;
}

void main() {
	vec2 uv = qt_TexCoord0;
	float H = max(1.0, area.y);
	float R = area.x / H;
	// Aspect-normalized coordinates: works on 1080p, 1440p, 4K, ultrawide & portrait
	float x = uv.x * R;
	float y = uv.y;
	float aa = 1.35 / H;

	// Night and day in Ukiyo's colours, then night and day in Gruvbox's
	vec3 skyTop   = worn(vec3(0.018, 0.052, 0.088), vec3(0.953, 0.925, 0.875), vec3(0.106, 0.114, 0.114), vec3(0.976, 0.961, 0.843));
	vec3 skyLow   = worn(vec3(0.038, 0.172, 0.274), vec3(0.929, 0.827, 0.718), vec3(0.196, 0.196, 0.172), vec3(0.922, 0.859, 0.698));
	vec3 discC    = discColour();
	vec3 discAlt  = worn(vec3(0.835, 0.776, 0.635), vec3(0.925, 0.420, 0.329), vec3(0.847, 0.651, 0.341), vec3(0.890, 0.510, 0.150));
	vec3 glowC    = glowColour();
	vec3 hazeC    = worn(vec3(0.067, 0.234, 0.359), vec3(0.957, 0.886, 0.800), vec3(0.240, 0.247, 0.204), vec3(0.957, 0.910, 0.757));
	vec3 gFar     = worn(vec3(0.040, 0.163, 0.260), vec3(0.608, 0.573, 0.569), vec3(0.129, 0.263, 0.216), vec3(0.545, 0.631, 0.514));
	vec3 gMid     = worn(vec3(0.023, 0.099, 0.164), vec3(0.400, 0.369, 0.400), vec3(0.263, 0.294, 0.165), vec3(0.424, 0.471, 0.180));
	vec3 gNear    = nearColour();
	vec3 moteC    = worn(vec3(0.878, 0.769, 0.494), vec3(0.910, 0.651, 0.729), vec3(0.776, 0.812, 0.420), vec3(0.835, 0.420, 0.260));
	vec3 moteCore = worn(vec3(0.976, 0.886, 0.686), vec3(0.961, 0.843, 0.878), vec3(0.961, 0.933, 0.737), vec3(0.930, 0.670, 0.400));

	// Base twilight / washi dawn sky gradient
	vec3 col = mix(skyTop, skyLow, smoothstep(0.0, 0.88, y));

	// Window close/open origin in aspect coordinates
	vec2 ev = vec2(origin.x * R, origin.y);
	float evDistX = x - ev.x;
	float partBell = exp(-(evDistX * evDistX) / (0.38 * 0.38));
	float pClamped = clamp(partAmt, -1.2, 1.35);
	float partPush = pClamped * partBell;
	float partSway = (evDistX / (0.12 + abs(evDistX))) * partPush;

	// Huge full moon (night) or vermilion sun (day), gliding along a subtle poetic hour arc
	float cx = R * (0.29 + 0.07 * sunShift) - parallax * 0.008;
	float cy = 0.49 + 0.04 * sunShift * sunShift;
	float rad = min(0.172, R * 0.24);
	vec2 dd = vec2(x - cx, y - cy);
	float d = length(dd);

	// Delicate twilight starlight in upper night sky (completely calm at rest)
	if (light < 0.5 && y < 0.44 && d > rad * 1.45) {
		vec2 sg = vec2(x, y) * 32.0;
		vec2 si = floor(sg);
		vec2 sf = sg - si;
		float rnd = hash12(si + vec2(17.0, 43.0));
		if (rnd > 0.942) {
			vec2 sp = vec2(hash12(si + vec2(3.1, 9.7)), hash12(si + vec2(8.3, 2.4))) * 0.6 + 0.2;
			float sd = length(sf - sp);
			float sr = 0.060 + 0.040 * hash12(si + vec2(11.0, 5.0));
			float sb = (1.0 - smoothstep(sr * 0.15, sr, sd))
			         * (1.0 - y / 0.44)
			         * smoothstep(rad * 1.45, rad * 2.4, d)
			         * (0.38 + 0.48 * hash12(si + vec2(21.0, 13.0)));
			sb *= 1.0 + 0.20 * wakeAmt * sin(rnd * 60.0 + mistFlow * 4.0);
			col = min(vec3(1.0), col + vec3(0.922, 0.890, 0.824) * sb * (1.0 - light));
		}
	}

	// Soft atmospheric bloom around moon/sun (gently breathes on arrival/unlock)
	float breath = 1.0 + 0.14 * wakeAmt;
	float dw = d / (0.55 * breath);
	float dt = d / (0.25 * breath);
	float hw = exp(-dw * dw) * mix(0.56, 0.58, light);
	float ht = exp(-dt * dt) * mix(0.28, 0.34, light);
	col = mix(col, glowC, hw);
	col = mix(col, mix(glowC, discC, 0.5), ht);

	// Horizon mist bank flowing softly with mistFlow & windBias
	float fogY = smoothstep(0.58, 0.96, y);
	if (fogY > 0.001) {
		float fShift = mistFlow * 0.22 + windBias * 0.06;
		float fn = fbm2(vec2((x - fShift - partSway * 0.18) * 2.5, y * 4.5), 701.0, 4);
		float fa = fogY * (0.38 + 0.34 * fn) * (1.0 - clamp(abs(partPush) * 0.32, 0.0, 0.38));
		col = mix(col, hazeC, fa);
	}

	// Luminous full moon with painterly lunar mare / vermilion dawn sun disc
	if (d < rad + aa * 2.0) {
		float dm = 1.0 - smoothstep(max(0.0, rad - aa), rad + aa, d);
		vec3 dc = discC;
		if (light < 0.5) {
			float ma = smoothstep(0.48, 0.76, fbm2(dd * 6.5 + vec2(3.2, 2.7), 705.0, 4)) * 0.28;
			dc = mix(dc, discAlt, ma);
		} else {
			float wa = smoothstep(cy - rad, cy + rad, y) * 0.34;
			dc = mix(dc, discAlt, wa);
		}
		col = mix(col, dc, dm);
	}

	// Low dark rolling hill along the meadow horizon
	float hx = x + parallax * 0.022;
	float hill = 0.825 - 0.045 * sin(hx * 2.1 + 1.2) - 0.026 * cos(hx * 4.5);
	if (y > hill - 0.016) {
		float hm = smoothstep(hill - 0.008, hill + 0.012, y) * 0.62;
		vec3 hillCol = gFar;
		float hRimX = (x - cx) / 0.44;
		float crest = exp(-max(0.0, y - hill) / 0.014) * exp(-hRimX * hRimX);
		hillCol = mix(hillCol, mix(glowC, discC, 0.46), crest * 0.22 * (1.0 + 0.14 * wakeAmt));
		col = mix(col, hillCol, hm);
	}

	// Moon/sun backlight for the grass
	vec3 rimC = mix(glowC, discC, mix(0.54, 0.48, light));
	// In the second set the far grass catches green, the middle gold and the near orange, so that they stay apart.
	vec3 rimFar = mix(rimC, mix(vec3(0.663, 0.714, 0.396), vec3(0.706, 0.600, 0.240), light), dress);
	vec3 rimStem = mix(rimC, mix(vec3(0.475, 0.525, 0.235), vec3(0.820, 0.520, 0.090), light), dress);
	vec3 rimMid = mix(rimC, mix(vec3(0.925, 0.722, 0.365), vec3(0.820, 0.520, 0.090), light), dress);
	float wakeRim = 1.0 + 0.16 * wakeAmt;

	// Grass Layer 0 (Far)
	{
		vec2 g0 = grass(0, near.x, x, y, aa, R);
		if (g0.x > 0.001) {
			float bk0 = clamp(mix(rim(d, 0.36) * 0.08, rim(d, 0.36) * 0.22 + rim(d, 0.64) * 0.08, g0.y) * wakeRim, 0.0, 0.36);
			col = mix(col, mix(gFar, rimFar, bk0), g0.x * 0.82);
		}
	}

	// Dreamy low meadow mist separating far and mid silver-grass
	if (y > 0.62) {
		float md = (y - 0.84) / 0.08;
		float mBase = exp(-md * md) * 0.30;
		float mNoise = (0.72 + 0.46 * fbm2(vec2((x - mistFlow * 0.34 - windBias * 0.08 - partSway * 0.22) * 2.2, y * 5.8), 719.0, 2));
		float ma = mBase * mNoise * (1.0 - clamp(abs(partPush) * 0.42, 0.0, 0.48));
		col = mix(col, hazeC, clamp(ma, 0.0, 0.44));
	}

	// Grass Layer 1 (Mid) — graceful curved stalks + glowing backlit plumes
	{
		vec2 g1 = grass(1, near.y, x, y, aa, R);
		if (g1.x > 0.001) {
			float stalkBk = rim(d, 0.36) * 0.48 * wakeRim;
			float plumeBk = (rim(d, 0.36) * 0.72 + rim(d, 0.64) * 0.22) * wakeRim;
			float bk1 = clamp(mix(stalkBk, max(stalkBk, plumeBk), g1.y), 0.0, 0.82);
			col = mix(col, mix(gMid + dress * g1.y * mix(vec3(0.170, 0.085, -0.030), vec3(0.260, 0.060, -0.080), light), mix(rimStem, rimMid, min(1.0, g1.y * 1.8)), bk1), g1.x * 0.92);
		}
	}

	// Floating Golden Fireflies (Night) / Drifting Sakura Petals (Day)
	// Clean 2D jittered cell-grid (3x3 neighbourhood), nestled between mid & near grass!
	{
		float yTop = moteTop(), yBot = moteEnd();
		for (uint left = near.w; left != 0u; left &= left - 1u) {
			int k = lowest(left);
			vec2 cid = vec2(cells.w, mote) + vec2(float(k % 5), float(k / 5));
			float rSize = moteSize(cid);
			float rBr   = hash12(cid + vec2(101.9, 67.3));
			float rPh   = motePhase(cid);

			vec2 mBase = moteBase(cid);
			// Smooth vertical meadow-band mask in screen space so petals/fireflies
			// drift seamlessly across arbitrary mistFlow uptime without running dry
			float bandMask = smoothstep(yTop, yTop + 0.08, mBase.y)
			               * (1.0 - smoothstep(yBot - 0.06, yBot, mBase.y));
			if (bandMask <= 0.001) continue;

			vec2 mPos = mBase + moteGust(mBase, ev, pClamped);
			vec2 dVec = vec2(x, y) - mPos;
			float br = (0.56 + 0.42 * rBr) * bandMask;

			if (light < 0.5) {
				// Night: warm golden fireflies with soft staggered pulse on arrival/unlock
				float moonClear = smoothstep(rad * 1.06, rad * 1.40, length(mPos - vec2(cx, cy)));
				if (moonClear <= 0.001) continue;
				float mr = 0.0023 + 0.0036 * rSize;
				float reach = mr * 10.2;
				float d2 = dot(dVec, dVec);
				if (d2 >= reach * reach) continue;

				float dm = sqrt(d2);
				float pulse = 0.5 + 0.5 * sin(wakeAmt * 5.2 + rPh * 6.283185 + mistFlow * 2.2);
				float wakeBoost = 1.0 + wakeAmt * (0.28 + 0.46 * pulse);
				float win = 1.0 - smoothstep(reach * 0.15, reach, dm);
				float hNorm = dm / (mr * 3.4);
				float halo = exp(-hNorm * hNorm) * win * br * moonClear * 0.42 * wakeBoost;
				float core = (1.0 - smoothstep(mr * 0.12, mr * 1.12, dm)) * br * moonClear * min(1.28, wakeBoost);
				col = clamp(mix(col + halo * moteC, moteCore, clamp(core, 0.0, 1.0)), 0.0, 1.0);
			} else {
				// Day: delicate notched sakura petals suspended & tumbling softly in the breeze
				float mr = 0.0052 + 0.0044 * rSize;
				float reach = mr * 2.3;
				if (dot(dVec, dVec) >= reach * reach) continue;

				float mDistEv = length(mBase - ev);
				float mBell = exp(-(mDistEv * mDistEv) / (0.42 * 0.42));
				float ang = (-0.55 + 0.75 * rPh)
				          + pClamped * mBell * (1.35 * (rBr - 0.3))
				          + mistFlow * 0.28 * (0.5 + rSize);
				float ca = cos(ang), sa = sin(ang);
				float rx = (dVec.x * ca + dVec.y * sa) / (mr * 1.55);
				float ry = (-dVec.x * sa + dVec.y * ca) / (mr * 0.74);

				// Authentic sakura petal silhouette with subtle twin lobes & tip notch
				float taper = mix(0.76, 1.08, smoothstep(-0.85, 0.55, rx));
				float nx = (rx - 0.92) / 0.32;
				float ny = ry / 0.34;
				float notch = 0.24 * exp(-nx * nx) * exp(-ny * ny);
				float pDist = length(vec2(rx, ry / taper)) + notch;
				float pAA = aa / max(mr * 0.74, 0.001);
				float pt = (1.0 - smoothstep(max(0.0, 0.72 - pAA), 1.06 + pAA, pDist)) * br * 0.86;
				if (pt > 0.001) {
					float tip = smoothstep(-0.6, 0.8, rx);
					// Sunlit dawn glint on arrival/unlock
					float gSin = 0.5 + 0.5 * sin(wakeAmt * 4.8 + rPh * 6.283185 + mistFlow * 2.5);
					float glint = wakeAmt * gSin * gSin * 0.45;
					vec3 petalCol = mix(moteC, moteCore, clamp(tip * 0.48 + glint, 0.0, 0.92));
					col = mix(col, petalCol, pt);
				}
			}
		}
	}

	// Grass Layer 2 (Near) — bold foreground silver-grass silhouettes + plumes
	{
		vec2 g2 = grass(2, near.z, x, y, aa, R);
		if (g2.x > 0.001) {
			float stalkBk = rim(d, 0.36) * 0.26 * wakeRim;
			float plumeBk = (rim(d, 0.36) * 0.56 + rim(d, 0.64) * 0.18) * wakeRim;
			float bk2 = clamp(mix(stalkBk, max(stalkBk, plumeBk), g2.y), 0.0, 0.72);
			col = mix(col, nearGrass(g2.y, d, rad, rimC, bk2), g2.x);
		}
	}

	// Subtle dark meadow-floor anchor at the very bottom edge so roots sit solidly in earth
	if (y > 0.955) {
		float ground = smoothstep(0.958, 1.0, y) * 0.78;
		col = mix(col, gNear, ground);
	}

	// Subtle washi/atmospheric grain + triangular-PDF 8-bit dither (eliminates all sky banding!)
	if (quality > 0.0) {
		col += quality * (fbm2(vec2(x, y) * 3.5, 512.0, 2) - 0.5) * mix(0.014, 0.022, light);
	}
	vec2 px = uv * area;
	float dither = (hash12(px) + hash12(px + vec2(17.3, 41.7)) - 1.0) / 255.0;
	col = clamp(col + dither, 0.0, 1.0);

	fragColor = vec4(col, 1.0) * qt_Opacity;
}
