#version 440
// The ground a picture is laid on: four colours that run into each other like oil, with a grain
// too fine to see that keeps it from standing in bands.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	vec4 a; vec4 b; vec4 c; vec4 d;
	vec2 box;
};
void main() {
	vec2 p = qt_TexCoord0;
	p += 0.07 * vec2(sin(p.y * 5.1 + 0.6), sin(p.x * 4.3 + 1.9));
	float x = smoothstep(0.0, 1.0, p.x), y = smoothstep(0.0, 1.0, p.y);
	vec3 o = mix(mix(a.rgb, b.rgb, x), mix(c.rgb, d.rgb, x), y);
	float grain = fract(sin(dot(floor(qt_TexCoord0 * box), vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
	fragColor = vec4(o + grain / 160.0, 1.0) * qt_Opacity;
}
