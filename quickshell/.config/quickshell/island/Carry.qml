pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import qs.seseragi
import "seseragi/water.mjs" as Motion

// The window being dragged on xmonad: where it is, where it will land, and its picture.
// In logical coordinates across all screens. Captured once per drag and shared by them.
Singleton {
	id: root
	property string token: ""
	property bool held: false
	property real released: 0
	property rect source
	property rect target
	property point pointer
	property string image: ""
	// The speed of the pointer at release, in pixels a second.
	property point thrown
	property var handX: Motion.hand()
	property var handY: Motion.hand()
	property real bearing: 0
	property point cue
	readonly property bool flashing: flash.running
	// The window that is dragged, and whether it has gone from the place it was lifted from.
	property string lifted: ""
	readonly property bool moved: {
		const w = Desk.windows.find(w => w.id === lifted);
		return !w || w.x !== source.x || w.y !== source.y || w.w !== source.width || w.h !== source.height;
	}

	Watched {
		path: Desk.kind === "xmonad" ? Desk.runtime + "/xmonad/_CARRY" : ""
		onLoaded: {
			const line = text().trim(), at = line.lastIndexOf(" @");
			if (at < 0) return;
			const words = line.slice(0, at).split(" ");
			if (words[0] === "carry" && Date.now() - Number(line.slice(at+2)) < 1000) root.move(words);
			else if (words[0] === "land" || words[0] === "return-tile") root.finish(words[1] ?? "", words[0] === "return-tile");
		}
	}

	// Seconds, scaled by the animation speed.
	function moment(): real { return Date.now() / 1000 * Water.speed; }
	function angle(dx, dy) { return Math.atan2(dy, dx) * 180 / Math.PI; }
	function move(words) {
		const fresh = token !== words[1];
		if (!fresh && !held) return;
		const numbers = words.slice(2).map(Number);
		const [x,y,sx,sy,sw,sh,tx,ty,tw,th] = numbers;
		if (numbers.length !== 10 || !numbers.every(Number.isFinite) || sw <= 0 || sh <= 0) return;
		if (fresh) {
			flash.stop();
			clear.stop();
			image = "";
			token = words[1];
			source = Qt.rect(sx,sy,sw,sh);
			lifted = Desk.windows.find(w => w.x === sx && w.y === sy && w.w === sw && w.h === sh && !w.float)?.id ?? "";
			handX = Motion.hand(); handY = Motion.hand();
		}
		const dx = x - (fresh ? sx + sw/2 : pointer.x), dy = y - (fresh ? sy + sh/2 : pointer.y);
		if (Math.hypot(dx,dy) > 3) bearing = angle(dx,dy);
		pointer = Qt.point(x,y);
		target = Qt.rect(tx,ty,tw,th);
		const now = moment();
		Motion.touched(handX, x, now); Motion.touched(handY, y, now);
		if (!fresh) return;
		// Grabbed again while the bubble still flows out over the window: a new capture would
		// show the bubble, so the last picture is used again.
		again = !!kept && ["x", "y", "width", "height"].every(k => kept.at[k] === source[k]) && Date.now() - released < clear.interval;
		held = true;
		if (again) image = kept.image;
		else take();
	}
	// The picture that landed last, and where: { image, at }.
	property var kept: null
	property bool again: false
	// Created per capture and destroyed after, so that no pixel data is kept between drags.
	property var capture: null
	function take() {
		if (capture) return;
		const r = source;
		const geometry = r.x + "," + r.y + " " + r.width + "x" + r.height;
		capture = reader.createObject(root, {
			request: token,
			command: ["bash","-o","pipefail","-c",
				'grim -s "$1" -g "$2" -l 1 - | base64 -w0', "grab",
				String(Math.min(1, 640 / Math.max(r.width,r.height))), geometry]
		});
		capture.running = true;
	}
	Component {
		id: reader
		Process {
			required property string request
			stdout: StdioCollector { id: pixels; waitForEnd: true }
			onExited: code => {
				root.capture = null;
				if (root.held) {
					if (request !== root.token) root.take();
					else if (!code && pixels.text) root.image = "data:image/png;base64," + pixels.text;
					else console.warn("Could not capture the dragged tile");
				}
				destroy();
			}
		}
	}
	function finish(id, cancel) {
		if (!held || (!cancel && token !== id)) return;
		if (cancel) target = source;
		const now = moment(), vx = Motion.handSpeed(handX, now), vy = Motion.handSpeed(handY, now);
		// A fast flick is capped, so that the bubble still moves like something thick.
		const most = 4500, less = Math.min(1, most / Math.max(1, Math.hypot(vx, vy)));
		thrown = Qt.point(vx * less, vy * less);
		// A copy: `target` itself, put in here, would follow every later change of it and always be the place in question.
		kept = image ? { image: image, at: Qt.rect(target.x, target.y, target.width, target.height) } : null;
		released = Date.now();
		held = false;
		clear.restart();
	}
	// The bubble covers the place it lands on: xmonad may swap the windows now.
	function covered() { if (Desk.kind === "xmonad") Desk.send("_CARRY_COVERED " + token); }
	// Long enough for the bubble to land and flow out.
	Timer { id: clear; interval: 1100 / Math.max(0.05, Water.speed); onTriggered: { root.image = ""; root.token = ""; root.kept = null; } }

	// A keyboard swap keeps the same focused window and takes another
	// window's place. Resizes and changes of focus alone stay quiet.
	function changed(old, next, windows) {
		// The swap made by a landing does not count, which is what the 500 ms are for.
		if (held || Date.now() - released < 500 || !old || !next || next.id !== old.id || old.ws !== next.ws || !next.w || !old.w) return;
		const x = next.x + next.w/2, y = next.y + next.h/2;
		const dx = x - old.x - old.w/2, dy = y - old.y - old.h/2;
		if (Math.hypot(dx,dy) < 60 || !windows.some(w => w.ws === old.ws && w.id !== old.id &&
			x >= w.x && x < w.x+w.w && y >= w.y && y < w.y+w.h)) return;
		bearing = angle(dx,dy);
		const length = Math.hypot(dx,dy);
		clear.stop(); image = ""; token = "";
		cue = Qt.point(x + dx/length*Math.min(96,next.w/4), y + dy/length*Math.min(96,next.h/4));
		flash.restart();
	}
	Timer { id: flash; interval: 440 }
}
