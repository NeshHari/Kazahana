// The distance to a rounded box, as in pool.frag: negative inside.
float box(vec2 p, vec4 r, float radius) {
	vec2 h = r.zw * 0.5;
	float k = min(radius, min(h.x, h.y));
	vec2 q = abs(p - r.xy - h) - h + k;
	return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - k;
}
// Two run together where they are nearer than k.
float join(float x, float y, float k) {
	float h = max(k - abs(x - y), 0.0) / max(k, 0.001);
	return min(x, y) - h * h * h * k / 6.0;
}
// Breaks up the steps of a faint gradient, by less than one of them.
float grain(vec2 p) { return (fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0; }
