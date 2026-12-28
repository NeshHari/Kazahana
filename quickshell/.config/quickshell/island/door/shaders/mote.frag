#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float light;
	float lit;
	float turn;
	float aa;        // of a pixel, in shares of its own size
	vec4 tone;
	vec4 core;
};

// The firefly and the petal of seseragi/shaders/susuki.frag, each by itself.
void main() {
	vec2 p = (qt_TexCoord0 * 2.0 - 1.0) * (light > 0.5 ? 2.3 : 10.2);
	if (light < 0.5) {
		float d = length(p), win = 1.0 - smoothstep(1.5, 10.2, d), n = d / 3.4;
		float halo = exp(-n * n) * win * lit * 0.50, heart = (1.0 - smoothstep(0.12, 1.12, d)) * lit;
		// A light adds itself to what is behind it; its heart covers it.
		fragColor = vec4(tone.rgb * halo * (1.0 - heart) + core.rgb * heart, heart) * qt_Opacity;
		return;
	}
	float ang = -0.55 + 0.75 * turn, ca = cos(ang), sa = sin(ang);
	float rx = (p.x * ca + p.y * sa) / 1.55, ry = (-p.x * sa + p.y * ca) / 0.74;
	float taper = mix(0.76, 1.08, smoothstep(-0.85, 0.55, rx)), nx = (rx - 0.92) / 0.32, ny = ry / 0.34;
	float d = length(vec2(rx, ry / taper)) + 0.24 * exp(-nx * nx - ny * ny), a = aa / 0.74;
	float cover = (1.0 - smoothstep(max(0.0, 0.72 - a), 1.06 + a, d)) * lit * 0.92;
	fragColor = vec4(mix(tone.rgb, core.rgb, smoothstep(-0.6, 0.8, rx) * 0.48) * cover, cover) * qt_Opacity;
}
