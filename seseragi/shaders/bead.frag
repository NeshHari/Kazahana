#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	vec4 ink;
	vec2 area;
	float strain;
	float lead;
};

void main() {
	vec2 p = qt_TexCoord0 * area - 0.5 * area;
	float R = area.y * 0.5 - 1.0;
	float e = smoothstep(0.0, 1.0, strain);
	// Water that is drawn out: most of it goes ahead, what follows is a tail, and
	// between them it thins without ever becoming a thread.
	vec2 ends = R * (1.0 - e * (0.23 + vec2(0.21, -0.21) * lead));
	float neck = R * (1.0 - 0.56 * e);
	float left = 1.0 - area.x * 0.5 + ends.x;
	float span = max(0.01, area.x - 2.0 - ends.x - ends.y);
	float u = clamp((p.x - left) / span, 0.0, 1.0);
	// Hermite shoulders meet the spherical caps and the waist with zero slope.
	float waist = 0.5 - 0.22 * lead;
	float radius = mix(neck, ends.x, smoothstep(0.0, waist, waist-u))
	             + (ends.y - neck) * smoothstep(waist, 1.0, u);
	float dx = p.x - left - u * span;
	float dist = length(vec2(dx,p.y)) - radius;
	float aa = max(0.001, fwidth(dist));
	float alpha = 1.0 - smoothstep(-0.5*aa, 0.5*aa, dist);
	// Orthographic front intersection and the normal of the surface of revolution.
	float z = sqrt(max(0.0, radius*radius - p.y*p.y - dx*dx));
	float slope = dFdx(radius) / max(0.001, dFdx(p.x));
	vec3 n = normalize(vec3(dx - radius*slope, p.y, max(0.01,z)));
	float shine = pow(max(0.0, dot(n,normalize(vec3(-0.32,-0.6,1.0)))), 22.0);
	vec3 color = mix(ink.rgb * (1.0 - 0.14*max(n.y,0.0)), vec3(ink.a), shine*(0.13+0.29*e));
	fragColor = vec4(color,ink.a) * (alpha * qt_Opacity);
}
