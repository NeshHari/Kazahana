#version 440
// The picture of one's own behind what is written: as it is, but where the time and the field are it
// is held so dark, or by day so light, that the ink can be read on every dot of it. A dark picture is
// not touched at all under light writing.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float day;
	float limit;  // the most light under it by night, the least by day
	float soft;   // how far the edge of a room runs out
	vec2 area;
	vec4 one;     // the rooms: x, y, width, height
	vec4 two;
	vec4 three;
	vec4 paper;   // what a picture that is too dark by day goes towards
};
layout(binding = 1) uniform sampler2D source;
float inside(vec2 p, vec4 r) { vec2 d = max(max(r.xy - p, p - r.xy - r.zw), 0.0); float t = clamp(length(d) / soft, 0.0, 1.0); return 1.0 - t * t * t * (t * (t * 6.0 - 15.0) + 10.0); }
vec3 linear(vec3 c) { return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c)); }
vec3 seen(vec3 c) { return mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c)); }
void main() {
	vec2 p = qt_TexCoord0 * area;
	// Together, and not each with an edge of its own.
	float m = 1.0 - (1.0 - inside(p, one)) * (1.0 - inside(p, two)) * (1.0 - inside(p, three));
	if (m <= 0.0) { fragColor = vec4(0.0); return; }
	vec3 c = linear(texture(source, qt_TexCoord0).rgb), held;
	float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
	if (day > 0.5) {
		vec3 light = linear(paper.rgb); float top = dot(light, vec3(0.2126, 0.7152, 0.0722)), goal = limit + (top - limit) * 0.35 * l / max(top, 0.01);
		held = l >= goal ? c : mix(c, light, clamp((goal - l) / max(top - l, 0.001), 0.0, 1.0));
	} else {
		// Bends before it reaches it, so that something of the picture stays in what is bright.
		float goal = l < limit * 0.5 ? l : limit * (1.0 - 0.5 * exp(-(l - limit * 0.5) / (limit * 0.9)));
		held = c * goal / max(l, 0.001);
	}
	fragColor = vec4(seen(clamp(held, 0.0, 1.0)), 1.0) * m * qt_Opacity;
}
