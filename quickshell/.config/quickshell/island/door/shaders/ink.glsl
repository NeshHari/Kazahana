// What the door's shaders share: noise, and the edges of things.
float sq(float v) { return v * v; }
float hash11(float p) { p = fract(p * 0.1031); p *= p + 33.33; p *= p + p; return fract(p); }
float hash12(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}
float noise1(float x) { float i = floor(x), f = x - i; return mix(hash11(i), hash11(i + 1.0), f * f * (3.0 - 2.0 * f)); }
float noise2(vec2 p) {
	vec2 i = floor(p), f = p - i, u = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash12(i), hash12(i + vec2(1, 0)), u.x), mix(hash12(i + vec2(0, 1)), hash12(i + vec2(1, 1)), u.x), u.y);
}
vec2 turned(vec2 p, float a) { float c = cos(a), s = sin(a); return vec2(c * p.x + s * p.y, c * p.y - s * p.x); }
// Lays a colour over what is there. Everything is premultiplied.
void lay(inout vec4 on, vec3 colour, float cover) { cover = clamp(cover, 0.0, 1.0); on = on * (1.0 - cover) + vec4(colour * cover, cover); }
float ellipse(vec2 p, vec2 r) { vec2 q = p / r; float k = length(q); return k < 1e-4 ? -min(r.x, r.y) : k * (k - 1.0) / length(q / r); }
float segment(vec2 p, vec2 a, vec2 b) { vec2 d = b - a; return length(p - a - d * clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0)); }
vec2 cubic(vec2 a, vec2 b, vec2 c, vec2 d, float t) { float u = 1.0 - t; return u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d; }
vec2 square(vec2 a, vec2 b, vec2 c, float t) { float u = 1.0 - t; return u * u * a + 2.0 * u * t * b + t * t * c; }
