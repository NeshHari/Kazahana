#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float time;
	float reach;
	// 1 adds up every ring, 0 asks which waves have just arrived.
	float exact;
	float gravity;
	float tension;
	float viscosity;
	float sharpness;
	float kmin;
	float kmax;
	float calm;
	float caustic;
};

// The slope of the water at each distance from a drop, once, in one row: from
// left to right 0 to reach. Every pixel of the surface then only looks it up.
const int WAVES = 128;
const float PI = 3.14159265;

float j1(float x) {
	float ax = abs(x);
	if (ax < 8.0) {
		float y = x * x;
		float a = x * (72362614232.0 + y * (-7895059235.0 + y * (242396853.1 + y * (-2972611.439 + y * (15704.48260 + y * -30.16036606)))));
		float b = 144725228442.0 + y * (2300535178.0 + y * (18583304.74 + y * (99447.43394 + y * (376.9991397 + y))));
		return a / b;
	}
	float z = 8.0 / ax, y = z * z, xx = ax - 2.356194491;
	float p = 1.0 + y * (0.183105e-2 + y * (-0.3516396496e-4 + y * (0.2457520174e-5 + y * -0.240337019e-6)));
	float q = 0.04687499995 + y * (-0.2002690873e-3 + y * (0.8449199096e-5 + y * (-0.88228987e-6 + y * 0.105787412e-6)));
	return sqrt(0.636619772 / ax) * (cos(xx) * p - z * sin(xx) * q) * sign(x);
}
float omega(float k) { return sqrt(gravity * k + tension * k * k * k); }

// The landing as a sum of rings, each at its own speed, the finest fading first.
float sum(float r) {
	float dk = (kmax - kmin) / float(WAVES), s = 0.0;
	for (int i = 0; i < WAVES; i++) {
		float k = kmin + (float(i) + 0.5) * dk;
		float a = exp(-k * k * sharpness * sharpness) * k / 40.0;
		s -= k * k * a * j1(k * r) * cos(omega(k) * time) * exp(-2.0 * viscosity * k * k * time);
	}
	return s * dk;
}

// As rippleSlope() in water.mjs.
float speed(float k) { return (gravity + 3.0 * tension * k * k) / (2.0 * omega(k)); }
float change(float k) {
	float w = omega(k), c = gravity + 3.0 * tension * k * k;
	return 3.0 * tension * k / w - c * c / (4.0 * w * w * w);
}
float keep(float k, float kind) { return kind < 0.0 ? clamp(k, 1e-3, calm * 0.999) : max(k, calm * 1.001); }
float waveAt(float v, float kind) {
	float k = keep(kind < 0.0 ? gravity / (4.0 * v * v) : 4.0 * v * v / (9.0 * tension), kind);
	for (int i = 0; i < 5; i++) k = keep(k - (speed(k) - v) / change(k), kind);
	return k;
}
float arrived(float r) {
	float v = r / time;
	if (v <= speed(calm)) return 0.0;
	float s = 0.0;
	for (int i = 0; i < 2; i++) {
		float kind = i == 0 ? -1.0 : 1.0;
		float k = waveAt(v, kind);
		if (k < kmin || k > kmax) continue;
		float c = change(k), a = exp(-k * k * sharpness * sharpness) * k / 40.0;
		float amp = a * k * inversesqrt(k * r * time * max(abs(c), caustic)) * exp(-2.0 * viscosity * k * k * time);
		s -= k * amp * sin(k * r - omega(k) * time - sign(c) * PI / 4.0);
	}
	// The middle is calm, and has no edge.
	return s * smoothstep(1.0, 1.3, v / speed(calm));
}

void main() {
	float r = max(qt_TexCoord0.x * reach, 1e-4);
	fragColor = vec4(exact > 0.5 ? sum(r) : arrived(r), 0.0, 0.0, 1.0);
}
