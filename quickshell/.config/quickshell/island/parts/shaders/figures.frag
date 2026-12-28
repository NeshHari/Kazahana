#version 440
// The time, printed into the picture: flat figures in the place's ink. The place's light runs over
// them, a little brighter where it comes from, with a thin edge there; and they throw a soft, short
// shadow the other way, so that they are in the picture and not over it.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float size;      // how large the figures are, in pixels
	float strength;  // how much of the light is on them
	vec2 area;       // of this picture, in pixels
	vec2 from;       // which way the light is
	vec4 ink;
	vec4 keyLight;
	vec4 fillLight;
	vec4 rimLight;
	vec4 shadow;
};
layout(binding = 1) uniform sampler2D figures;
float at(vec2 p) { return texture(figures, p / area).a; }
void main() {
	vec2 p = qt_TexCoord0 * area, sun = normalize(from + vec2(1e-4, 0.0));
	float a = at(p);
	float soft = 0.0;
	for (int i = 0; i < 9; i++) soft += at(p + sun * size * 0.030 + vec2(i % 3 - 1, i / 3 - 1) * size * 0.014);
	vec4 col = vec4(shadow.rgb, 1.0) * shadow.a * 0.55 * soft / 9.0 * (1.0 - a);
	float along = 0.5 + dot(p / area - 0.5, sun);
	vec3 tone = ink.rgb * mix(vec3(1.0), mix(fillLight.rgb, keyLight.rgb, smoothstep(0.1, 0.9, along)), 0.16 * strength);
	float edge = 0.6 * (1.0 - at(p + sun * size * 0.012)) + 0.4 * (1.0 - at(p + sun * size * 0.024));
	tone = mix(tone, rimLight.rgb, 0.75 * strength * edge);
	fragColor = (col + vec4(tone, 1.0) * a) * qt_Opacity;
}
