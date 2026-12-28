#version 440
// The dark round the parts in the light. Two that come close run into one, as drops do.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	vec2 sheet;
	vec4 l0; vec4 l1; vec4 l2; vec4 l3; vec4 l4; vec4 l5; vec4 l6; vec4 l7;
	// 1 for an oval, 0 for a box, for each.
	vec4 oval0; vec4 oval1;
	vec4 shade;
	float dim;
};
float one(vec2 p, vec4 b, float oval) {
	if (b.z <= 0.0 || b.w <= 0.0) return 1e5;
	vec2 half_ = 0.5 * b.zw, m = p - b.xy - half_;
	if (oval > 0.5) { float k = length(m / half_), g = length(m / (half_ * half_)); return g > 0.0 ? k * (k - 1.0) / g : -min(half_.x, half_.y); }
	float r = min(10.0, min(half_.x, half_.y));
	vec2 q = abs(m) - half_ + r;
	return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
float both(float a, float b) { float k = 14.0, h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }
void main() {
	vec2 p = qt_TexCoord0 * sheet;
	float d = one(p, l0, oval0.x);
	d = both(d, one(p, l1, oval0.y)); d = both(d, one(p, l2, oval0.z)); d = both(d, one(p, l3, oval0.w));
	d = both(d, one(p, l4, oval1.x)); d = both(d, one(p, l5, oval1.y)); d = both(d, one(p, l6, oval1.z)); d = both(d, one(p, l7, oval1.w));
	fragColor = vec4(shade.rgb, 1.0) * dim * smoothstep(-0.8, 1.6, d) * qt_Opacity;
}
