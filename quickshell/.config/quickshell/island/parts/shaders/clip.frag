#version 440
// What lies in it, cut to round corners. The edge is worked out, not drawn: one dot of the
// screen soft, at every scale. Shown at its own size, each dot is taken as it is; between two
// it would be half of each. Where it is moved larger or smaller, it is smoothed.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float radius;
	vec2 box;
	float dots;
	float lean;
};
layout(binding = 1) uniform sampler2D source;

void main() {
	vec2 mid = (qt_TexCoord0 - 0.5) * box;
	vec2 q = abs(vec2(mid.x + lean * mid.y, mid.y)) - 0.5 * vec2(box.x - abs(lean) * box.y, box.y) + radius;
	float far = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
	float soft = max(length(vec2(dFdx(far), dFdy(far))), 0.0001);

	vec2 there = vec2(textureSize(source, 0));
	vec2 at = mid * dots + 0.5 * there;
	vec2 pace = vec2(length(vec2(dFdx(at.x), dFdy(at.x))), length(vec2(dFdx(at.y), dFdy(at.y))));
	// Where it lies just between two dots, all of it goes the same way, or rows would be lost.
	vec2 from = all(lessThan(abs(pace - 1.0), vec2(0.004))) ? (floor(at + 0.017) + 0.5) / there : qt_TexCoord0;
	fragColor = texture(source, from) * clamp(0.5 - far / soft, 0.0, 1.0) * qt_Opacity;
}
