#version 440
// The way through the disc of the wallpaper: what is around it, with a hole that opens from its middle.
// At 0 it is the picture itself, dot for dot; at 1 there is nothing of it left. The disc
// goes over into light first, and only then does the edge travel, and it grows softer.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float way;    // 0 to 1
	float disc;   // the sun's radius
	float far;    // from its middle to the farthest corner
	vec2 area;
	vec2 sun;
	vec4 glow;
};
layout(binding = 1) uniform sampler2D source;
void main() {
	vec4 c = texture(source, qt_TexCoord0);
	float d = distance(qt_TexCoord0 * area, sun);
	float soft = mix(disc * 0.8, far * 0.11, smoothstep(0.0, 0.6, way));
	float edge = mix(-disc * 0.8, far * 1.13, pow(way, 0.8));
	float there = smoothstep(edge - soft, edge + soft, d);
	// Light runs along the edge. It has no cover of its own, so it only makes brighter.
	float l = (d - edge) / (soft * 0.75);
	float light = exp(-l * l) * smoothstep(0.0, 0.10, way) * (1.0 - way) * (1.0 - way) * 0.55;
	fragColor = (c * there + vec4(glow.rgb * light, 0.0)) * qt_Opacity;
}
