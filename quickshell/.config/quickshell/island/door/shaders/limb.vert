#version 440
// The logo's branch: a strip of small tiles laid along a curve, so only the branch itself is drawn.
layout(location = 0) in vec4 qt_Vertex;
layout(location = 1) in vec2 qt_MultiTexCoord0;
layout(location = 0) out vec2 at;       // along it and across it, in pixels
layout(location = 1) out vec2 size;     // half as thick as it is, and how long all of it is
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float dpr;
	float thick;
	vec2 a;          // the curve it follows
	vec2 b;
	vec2 c;
	vec2 d;
	vec4 bark;
};
void main() {
	float cap = thick * 0.6, whole = length(b - a) * 0.5 + length(c - b) * 0.25 + length(d - c) * 0.5;
	float along = mix(-cap, whole + cap, qt_MultiTexCoord0.x), t = clamp(along / whole, 0.0, 1.0), u = 1.0 - t;
	vec2 p = u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
	vec2 v = normalize(3.0 * u * u * (b - a) + 6.0 * u * t * (c - b) + 3.0 * t * t * (d - c) + vec2(1e-4, 0.0));
	float across = (qt_MultiTexCoord0.y * 2.0 - 1.0) * (thick * 0.5 + 2.0);
	at = vec2(along, across); size = vec2(thick * 0.5, whole);
	gl_Position = qt_Matrix * vec4(p + v * (along - t * whole) + vec2(-v.y, v.x) * across, 0.0, 1.0);
}
