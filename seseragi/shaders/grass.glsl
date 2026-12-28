// The blades themselves, for susuki.frag and meadow.frag, which say before this what the
// tile found (near, cells).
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

float rim(float d, float wide) { return exp(-(d * d) / (wide * wide)); }

// The lowest bit that is set.
int lowest(uint m) { return int(floatBitsToUint(float(m & (~m + 1u))) >> 23u) - 127; }

// Curved susuki stalks + feathery plumed tips of one layer, those that reach
// this tile; returns vec2(coverage, plumeMask).
vec2 grass(int i, uint here, float x, float y, float aa, float R) {
	Layer l = layerOf(i);
	x += parallax * l.depth;
	float cov = 0.0;
	float plumeGlow = 0.0;
	float widest = l.widthNorm * 1.25 + 0.00032 + aa * 1.48;

	while (here != 0u) {
		int k = lowest(here);
		here &= here - 1u;
		int b = k % l.blades;
		float cell = cells[i % 3] + float(k / l.blades);
		Blade g = bladeOf(l, cell, b, R);
		float r4 = fifth(l, cell, b);
		float w0 = l.widthNorm * (0.65 + 0.60 * r4);

		// Analytical perpendicular distance to curved stalk x(t) = bx + bend*(0.15*t + 0.85*t^2)
		float t = (g.by - y) / g.hgt;
		if (t >= 0.0 && t <= 1.05) {
			float tc = min(t, 1.0);
			float dx = x - g.bx - g.bend * tc * (0.15 + 0.85 * tc);
			float slope = g.bend * (0.15 + 1.70 * tc) / g.hgt;
			float steep = 1.0 + slope * slope;
			if (dx * dx < widest * widest * steep) {
				float dyCap = max(0.0, t - 1.0) * g.hgt;
				float dStalk = sqrt(dx * dx / steep + dyCap * dyCap);
				float invT = 1.0 - tc;
				float w = w0 * invT * (0.15 + 0.85 * invT) + 0.00032;
				// Sub-pixel hairline AA prevents sparkling on slender tips at 1080p
				float wEff = max(w, aa * 0.48);
				float fadeThin = clamp(w / wEff, 0.42, 1.0);
				float stalkCov = (1.0 - smoothstep(max(0.0, wEff - aa), wEff + aa, dStalk)) * fadeThin;
				cov = max(cov, stalkCov);
			}
		}

		// Feathery susuki plume (ho) crowning taller stalks
		if (r4 < l.plumeProb) {
			vec2 tip = vec2(g.bx + g.bend, g.by - g.hgt);
			vec2 p = vec2(x, y) - tip;
			float L = g.plume;
			float maxR = L * 1.28;
			if (dot(p, p) < maxR * maxR) {
				vec2 dir = plumeDir(g);
				float u = dot(p, dir) / L;
				if (u > -0.06 && u < 1.12) {
					float uc = clamp(u, 0.0, 1.0);
					// Drooping silky plume spine under gentle gravity
					vec2 spinePt = tip + dir * (uc * L) + vec2(0.0, L * 0.32 * uc * uc);
					vec2 dp = vec2(x, y) - spinePt;
					vec2 perp = vec2(-dir.y, dir.x);
					float v = dot(dp, perp);

					float env = sin(uc * 3.14159265) * (1.0 - 0.30 * uc);
					float baseHW = L * 0.23 * (0.14 + 0.86 * env);
					// Fuller drooping hairs on the lower (+y) side of the plume
					float asym = mix(0.80, 1.26, smoothstep(-baseHW, baseHW, dp.y));
					float halfW = baseHW * asym;
					float vNorm = abs(v) / max(halfW, 0.0005);

					if (vNorm < 1.25) {
						float pSeed = g.r0 * 37.0 + g.r3 * 19.0;
						float wob = vnoise1(uc * 8.0 + pSeed, 71.0);
						float strands = 0.5 + 0.5 * sin(uc * 22.0 - vNorm * 5.2 + wob * 1.8 + pSeed);
						float fine = 0.5 + 0.5 * sin(uc * 44.0 - vNorm * 10.5 + pSeed * 1.7);
						strands *= 0.58 + 0.42 * fine;

						float rachW = max(w0 * 0.36 * (1.0 - 0.72 * uc), aa * 0.50);
						float rachis = (1.0 - smoothstep(max(0.0, rachW - aa), rachW + aa, abs(v)))
						             * smoothstep(-0.04, 0.06, u)
						             * (1.0 - smoothstep(0.68, 1.04, u));

						float edge = 0.58 + 0.46 * strands;
						float pAA = aa / max(halfW, 0.002);
						float feather = 1.0 - smoothstep(edge * 0.20, edge + pAA, vNorm);
						feather *= mix(0.86, 0.28 + 0.72 * strands, smoothstep(0.10, 0.82, vNorm));
						feather *= smoothstep(-0.02, 0.14, u) * (1.0 - smoothstep(0.74, 1.10, u));

						float pCov = max(rachis * 0.92, feather * 0.88);
						cov = max(cov, pCov);
						plumeGlow = max(plumeGlow, feather * 0.95);
					}
				}
			}
		}
	}

	return vec2(cov, plumeGlow);
}
