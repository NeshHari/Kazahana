// 32 numbers handed over in two matrices, as a curve that is smooth through all of them: what
// `watari hear` said, for uneri.frag and brim.frag.
float of(mat4 a, mat4 b, int i) {
	i = i < 0 ? -i : i > 31 ? 62 - i : i;
	return i < 16 ? a[i / 4][i % 4] : b[(i - 16) / 4][i % 4];
}
// How high it is at place x, 0 to 31, and how steeply that changes from one number to the next.
vec2 curve(mat4 a, mat4 b, float x) {
	int i = int(floor(x)); float f = x - float(i), g = 1.0 - f;
	vec4 v = vec4(of(a, b, i - 1), of(a, b, i), of(a, b, i + 1), of(a, b, i + 2));
	vec4 w = vec4(g * g * g, 4.0 - 6.0 * f * f + 3.0 * f * f * f, 4.0 - 6.0 * g * g + 3.0 * g * g * g, f * f * f) / 6.0;
	vec4 d = vec4(-g * g, -4.0 * f + 3.0 * f * f, 4.0 * g - 3.0 * g * g, f * f) * 0.5;
	return vec2(dot(v, w), dot(v, d));
}
