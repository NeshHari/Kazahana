#version 440
// A highlighter that lies under what is written. What is behind the letters is looked for round
// about: on light paper the colour darkens it, on a dark ground it lights it up, and the letters
// themselves, which are far from it, keep what they are.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	vec4 ink;
	vec2 box;
	vec4 part;
	vec2 sheet;
	float radius;
};
layout(binding = 1) uniform sampler2D source;

float lum(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }
void main() {
	vec2 q = abs((qt_TexCoord0 - 0.5) * box) - 0.5 * box + radius;
	float far = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
	float in_ = clamp(0.5 - far / max(fwidth(far), 0.0001), 0.0, 1.0);
	vec2 at = part.xy + qt_TexCoord0 * part.zw;
	vec3 c = texture(source, at).rgb;
	float ground = 0.0;
	for (int i = -4; i <= 4; i++) for (int k = -1; k <= 1; k++) ground += lum(texture(source, at + vec2(float(i) * 7.0, float(k) * 0.42 * box.y) / sheet).rgb);
	float dark = 1.0 - smoothstep(0.4, 0.56, ground / 27.0);
	vec3 paper = c * mix(vec3(1.0), ink.rgb, 0.62);
	vec3 night = c + ink.rgb * 0.42 * (1.0 - c);
	fragColor = vec4(mix(paper, night, dark), 1.0) * in_ * qt_Opacity;
}
