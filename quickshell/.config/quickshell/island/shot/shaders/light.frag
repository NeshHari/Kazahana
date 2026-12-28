#version 440
#extension GL_GOOGLE_include_directive : enable
// Everything but the chosen part steps back, and the part has a light round it. Its shape is
// that of what is poured, so it runs from one window to the next like the light of a button.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float headX; float headY; float headW; float headH; float headR;
	float tailX; float tailY; float tailW; float tailH; float tailR;
	float thread; float reach; float wideX; float wideY;
	// How dark it is outside and inside, how far the part is lifted, and its light.
	float dim; float within; float lift; float ring; float glow;
	vec2 area;
	vec4 color;
};
#include "../../../../../../seseragi/shaders/honey.glsl"

float grain(vec2 p) { return (fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0; }
float fall(float d, float far) { float x = clamp(1.0 - d / far, 0.0, 1.0); return x * x * (3.0 - 2.0 * x) * x; }

void main() {
	vec2 p = qt_TexCoord0 * area;
	float d = honey(p, 0.0), dots = dot_(p);
	float outside = clamp(0.5 + d / dots, 0.0, 1.0);
	float shade = mix(within, dim, outside);
	if (lift > 0.0 && outside > 0.0) shade += (1.0 - shade) * lift * 0.5 * outside * fall(max(0.0, honey(p - vec2(0.0, 12.0), 20.0)), 54.0);
	float lit = glow * outside * fall(max(0.0, d), 26.0);
	if (lit > 0.003) lit = clamp(lit + grain(gl_FragCoord.xy), 0.0, 1.0);
	vec4 all = vec4(0.0, 0.0, 0.0, shade);
	all = vec4(color.rgb, 1.0) * lit + all * (1.0 - lit);
	float line = ring * outside * clamp(0.5 + (2.0 - d) / dots, 0.0, 1.0);
	fragColor = (vec4(color.rgb, 1.0) * line + all * (1.0 - line)) * qt_Opacity;
}
