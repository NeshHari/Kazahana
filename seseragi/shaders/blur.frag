#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	vec2 strideUV;
};
layout(binding = 1) uniform sampler2D picture;

// One axis of a normalized Gaussian. Clamp at the picture edge so a
// bright wallpaper never picks up a dark frame as the radius changes.
void main() {
	vec2 uv = qt_TexCoord0;
	vec4 sum = texture(picture, uv);
	float weight = 1.0;
	for (int i = 1; i <= 12; ++i) {
		float x = float(i);
		float w = exp(-x * x / 32.0);
		vec2 d = x * strideUV;
		sum += w * (texture(picture, clamp(uv + d, 0.0, 1.0))
		          + texture(picture, clamp(uv - d, 0.0, 1.0)));
		weight += 2.0 * w;
	}
	fragColor = sum * (qt_Opacity / weight);
}
