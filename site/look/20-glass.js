// Draws with the desktop's own shaders (site/shaders.py makes them fit for a browser).

/** Fetches a shader: each is a file of its own. */
const shader = name => load(`shaders/${name}.js`);

// How much this computer can draw. If frames come late while something is drawn, there are fewer
// dots from then on, for as long as the visit lasts. It never goes up again by trying: that would
// be seen as flicker. If fewer dots do not help, something else is slow, and they come back.
const power = {
	share: 1, dots: 0, times: [], tried: null, sure: false, cost: 0, known: false,
	LATE: 0.022, LEAST: 0.3, STILL: 0.1,   // seconds a frame may take, the smallest share, seconds for a picture at rest
	begin() { try { Object.assign(this, JSON.parse(sessionStorage.getItem("kazahana-power"))); } catch { /* learned anew */ } },
	keep() {
		try {
			sessionStorage.setItem(
				"kazahana-power", JSON.stringify({ share: this.share, sure: this.sure, cost: this.cost, known: this.known })
			);
		} catch { /* learned anew */ }
	},
	/** A frame has come, so many seconds after the one before. */
	frame(took) {
		const dots = this.dots; this.dots = 0;
		if (this.sure || !dots || !(took > 0) || took > 1) return;
		if (this.times.push(took) < 5) return;
		// The middle one of five: a single late frame says nothing about the drawing.
		const mid = this.times.sort((a, b) => a - b)[2], was = this.tried;
		this.times = [];
		if (mid <= this.LATE) { this.tried = null; return; }
		this.cost = mid / dots;
		if (was && mid > was.mid * 0.9) { this.share = was.share; this.cost = 0; this.sure = true; }
		else if (this.share > this.LEAST) {
			this.tried = { mid, share: this.share };
			this.share = Math.max(this.LEAST, this.share * clamp(Math.sqrt(0.014 / mid), 0.5, 0.85));
			// Those that are on their way were drawn before.
			this.times.length = 0; this.dots = 0;
		}
		this.keep();
	},
	/** How many of these dots a picture that stays may have, without keeping a weak card busy. */
	still(dots) { return this.cost ? Math.min(dots, this.STILL / this.cost) : dots; },
	/** Measures what a picture that was just drawn has cost, without waiting for it. */
	time(gl, dots) {
		const began = performance.now(), sign = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
		gl.flush();
		return new Promise(done => {
			const look = () => {
				if (gl.isContextLost()) { done(0); return; }
				if (gl.clientWaitSync(sign, 0, 0) === gl.TIMEOUT_EXPIRED) { setTimeout(look, 4); return; }
				gl.deleteSync(sign); done((performance.now() - began) / 1000 / dots);
			};
			setTimeout(look, 0);
		});
	},
	/** Nothing moves any more: what was drawn with fewer dots is drawn once more with all. */
	rest() {
		this.times = []; this.dots = 0;
		for (const canvas of coarse) if (canvas.isConnected) show(canvas, 1);
		coarse.clear();
	},
};
power.begin();

const CORNERS = `#version 300 es
layout(location = 0) in vec2 corner; uniform vec4 box; out vec2 qt_TexCoord0;
void main() { qt_TexCoord0 = corner; vec2 p = box.xy + corner * box.zw; gl_Position = vec4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0); }`;

class Glass {
	constructor(canvas, options) {
		this.canvas = canvas;
		this.gl = canvas.getContext("webgl2", { antialias: false, depth: false, powerPreference: "low-power", ...options });
		if (!this.gl) throw new Error("no WebGL 2");
		this.programs = {}; this.buffers = {}; this.lost = false; this.lacks = new Set();
		canvas.addEventListener("webglcontextlost", e => { e.preventDefault(); this.lost = true; });
		canvas.addEventListener("webglcontextrestored", () => { this.lost = false; this.programs = {}; this.buffers = {}; this.back?.(); });
	}
	/** Fetches it and begins to compile, so that it is there when it is needed. */
	prepare(name) {
		if (!SHADERS[name]) { shader(name).then(() => { if (!this.lost) this.prepare(name); }, () => {}); return null; }
		if (this.programs[name]) return this.programs[name];
		const gl = this.gl, from = SHADERS[name], id = gl.createProgram();
		for (const [kind, text] of [[gl.VERTEX_SHADER, from.v ?? CORNERS], [gl.FRAGMENT_SHADER, from.f]]) {
			const s = gl.createShader(kind);
			gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(id, s);
		}
		gl.linkProgram(id);
		return this.programs[name] = { id, at: null, kinds: from.u, mesh: !!from.v };
	}
	program(name) {
		const p = this.prepare(name), gl = this.gl;
		if (!p.at) {
			if (!gl.getProgramParameter(p.id, gl.LINK_STATUS))
				throw new Error(
					name + ": " + gl.getProgramInfoLog(p.id) + gl.getAttachedShaders(p.id).map(s => gl.getShaderInfoLog(s)).join("")
				);
			p.at = Object.fromEntries([...Object.keys(p.kinds), "box"].map(k => [k, gl.getUniformLocation(p.id, k)]));
		}
		return p;
	}
	size(w, h) {
		w = Math.max(1, Math.round(w)); h = Math.max(1, Math.round(h));
		if (this.canvas.width !== w || this.canvas.height !== h) { this.canvas.width = w; this.canvas.height = h; }
		this.gl.viewport(0, 0, w, h);
	}
	clear() { const gl = this.gl; gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT); }
	/** One quad, or a mesh of tiles. box: x, y, width and height in shares of the picture. */
	draw(name, box, values) {
		if (!SHADERS[name]) { this.lacks.add(name); return; }
		const gl = this.gl, p = this.program(name);
		let unit = 0;
		gl.useProgram(p.id);
		gl.uniform4f(p.at.box, ...box);
		for (const [k, kind] of Object.entries(p.kinds)) {
			const at = p.at[k];
			if (!at) continue;
			const v = values[k] ?? (k === "qt_Opacity" ? 1 : 0);
			switch (kind) {
			case "float": gl.uniform1f(at, v); break;
			case "vec2": v ? gl.uniform2f(at, v[0], v[1]) : gl.uniform2f(at, 0, 0); break;
			case "vec3": v ? gl.uniform3f(at, v[0], v[1], v[2]) : gl.uniform3f(at, 0, 0, 0); break;
			case "vec4": v ? gl.uniform4f(at, v[0], v[1], v[2], v[3]) : gl.uniform4f(at, 0, 0, 0, 0); break;
			case "mat4": gl.uniformMatrix4fv(at, false, v); break;
			case "sampler2D": gl.activeTexture(gl.TEXTURE0 + unit);
			gl.bindTexture(gl.TEXTURE_2D, v || this.plain());
			gl.uniform1i(at, unit++);
			break;
			}
		}
		const b = this.buffer(p.mesh ? "tiles" : "quad");
		gl.bindVertexArray(b.of);
		gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
		gl.drawArrays(gl.TRIANGLES, 0, b.count);
	}
	buffer(kind) {
		if (this.buffers[kind]) return this.buffers[kind];
		const gl = this.gl, [nx, ny] = kind === "tiles" ? [64, 40] : [1, 1], at = [];
		for (let y = 0; y < ny; y++) for (let x = 0; x < nx; x++) {
			const a = x / nx, b = y / ny, c = (x + 1) / nx, d = (y + 1) / ny;
			at.push(a, b, c, b, a, d, a, d, c, b, c, d);
		}
		const of = gl.createVertexArray(); gl.bindVertexArray(of);
		gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
		gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(at), gl.STATIC_DRAW);
		gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
		return this.buffers[kind] = { of, count: at.length / 2 };
	}
	picture(from) {
		const gl = this.gl, it = gl.createTexture();
		gl.bindTexture(gl.TEXTURE_2D, it);
		gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
		gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, from);
		gl.generateMipmap(gl.TEXTURE_2D);
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
		for (const way of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, way, gl.CLAMP_TO_EDGE);
		return it;
	}
	plain() {
		if (this.white && !this.lost) return this.white;
		const gl = this.gl;
		this.white = gl.createTexture();
		gl.bindTexture(gl.TEXTURE_2D, this.white);
		gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([255, 255, 255, 255]));
		return this.white;
	}
}

// All the small pieces are drawn on one hidden glass and copied out: a browser allows only a few
// of them on a page.
let bench;
function workbench() {
	if (bench === undefined) {
		// Without WebGL a piece shows the words it has for a browser without a script.
		try { bench = new Glass(document.createElement("canvas"), { alpha: true }); } catch { bench = null; root.classList.add("flat"); }
	}
	return bench;
}
/** Draws on a canvas of the page: how(draw, w, h, dots) with w and h in pixels of the screen, and
    at most so many dots to one of the page. Out of sight it waits, and is drawn when it comes. */
function paint(canvas, how, most = 2) {
	let it = painted.get(canvas);
	if (!it) { painted.set(canvas, it = { seen: true }); sight.observe(canvas); }
	it.how = how; it.most = most; it.waits = !it.seen;
	if (it.seen) show(canvas, clock.on ? power.share : 1);
}
const painted = new WeakMap(), coarse = new Set();
const sight = new IntersectionObserver(all => {
	for (const s of all) {
		const it = painted.get(s.target);
		it.seen = s.isIntersecting;
		if (it.seen && it.waits) { it.waits = false; show(s.target, 1); }
	}
}, { rootMargin: "80px" });
function show(canvas, share) {
	const { how, most } = painted.get(canvas), dots = Math.min(most, devicePixelRatio || 1) * share,
		w = Math.round(canvas.clientWidth * dots), h = Math.round(canvas.clientHeight * dots);
	if (!w || !h) return;
	const glass = workbench();
	if (!glass || glass.lost) return;
	if (share < 1) coarse.add(canvas);
	if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
	glass.size(Math.max(glass.canvas.width, w), Math.max(glass.canvas.height, h));
	const gl = glass.gl, H = glass.canvas.height;
	gl.viewport(0, H - h, w, h);
	gl.enable(gl.SCISSOR_TEST); gl.scissor(0, H - h, w, h);
	glass.clear();
	how((name, box, values) => glass.draw(name, box, values), w, h, dots);
	gl.disable(gl.SCISSOR_TEST);
	power.dots += w * h;
	if (glass.lacks.size) {
		const all = [...glass.lacks]; glass.lacks.clear();
		Promise.all(all.map(shader)).then(() => { if (canvas.isConnected) show(canvas, 1); }, () => {});
		return;
	}
	const on = canvas.getContext("2d");
	on.globalCompositeOperation = "copy";
	on.drawImage(glass.canvas, 0, 0, w, h, 0, 0, w, h);
}
