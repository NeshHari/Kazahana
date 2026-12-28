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
};

float sq(float v) { return v * v; }

// Pure hash & smooth value noise (no textures, zero tiling repeat, crisp at any DPI)
float hash12(vec2 p) {
	vec3 p3 = fract(vec3(p.xyx) * 0.1031);
	p3 += dot(p3, p3.yzx + 33.33);
	return fract((p3.x + p3.y) * p3.z);
}

float hash11(float p) {
	p = fract(p * 0.1031);
	p *= p + 33.33;
	p *= p + p;
	return fract(p);
}

float vnoise1(float x, float seed) {
	float i = floor(x);
	float f = x - i;
	float u = f * f * (3.0 - 2.0 * f);
	return mix(hash11(i + seed), hash11(i + 1.0 + seed), u);
}

float fbm1(float x, float seed, int oct) {
	float acc = 0.0, amp = 0.5, tot = 0.0, f = 1.0;
	for (int o = 0; o < 6; o++) {
		if (o >= oct) break;
		acc += amp * vnoise1(x * f, seed + float(o) * 19.37);
		tot += amp;
		amp *= 0.5;
		f *= 2.02;
	}
	return acc / tot;
}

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

// Analytical mountain ridge height for layer r (0 = farthest, 3 = nearest)
float ridgeHeight(float x, float R, int r) {
	float fr = float(r);
	float tops[4] = float[4](0.59, 0.67, 0.735, 0.785);
	float amps[4] = float[4](0.135, 0.105, 0.072, 0.042);
	float rough = fbm1(x * (1.7 + fr * 0.85) + 10.0 * fr, 110.0 + fr * 23.0, 5);
	float n2 = fbm1(x * (1.05 + fr * 0.65) + 20.0 * fr, 220.0 + fr * 17.0, 4);
	float ridged = 1.0 - abs(2.0 * n2 - 1.0);
	float v = clamp(0.55 * ridged * ridged + 0.45 * rough, 0.0, 1.0);
	// Smoothly remap typical noise range [0.14..0.90] to [0..1] without flat-clipping peaks
	v = smoothstep(0.14, 0.90, v);
	float h = tops[r] - amps[r] * v + amps[r] * 0.36;
	if (r == 0) {
		float d0 = (x - R * 0.60) / 0.16;
		h -= 0.105 * exp(-d0 * d0);
	} else if (r == 1) {
		float d1 = (x - R * 0.22) / 0.22;
		h -= 0.058 * exp(-d1 * d1);
	}
	return h;
}

// A colour by night and by day, in the first set of colours and in the second.
vec3 dye(vec3 night, vec3 day, vec3 night1, vec3 day1) { return mix(mix(night, day, light), mix(night1, day1, light), dress); }

void main() {
	vec2 uv = qt_TexCoord0;
	float H = max(1.0, area.y);
	float R = area.x / H;
	// Aspect-normalized coordinates: works on 1080p, 1440p, 4K, ultrawide, portrait & mixed scales.
	float x = uv.x * R;
	float y = uv.y;
	float aa = 1.35 / H;
	// Ukiyo by night and by day, then Gruvbox (themes/ukiyo*.toml, themes/gruvbox*.toml)
	vec3 skyTop  = dye(vec3(0.021, 0.056, 0.092), vec3(0.953, 0.925, 0.875), vec3(0.078, 0.086, 0.090), vec3(0.976, 0.961, 0.843));
	vec3 skyMid  = dye(vec3(0.032, 0.121, 0.195), vec3(0.949, 0.875, 0.780), vec3(0.145, 0.145, 0.122), vec3(0.973, 0.922, 0.749));
	vec3 skyLow  = dye(vec3(0.072, 0.230, 0.351), vec3(0.929, 0.765, 0.612), vec3(0.290, 0.239, 0.165), vec3(0.937, 0.812, 0.573));
	vec3 discC   = dye(vec3(0.949, 0.910, 0.812), vec3(0.851, 0.278, 0.169), vec3(0.933, 0.875, 0.706), vec3(0.788, 0.286, 0.165));
	vec3 discAlt = dye(vec3(0.831, 0.773, 0.639), vec3(0.925, 0.420, 0.329), vec3(0.847, 0.741, 0.525), vec3(0.867, 0.424, 0.208));
	vec3 glowC   = dye(vec3(0.320, 0.528, 0.708), vec3(0.949, 0.643, 0.467), vec3(0.533, 0.427, 0.224), vec3(0.949, 0.639, 0.361));
	// Low over the hills the glow has a colour of its own in Gruvbox: embers by night, apricot by day.
	vec3 hazeC   = mix(glowC, mix(vec3(0.784, 0.408, 0.169), vec3(0.949, 0.690, 0.408), light), dress);
	vec3 mistC   = dye(vec3(0.168, 0.346, 0.490), vec3(0.965, 0.906, 0.831), vec3(0.322, 0.404, 0.353), vec3(0.949, 0.898, 0.737));
	// The second ridge has a greener mist in Gruvbox by night, or it would be as aqua as the first.
	vec3 mistG   = mix(mistC, mix(vec3(0.353, 0.396, 0.251), mistC, light), dress);
	vec3 cloudC  = dye(vec3(0.092, 0.250, 0.379), vec3(0.980, 0.965, 0.933), vec3(0.239, 0.227, 0.196), vec3(0.992, 0.976, 0.894));
	vec3 lakeTop = dye(vec3(0.033, 0.134, 0.214), vec3(0.482, 0.447, 0.478), vec3(0.149, 0.216, 0.200), vec3(0.353, 0.502, 0.471));
	vec3 lakeBot = dye(vec3(0.019, 0.048, 0.080), vec3(0.275, 0.255, 0.298), vec3(0.059, 0.075, 0.075), vec3(0.184, 0.290, 0.282));
	vec3 reflC   = dye(vec3(0.898, 0.847, 0.722), vec3(0.933, 0.553, 0.376), vec3(0.902, 0.796, 0.580), vec3(0.984, 0.627, 0.306));

	vec3 rCols[4];
	rCols[0] = dye(vec3(0.110, 0.266, 0.394), vec3(0.729, 0.694, 0.655), vec3(0.208, 0.282, 0.247), vec3(0.702, 0.741, 0.596));
	rCols[1] = dye(vec3(0.069, 0.191, 0.295), vec3(0.557, 0.522, 0.549), vec3(0.220, 0.251, 0.149), vec3(0.541, 0.588, 0.376));
	rCols[2] = dye(vec3(0.041, 0.125, 0.199), vec3(0.392, 0.365, 0.416), vec3(0.125, 0.165, 0.137), vec3(0.310, 0.478, 0.376));
	rCols[3] = dye(vec3(0.025, 0.074, 0.122), vec3(0.239, 0.224, 0.271), vec3(0.071, 0.086, 0.078), vec3(0.184, 0.275, 0.227));

	// The lake and the nearest ridge hide all that is behind them, so find the
	// farthest thing seen here and begin with that.
	float shore = 0.812 + 0.006 * sin((x + parallax * 0.05) * 3.0 + 0.8) + 0.0025 * cos((x + parallax * 0.05) * 7.2);
	bool water = y >= shore + aa * 1.2;
	float pScales[4] = float[4](0.020, 0.044, 0.076, 0.115);
	// The highest each ridge can reach: above it, and its mist, there is no need to ask.
	float peaks[4] = float[4](0.398, 0.544, 0.688, 0.757);
	float ridge[4] = float[4](9.0, 9.0, 9.0, 9.0);
	int first = -1;
	for (int r = 3; r >= 0 && !water; r--) {
		if (y < peaks[r] - 0.070) continue;
		ridge[r] = ridgeHeight(x + parallax * pScales[r], R, r);
		if (y >= ridge[r] + aa) { first = r; break; }
	}
	bool open = !water && first < 0;

	// Base sky gradient
	vec3 col = mix(mix(skyTop, skyMid, smoothstep(0.0, 0.44, y)), skyLow, smoothstep(0.30, 0.75, y));

	// High drifting silk clouds (glides slowly with mistFlow + subtle wind lean)
	float cloudY = exp(-sq((y - 0.22) / 0.14));
	if (open && cloudY > 0.01) {
		float cn = fbm2(vec2((x - mistFlow * 0.16 - windBias * 0.05) * 1.4, y * 4.5), 19.0, 4);
		float cf = cloudY * smoothstep(0.47, 0.78, cn) * mix(0.26, 0.42, light);
		col = mix(col, cloudC, cf);
	}

	// Sparse twilight starlight (night only; subtle grid-jittered stars, zero shimmer at rest)
	if (open && light < 0.5 && y < 0.52) {
		vec2 sg = vec2(x, y) * 34.0;
		vec2 si = floor(sg);
		vec2 sf = sg - si;
		float rnd = hash12(si + vec2(17.0, 43.0));
		if (rnd > 0.925) {
			vec2 sp = vec2(hash12(si + vec2(3.1, 9.7)), hash12(si + vec2(8.3, 2.4))) * 0.6 + 0.2;
			float sd = length(sf - sp);
			float sr = 0.065 + 0.045 * hash12(si + vec2(11.0, 5.0));
			float sb = smoothstep(sr, sr * 0.15, sd) * (1.0 - y / 0.52) * (0.45 + 0.55 * hash12(si + 21.0));
			// Gentle glint on arrival/unlock, completely calm at rest
			sb *= 1.0 + 0.22 * wakeAmt * sin(rnd * 60.0 + mistFlow * 4.0);
			col = min(vec3(1.0), col + mix(vec3(0.922, 0.890, 0.824), vec3(0.867, 0.780, 0.631), dress) * sb * (1.0 - light));
		}
	}

	// Moon or red sun: placed gently along a poetic arc by the hour of day (sunShift in [-1..1])
	// At sunShift = 0, stands at exact canonical rest spot (R * 0.67, 0.31).
	float cx = R * (0.67 + 0.08 * sunShift) - parallax * 0.008;
	float cy = 0.31 + 0.045 * sunShift * sunShift;
	float rad = 0.098;
	vec2 dd = vec2(x - cx, y - cy);
	float d = length(dd);

	// Soft atmospheric bloom (gentle subtle swell on arrival/unlock, strictly bounded for contrast)
	float breath = 1.0 + 0.16 * wakeAmt;
	if (open) {
		col = mix(col, glowC, exp(-sq(d / (0.50 * breath))) * mix(0.48, 0.52, light));
		col = mix(col, mix(glowC, discC, 0.45), exp(-sq(d / (0.18 * breath))) * mix(0.32, 0.40, light));
		float hg = exp(-sq(dd.x / 0.46)) * exp(-sq((y - 0.62) / 0.14)) * mix(0.30, 0.36, light);
		col = mix(col, hazeC, hg);
	}

	// Moon / sun disc
	if (open && d < rad + aa * 2.0) {
		float dm = smoothstep(rad + aa, rad - aa, d);
		vec3 dc = discC;
		if (light < 0.5) {
			float ma = smoothstep(0.48, 0.76, fbm2(vec2(x - cx, y - cy) * 7.5 + 3.0, 29.0, 3)) * 0.30;
			dc = mix(dc, discAlt, ma);
		} else {
			float wa = smoothstep(cy - rad, cy + rad, y) * 0.30;
			dc = mix(dc, discAlt, wa);
		}
		col = mix(col, dc, dm);
	}

	// Window close/open parting centre in aspect coordinates
	vec2 ev = vec2(origin.x * R, origin.y);
	float evDistX = x - ev.x;
	float partBell = exp(-sq(evDistX / 0.36));
	// Mist parting pushes fog gently outward from the window's horizontal spot & thins it there
	float partPush = clamp(partAmt, -1.2, 1.2) * partBell;

	// 4 layered ink-wash mountain ridges + subtle moon/sun crest rim-light + flowing valley mist
	float mSpeeds[3] = float[3](0.36, 0.62, 0.94);

	if (!water) {
		vec3 rimTint = mix(mix(glowC, discC, 0.42), mix(glowC, discC, 0.35), light);
		for (int r = 0; r < 4; r++) {
			if (r < first) continue;
			float rx = x + parallax * pScales[r];
			float ry = ridge[r];
			if (y >= ry - aa * 2.0) {
				float mass = smoothstep(ry - aa, ry + aa, y);
				float wash = 1.0 - 0.56 * smoothstep(ry, ry + 0.115, y);
				float inkTex = quality > 0.0 ? 1.0 + quality * 0.08 * (fbm2(vec2(rx, y) * 16.0, 350.0 + float(r) * 7.0, 2) - 0.5) : 1.0;
				vec3 rc = rCols[r];
				vec3 under = mix(rc, r == 1 ? mistG : mistC, 0.58);
				vec3 layer = rc * (wash * inkTex) + under * (1.0 - wash);
				// Subtle twilight/dawn rim-light along crests facing the moon/sun
				float crest = exp(-max(0.0, y - ry) / 0.009) * exp(-sq((x - cx) / (0.48 + 0.08 * float(r))));
				float rimAmt = crest * (0.28 - 0.05 * float(r)) * (1.0 + 0.18 * wakeAmt) * mix(0.85, 0.60, light);
				layer = mix(layer, rimTint, clamp(rimAmt, 0.0, 0.32));
				col = mix(col, layer, mass);
			}
			// Valley mist nestled below ridges 0, 1, 2
			if (r < 3 && abs(y - (ry + 0.062)) < 0.13) {
				float fr = float(r);
				// Flow horizontally with mistFlow & part outward from window close/open!
				float drift = mistFlow * mSpeeds[r] + windBias * (0.08 + 0.04 * fr);
				float sway = sign(evDistX + 0.0001) * partPush * (0.28 + 0.08 * fr);
				float mx = (x - drift - sway) * (1.7 + fr * 0.5);
				float my = (y - partPush * 0.026) * (6.2 + fr * 1.4);
				float mn = fbm2(vec2(mx, my), 310.0 + fr * 29.0, 4);
				float foot = ry + 0.062 - 0.014 * (mn - 0.5) + abs(partPush) * 0.024;
				float mf = exp(-sq((y - foot) / 0.036)) * (0.40 + 0.60 * mn) * (0.60 - fr * 0.09);
				// Thin mist softly right where a window closed so the valley opens up!
				mf *= 1.0 - clamp(abs(partPush) * 0.72, 0.0, 0.78);
				col = mix(col, r == 1 ? mistG : mistC, mf);
			}
		}
	}

	// Mirror lake at bottom with fine shimmering moon/sun reflection path
	if (y >= shore - 0.04) {
		float inLake = smoothstep(shore - aa * 1.2, shore + aa * 1.2, y);
		if (inLake > 0.0) {
			float lt = smoothstep(shore, 1.0, y);
			vec3 lcol = mix(lakeTop, lakeBot, lt);
			float colW = 0.036 + 0.072 * lt;
			// Beside the path there is nothing of it to see.
			if (abs(x - cx) < colW * 4.2 + 0.06) {
				float lakeShift = mistFlow * 0.45 + partAmt * 0.25 + wakeAmt * 0.18;
				float rip1 = fbm2(vec2((x - lakeShift * 0.12) * 4.5, y * 72.0 + lakeShift * 1.6), 411.0, 3);
				float rip2 = fbm2(vec2((x + lakeShift * 0.08) * 11.0, y * 150.0 - lakeShift * 2.2), 417.0, 2);
				// Gentle spreading ripple across the lake from the event's x position
				float wave = sin(abs(evDistX) * 26.0 - partAmt * 9.0) * exp(-abs(evDistX) * 2.8) * partAmt * 0.022;
				float distX = abs(x - cx) + 0.026 * (rip1 - 0.5) * (0.35 + lt) + 0.010 * (rip2 - 0.5) + wave;
				float sparkle = smoothstep(0.56, 0.86, 0.5 + 0.5 * sin(y * 340.0 + rip1 * 14.0 + rip2 * 6.0 + lakeShift * 4.2));
				float glowPath = exp(-sq(distX / (colW * 1.4))) * 0.34;
				float glitter = exp(-sq(distX / colW)) * sparkle * 0.68;
				float sh = (glowPath + glitter) * (1.0 - 0.25 * lt) * mix(0.78, 0.66, light);
				lcol = mix(lcol, reflC, sh);
			}
			col = mix(col, lcol, inLake);
		}
		if (abs(y - shore) < 0.054) {
			float sm = exp(-sq((y - shore) / 0.018)) * (0.5 + 0.5 * fbm2(vec2((x - mistFlow * 0.3) * 2.2, y * 10.0), 419.0, 3)) * mix(0.32, 0.44, light);
			col = mix(col, mistC, sm);
		}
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
