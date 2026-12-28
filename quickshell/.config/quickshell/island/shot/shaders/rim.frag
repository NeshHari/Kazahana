#version 440
// The colours round a hidden part, carried into it: each dot is a mean of the four sides, the
// nearer the more. In `source` every hidden part is a hole, and what is not there does not count,
// so nothing from inside this one or another one gets in.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	vec2 sheet;
	vec4 box;
	vec4 none;
};
layout(binding = 1) uniform sampler2D source;

// A patch beside one side: along it and away from it.
vec4 patch_(vec2 at, vec2 along, vec2 away) {
	vec4 sum = vec4(0.0);
	for (int i = -3; i <= 3; i++) for (int k = 0; k < 4; k++) sum += texture(source, (at + along * float(i) + away * (3.0 + 5.0 * float(k))) / sheet);
	return sum / 28.0;
}
void main() {
	vec2 p = box.xy + qt_TexCoord0 * box.zw;
	vec2 step_ = max(vec2(3.0), box.zw / 14.0);
	float l = qt_TexCoord0.x * box.z, r = box.z - l, t = qt_TexCoord0.y * box.w, b = box.w - t;
	vec4 sum = patch_(vec2(box.x, p.y), vec2(0.0, step_.y), vec2(-1.0, 0.0)) / (l + 6.0)
		+ patch_(vec2(box.x + box.z, p.y), vec2(0.0, step_.y), vec2(1.0, 0.0)) / (r + 6.0)
		+ patch_(vec2(p.x, box.y), vec2(step_.x, 0.0), vec2(0.0, -1.0)) / (t + 6.0)
		+ patch_(vec2(p.x, box.y + box.w), vec2(step_.x, 0.0), vec2(0.0, 1.0)) / (b + 6.0);
	fragColor = sum.a > 0.0001 ? vec4(sum.rgb / sum.a, 1.0) : vec4(none.rgb, 1.0);
}
