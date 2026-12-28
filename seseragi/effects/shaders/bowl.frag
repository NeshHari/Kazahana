#version 440
// A round glass with a liquid in it, seen from the side: see Bowl.qml. Lengths in logical
// pixels, from the middle of the glass, upwards.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float dots;      // dots of the screen to a pixel
	float reach;     // from the middle to the middle of the glass's wall
	float thick;     // of the wall, where the liquid is deep in colour
	float gap;       // between the wall and the pale water inside it
	float level;     // how high it stands
	float lean;      // how far it has swung to a side, as an angle
	float swell;     // how high its slow waves are, and how far they have come
	float phase;
	float ripple;    // the same for the ring a drop has made
	float beat;
	float clear;     // how much of it is seen in the middle
	float lens;      // how far its surface is seen from above
	float gloss;     // the lamp on the wall
	float glow;
	float stream;    // how thick the stream is that is poured in
	vec2 area;
	vec4 drop;       // where, how large, and how much of it is there
	vec4 color;
	vec4 deep;
	vec4 shine;
	vec4 film;       // the empty glass
};

float cover(float d) { return clamp(0.5 - d * dots, 0.0, 1.0); }
// The waves run in from both sides, or out to them, and meet in a round top.
float waves(float x) {
	float b = (sqrt(x * x + 0.02 * reach * reach) - 0.1414 * reach) / reach;
	return swell * (sin(b * 3.7 + phase) + 0.45 * sin(b * 7.3 + phase * 1.31 + 1.7)) + ripple * cos(b * 10.0 - beat) * exp(-2.2 * b);
}

void main() {
	vec2 p = qt_TexCoord0 * area - vec2(area.x * 0.5);
	p.y = -p.y;
	float r = max(length(p), 0.001), wall = abs(r - reach) - thick * 0.5, room = reach - thick * 0.5 - gap;
	// All of it swings as one, so there is never more or less of it.
	float s = sin(lean), c = cos(lean);
	vec2 q = vec2(c * p.x + s * p.y, c * p.y - s * p.x);
	float w = waves(q.x), slope = waves(q.x + 0.5) - waves(q.x - 0.5);
	// It climbs the wall a little on both sides of it.
	float climb = min(thick * 0.22, 2.0) * exp(min(wall, 0.0) / max(0.8, thick * 0.13)) * abs(p.x) / r;
	float up = q.y - level - w, d = (up - climb) / sqrt(1.0 + slope * slope);
	// Little of it cannot lie level across the wall: it gathers there, round at both ends, and in the
	// end is one drop. All but a little is the same from above.
	float clings = smoothstep(0.80, 0.96, abs(level) / reach);
	if (clings > 0.0) {
		float wet = (acos(clamp(-level / reach, -1.0, 1.0)) + 3.0 * max(level / reach - 1.0, 0.0)) * reach, end = min(thick * 0.5, wet);
		float far = abs(atan(q.x, -q.y)) * reach - wet + end;
		d = mix(d, length(vec2(max(far, 0.0), r - reach)) + min(far, 0.0) - end + max(-level - reach, 0.0), clings);
	}
	float below = clamp(-up / (1.7 * reach), 0.0, 1.0);
	vec3 tone = mix(color.rgb, deep.rgb, smoothstep(0.0, 1.0, below));

	vec4 o = vec4(0.0);
	// The pale water inside, lighter at the top, and its surface.
	float in_ = cover(r - room);
	if (clear > 0.0 && in_ > 0.0) {
		float ds = up / sqrt(1.0 + slope * slope), half_ = sqrt(max(room * room - level * level, 1.0));
		float bow = lens * sqrt(max(0.0, 1.0 - q.x * q.x / (half_ * half_)));
		float at = mix(0.6, 1.25, smoothstep(0.1, 0.75, abs(q.x) / reach));
		float a = clear * mix(0.62, 1.15, below) * cover(ds);
		o = vec4(tone, 1.0) * a;
		// The far edge of the surface lies a little higher than the near one.
		float top = cover(ds - bow) * (1.0 - cover(ds)), line = smoothstep(1.4, 0.2, abs(ds + 0.3));
		o = mix(o, vec4(shine.rgb, 1.0), clear * 0.85 * top);
		o = mix(o, vec4(shine.rgb, 1.0), min(1.0, clear * 3.4) * line * at * step(0.01, lens));
		o *= in_;
	}
	// What is poured in, and a drop on its way: they join the surface with a neck.
	float add = 0.0;
	if (stream > 0.0) {
		// Thinner the faster it falls, and wide where it goes in.
		float fall = reach - thick * 0.5 - p.y, wide = stream * (0.5 + 0.5 * exp(-3.0 * fall / reach)) + 0.9 * stream * exp(-max(up, 0.0) / (1.2 * stream));
		add = cover(abs(p.x) - wide) * smoothstep(-3.5 * stream, 0.5 * stream, up) * step(0.0, fall) * min(1.0, stream);
	}
	if (drop.w > 0.0) {
		vec2 f = p - drop.xy;
		// Longer above, as it falls.
		f.y *= f.y > 0.0 ? 0.72 : 1.0;
		float dc = length(f) - drop.z, k = drop.z * 1.6, h = max(k - abs(dc - up), 0.0) / k;
		float both = min(dc, up) - h * h * k * 0.25, near = r < reach ? both : dc;
		add = max(add, cover(near) * smoothstep(drop.z * 1.5, drop.z * 0.4, dc) * drop.w);
	}

	float glass = cover(wall);
	if (glow > 0.0) o += vec4(tone, 1.0) * (glow * exp(-max(wall, 0.0) / 3.2) * smoothstep(1.0, -9.0, d) * (1.0 - glass) * (1.0 - o.a));
	o = mix(o, vec4(film.rgb / max(film.a, 0.001), 1.0), film.a * glass);
	// The wall: a round tube, with the lamp above it to the left.
	float side = clamp((r - reach) / (thick * 0.5), -1.0, 1.0), front = sqrt(max(0.0, 1.0 - side * side));
	float lamp = dot(vec3(p / r * side, front), vec3(-0.36, 0.62, 0.70));
	// Away from it the liquid is deeper, and at its foot some of the light that went in comes out again.
	vec3 body = mix(tone, deep.rgb * 0.78, gloss * 0.62 * smoothstep(0.62, -0.25, lamp));
	body = mix(body, shine.rgb, gloss * (0.34 * smoothstep(0.55, 1.0, lamp) + 0.6 * smoothstep(0.955, 0.995, lamp)));
	body = mix(body, shine.rgb, gloss * 0.3 * smoothstep(0.2, 0.95, side) * smoothstep(-0.55, -1.0, p.y / r));
	// The light goes in at the surface.
	body = mix(body, shine.rgb, step(0.01, gloss) * (0.8 * smoothstep(1.9, 0.5, -d) + 0.22 * smoothstep(thick * 1.6, 0.0, -d)));
	o = mix(o, vec4(body, 1.0), glass * cover(d));
	o = mix(o, vec4(mix(color.rgb, shine.rgb, 0.3), 1.0), clamp(add, 0.0, 1.0) * (r < reach ? 1.0 - glass : 1.0));
	fragColor = o * qt_Opacity;
}
