#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float shore;
	float middle;
	float heap;
	float wide;
	float swing;
	vec2 area;
	vec2 ends;
	vec4 one;
	vec4 two;
	vec4 three;
	vec4 four;
	vec4 five;
	vec4 color;
	vec4 edge;
};

// How high the surface stands at x: the heap that came, spreading, and a swing
// of the surface that adds nothing to it. Both from effects.mjs.
float surface(float x) {
	float u = (x - middle) / wide, bell = exp(-u * u * 0.5);
	// It is held at the ends, where the surface goes round a corner.
	float held = smoothstep(ends.x, ends.x + 28.0, x) * smoothstep(ends.y, ends.y - 28.0, x);
	return (heap + swing * (1.0 - u * u)) * bell * held;
}
float drop(vec2 p, vec4 it, float d) {
	if (it.z < 0.3) return d;
	float e = length(p - it.xy) - it.z, k = it.z * 1.3;
	float h = max(k - abs(d - e), 0.0) / k;
	return min(d, e) - h * h * h * k / 6.0;
}
void main() {
	vec2 p = qt_TexCoord0 * area;
	float s = surface(p.x), slope = surface(p.x + 0.5) - surface(p.x - 0.5);
	float d = (p.y - shore - s) / sqrt(1.0 + slope * slope);
	// Where nothing stands out of it there is no line along it either.
	d += 1.0 - smoothstep(0.0, 1.0, s);
	d = drop(p, one, d); d = drop(p, two, d); d = drop(p, three, d); d = drop(p, four, d); d = drop(p, five, d);
	float fill = clamp(0.5 - d, 0.0, 1.0);
	// The liquid it lies on draws itself: only what stands out of it is drawn.
	fill *= smoothstep(-0.5, 0.5, p.y - shore);
	vec4 body = mix(color, edge + color * (1.0 - edge.a), clamp(1.5 - abs(d + 1.0), 0.0, 1.0));
	fragColor = body * fill * qt_Opacity;
}
