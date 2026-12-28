#version 440
// A picture that runs into the island. The end near the island is there first and thin, the
// other comes after it, thick and slow; in between the picture is drawn out and goes along.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	// Along the way: where the front end and the rear end are. Across it: the middle and
	// half the width of each. All as seen along the way, in units.
	float front; float rear;
	float frontMid; float rearMid;
	float frontHalf; float rearHalf;
	float corner;
	// 1: the way goes sideways, to an island on the left.
	float sideways;
	float ink;
	vec2 area;
	vec4 color;
};
layout(binding = 1) uniform sampler2D picture;

void main() {
	vec2 p = qt_TexCoord0 * area;
	float dots = max(length(vec2(dFdx(p.x), dFdy(p.x))), 1e-4);
	if (sideways > 0.5) p = p.yx;
	// Up to the front is before 0, from the rear on after 1.
	float v = (p.y - front) / max(rear - front, 0.01), at = clamp(v, 0.0, 1.0);
	float k = at * at * (3.0 - 2.0 * at);
	float mid = mix(frontMid, rearMid, k), half_ = max(mix(frontHalf, rearHalf, k), 0.01);
	// How much it leans there, so that its sides are as even as its ends.
	float bend = 6.0 * at * (1.0 - at) / max(rear - front, 0.01);
	float lean = length(vec2(1.0, bend * (abs(rearMid - frontMid) + abs(rearHalf - frontHalf))));
	float side = (half_ - abs(p.x - mid)) / lean, end = min(p.y - front, rear - p.y);
	float r = min(corner, min(half_, (rear - front) * 0.5));
	vec2 q = max(vec2(r) - vec2(side, end), 0.0);
	float d = length(q) - r + min(max(r - side, r - end), 0.0);
	float body = clamp(0.5 - d / dots, 0.0, 1.0);
	vec2 place = vec2((p.x - mid) / (2.0 * half_) + 0.5, at);
	vec4 seen = texture(picture, clamp(sideways > 0.5 ? place.yx : place, 0.0, 1.0));
	// It takes on the colour of the island, first where it is nearest.
	float dye = clamp(ink * (1.6 - at), 0.0, 1.0);
	vec4 all = vec4(mix(seen.rgb, color.rgb, dye), 1.0) * body;
	float far = clamp(1.0 - max(d, 0.0) / 22.0, 0.0, 1.0);
	all += vec4(0.0, 0.0, 0.0, 0.34 * far * far * far) * (1.0 - all.a);
	fragColor = all * qt_Opacity;
}
