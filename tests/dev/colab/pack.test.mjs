// values.mjs has values for every shader, and all that each one needs: otherwise pack stops.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

test("the shaders and their values can be packed for the notebook", () => {
	const folder = mkdtempSync(join(tmpdir(), "pack-"));
	try {
		const r = spawnSync(
			"python3", [fileURLToPath(new URL("pack", import.meta.url)), join(folder, "shaders.zip")], { encoding: "utf8" }
		);
		assert.equal(r.status, 0, r.stderr || String(r.error));
	} finally { rmSync(folder, { recursive: true }); }
});
