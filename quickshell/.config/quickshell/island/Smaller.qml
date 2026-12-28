pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Makes smaller copies of images and videos, through `watari smaller`.
Singleton {
	id: root
	property string message: ""
	property string output: ""
	readonly property bool busy: job.running
	readonly property var formats: ["webp","jpeg","png","avif"]
	readonly property var sizes: [0,1280,1920,2560,3840,640]
	property int formatIndex: 0
	property int sizeIndex: 0
	readonly property string format: formats[formatIndex]
	readonly property int fit: sizes[sizeIndex]
	function accepts(name) { return /\.(png|jpe?g|webp|mp4|m4v|mov)$/i.test(name); }
	function video(name) { return /\.(mp4|m4v|mov)$/i.test(name); }
	function rotateFormat() { if (!busy) formatIndex=(formatIndex+1)%formats.length; }
	function rotateSize() { if (!busy) sizeIndex=(sizeIndex+1)%sizes.length; }
	function make(paths) {
		if (busy) return;
		output = "";
		if (!paths.length || paths.length>32 || paths.some(p=>!accepts(p))) {
			message = "Choose up to 32 PNG, JPEG, WebP, MOV or MP4 files";
			return;
		}
		message = paths.length>1 ? "Making "+paths.length+" copies…" : "Making a smaller copy…";
		job.command = ["watari","smaller","--batch","--as",format,...(fit ? ["--fit",String(fit)] : []),...paths];
		job.running = true;
	}
	Process {
		id: job
		stdout: StdioCollector { id: report; waitForEnd: true }
		onExited: code => {
			if (code !== 0) { root.message = "No copy could be made. The files are as they were."; return; }
			const items=JSON.parse(report.text).items;
			const saved=items.filter(i=>i.path), errors=items.filter(i=>i.error).length;
			root.output=saved[0]?.path ?? "";
			if (items.length>1) {
				const sum=of=>saved.reduce((all,i)=>all+i[of],0), less=Math.round(100*(1-sum("after")/sum("before")));
				root.message=saved.length===items.length && less>0 ? saved.length+" smaller copies   ·   "+less+"% smaller together"
					: saved.length+" saved   ·   "+(items.length-errors-saved.length)+" unchanged   ·   "+errors+" failed";
				return;
			}
			const r=items[0];
			if (r.error) { root.message="This one could not be made smaller"; return; }
			const diff=Math.round(100*(1-r.after/r.before));
			root.message = !r.path ? "Already compact. No copy saved." :
				(diff>0 ? diff+"% smaller" : diff<0 ? -diff+"% larger" : "Copy saved")+"   ·   "+r.path.split("/").pop();
		}
	}
}
