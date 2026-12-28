#version 440
// The droplets of a skin that tore: sixteen small balls, drawn out along their way, each with
// the colour of the world it was torn from. foamDrop in water.mjs says where they are.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float pixel;
	float has;
	// The box all of them are in, in radii of the bubble from its middle.
	vec4 box;
	vec4 view;
	// Four of them, that fly side by side: a column is x, y and the speed, in radii of the
	// bubble. How large they are, and which the first of them is.
	mat4 four;
	vec4 size;
	float first;
};
layout(binding = 1) uniform sampler2D source;
vec4 over(vec4 top, vec4 under) { return top + under * (1.0 - top.a); }
void drop(inout vec4 all, vec2 p, vec4 d, float r, float turn) {
	if (r <= 0.0) return;
	vec2 q = p - d.xy;
	if (dot(q, q) > r * r * 9.0) return;
	float speed = length(d.zw), much = 1.0 + min(1.1, speed * 0.32);
	vec2 a = speed > 1e-3 ? d.zw / speed : vec2(1.0, 0.0);
	q = vec2(dot(q, a) / much, dot(q, vec2(-a.y, a.x)) * sqrt(much)) / r;
	// Thinner behind.
	q.y *= 1.0 + 0.35 * smoothstep(0.3, -1.0, q.x) * (much - 1.0);
	float l = length(q), body = clamp((1.0 - l) * r / pixel + 0.5, 0.0, 1.0);
	if (body <= 0.0) return;
	float z = sqrt(max(0.0, 1.0 - min(l * l, 1.0)));
	vec2 n = a * q.x + vec2(-a.y, a.x) * q.y;
	vec3 ink = has > 0.5 ? texture(source, (vec2(cos(turn), sin(turn)) * 0.6 - n * 0.2) * view.zw + view.xy).rgb : vec3(0.8);
	vec3 seen = ink * (0.65 + 0.5 * dot(vec3(n, z), vec3(0.3, 0.6, 0.4))) + 0.35 * (1.0 - z);
	seen += smoothstep(0.42, 0.18, length(n - vec2(-0.34, -0.42)));
	all = over(vec4(min(seen, 1.0), 1.0) * body * 0.94, all);
}
void fine(inout vec4 all, vec2 p, vec4 d, float r, float k) {
	vec2 side = vec2(-d.w, d.z) * 0.035 * sin(k * 2.4);
	drop(all, p, vec4(d.xy - d.zw * 0.09 + side, d.zw * 0.8), r * 0.45, k * 0.39 + 0.2);
	drop(all, p, vec4(d.xy - d.zw * 0.16 - side, d.zw * 0.6), r * 0.30, k * 0.39 + 0.3);
}
// One of them and the two finer ones it drags along, if they are anywhere near.
void flight(inout vec4 all, vec2 p, vec4 d, float r, float k) {
	vec2 q = p - d.xy + d.zw * 0.08;
	float far = length(d.zw) * 0.125 + r * 3.0;
	if (r <= 0.0 || dot(q, q) > far * far) return;
	fine(all, p, d, r, k);
	drop(all, p, d, r, k * 0.39);
}
void main() {
	vec2 p = mix(box.xy, box.zw, qt_TexCoord0);
	vec4 all = vec4(0.0);
	for (int i = 0; i < 4; i++) flight(all, p, four[i], size[i], first + float(i));
	fragColor = all * qt_Opacity;
}
