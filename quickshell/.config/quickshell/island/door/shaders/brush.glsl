layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float dpr;
	float seed;
	float drawn;     // how much of the stroke is there, from its root, 0 to 1
	float unit;      // pixels to one of the logo's units
	float rough;     // how far it strays from the curve, in pixels: place.mjs, astray
	float lit;       // how much of the light lies on its edge
	vec2 a;          // the curve it follows
	vec2 b;
	vec2 c;
	vec2 d;
	vec2 base;       // where its root has gone to
	vec2 bend;       // how far its tip has gone besides; the root holds
	vec2 thick;      // how thick at its root and at its tip
	vec2 sun;
	vec4 ink;
	vec4 wash;       // the same ink with more water in it
	vec4 glow;
};
