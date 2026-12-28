// Every link in the pages people read leads somewhere: the file is there, and so is the heading.
import test from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const pages = execFileSync("git", ["ls-files", "-co", "--exclude-standard", "*.md"], { cwd: root, encoding: "utf8" })
	.split("\n").filter(p => p && !p.startsWith("minato/vendor/") && existsSync(join(root, p)));
const bare = page => readFileSync(join(root, page), "utf8").replace(/^ *```[\s\S]*?^ *```/gm, "");
// GitHub's anchor for a heading: lower case, no punctuation, a dash for each space, and a number if the name repeats.
function headings(page) {
	const seen = new Map(), all = new Set();
	for (const [, line] of bare(page).matchAll(/^#{1,6} +(.+?) *#*$/gm)) {
		const id = line.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").toLowerCase().replace(/[^\p{L}\p{N}_\- ]/gu, "").replace(/ /g, "-"),
			n = seen.get(id) ?? 0;
		seen.set(id, n + 1); all.add(n ? `${id}-${n}` : id);
	}
	return all;
}

test("every link between the pages leads to a file and a heading that are there", () => {
	const lost = [];
	for (const page of pages) {
		const text = bare(page).replace(/`[^`\n]*`/g, "");
		for (const [, a, b] of text.matchAll(/\]\(([^)\s]+)\)|(?:src|srcset|href)="([^"]+)"/g)) {
			const link = a ?? b;
			if (/^[a-z]+:/.test(link)) continue;
			const [path, name] = link.split("#"), to = path ? normalize(join(dirname(page), decodeURI(path))) : page;
			if (!existsSync(join(root, to))) lost.push(`${page}: ${link}`);
			else if (name && to.endsWith(".md") && !headings(to).has(name)) lost.push(`${page}: ${link}, no such heading`);
		}
	}
	assert.deepEqual(lost, []);
});
