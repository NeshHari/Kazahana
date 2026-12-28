// watari/release: it makes the key, signs only what those who have the version before can take, and never shows another address.
import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const tool = fileURLToPath(new URL("../watari/release", import.meta.url));

function world(t) {
	const at = mkdtempSync(join(tmpdir(), "release-")), repo = join(at, "repo"), home = join(at, "home");
	t.after(() => rmSync(at, { recursive: true, force: true }));
	for (const d of [join(repo, "watari"), home]) mkdirSync(d, { recursive: true });
	// Stands for somebody who types the passphrase.
	writeFileSync(join(at, "types"), "#!/bin/sh\necho a passphrase of the test\n"); chmodSync(join(at, "types"), 0o755);
	const env = {
		PATH: process.env.PATH, HOME: home, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1", SSH_ASKPASS: join(at, "types"),
		SSH_ASKPASS_REQUIRE: "force", GIT_AUTHOR_NAME: "me", GIT_AUTHOR_EMAIL: "me@noreply", GIT_COMMITTER_NAME: "me", GIT_COMMITTER_EMAIL: "me@noreply"
	};
	const run = (words, more = {}) => {
		const r = spawnSync(words[0], words.slice(1), { cwd: repo, env: { ...env, ...more }, encoding: "utf8" });
		return { ok: r.status === 0, said: (r.stdout + r.stderr).trim() };
	};
	const git = (...words) => { const r = run(["git", ...words]); assert.ok(r.ok, r.said); return r.said; };
	const w = {
		at, repo, home, git, key: join(home, ".ssh/kazahana-release"),
		release: (...words) => run([tool, ...words]),
		as: (more, ...words) => run([tool, ...words], more),
		signers: () => readFileSync(join(repo, "watari/signers"), "utf8"),
		commit(number) { writeFileSync(join(repo, "VERSION"), number + "\n"); git("add", "-A"); git("commit", "-qm", "to " + number); },
		tags: () => git("tag")
	};
	git("init", "-qb", "main"); writeFileSync(join(repo, "watari/signers"), "# Words\n");
	return w;
}
const refuses = (r, why) => { assert.ok(!r.ok, r.said); assert.match(r.said, why); };

test("the key is made once, only its public half goes into the repo, and it is not open", t => {
	const w = world(t), first = w.release("key");
	assert.ok(first.ok, first.said);
	assert.match(w.signers(), /^# Words\nkazahana namespaces="git" ssh-ed25519 AAAA\S+\n$/);
	assert.equal(statSync(w.key).mode & 0o777, 0o600);
	const open = spawnSync("ssh-keygen", ["-y", "-P", "", "-f", w.key], { encoding: "utf8" });
	assert.notEqual(open.status, 0, "it has no passphrase");
	const key = readFileSync(w.key, "utf8"), list = w.signers();
	assert.ok(w.release("key").ok);
	assert.equal(readFileSync(w.key, "utf8"), key); assert.equal(w.signers(), list);
});

test("a version is signed with its number, its text and nothing else", t => {
	const w = world(t);
	w.commit("0.1.0"); refuses(w.release("tag", "HEAD"), /is missing.*release key/s);
	assert.ok(w.release("key").ok);
	refuses(w.release("tag", "HEAD"), /has no key/);
	w.commit("0.1.0-beta"); refuses(w.release("tag", "HEAD"), /not a number/);
	w.commit("0.1.0"); refuses(w.release("tag", "nowhere"), /no commit/);
	refuses(w.as({ GIT_COMMITTER_EMAIL: "home@address" }, "tag", "HEAD"), /would show me <home@address>/);
	assert.equal(w.tags(), "");
	const r = w.release("tag", "HEAD", "The first version", "It rains"); assert.ok(r.ok, r.said);
	assert.equal(w.tags(), "v0.1.0");
	assert.match(w.git("cat-file", "tag", "v0.1.0"), /^object [0-9a-f]{40}\ntype commit\ntag v0\.1\.0\ntagger me <me@noreply> .*\n\nThe first version\nIt rains\n-----BEGIN SSH SIGNATURE-----\n/);
	refuses(w.release("tag", "HEAD"), /there already/);
	w.commit("0.1.1"); assert.ok(w.release("tag", "HEAD").ok);
	assert.match(w.git("cat-file", "tag", "v0.1.1"), /\n\n0\.1\.1\n-----BEGIN/);
});

test("those who have the version before must be able to take the next one", t => {
	const w = world(t);
	assert.ok(w.release("key").ok); w.commit("0.1.0"); assert.ok(w.release("tag", "HEAD").ok);
	const old = join(w.at, "old"); mkdirSync(old);
	for (const f of [w.key, w.key + ".pub"]) renameSync(f, join(old, f.split("/").at(-1)));
	assert.ok(w.release("key").ok); assert.equal(w.signers().match(/^kazahana /gm).length, 2);
	w.commit("0.2.0");
	refuses(w.release("tag", "HEAD"), /v0\.1\.0 does not know this key/);
	assert.equal(w.tags(), "v0.1.0", "and nothing is left of it");
	// The version that brings the new key is signed with the old one, and the one after it with the new one.
	const now = join(w.at, "now"); cpSync(join(w.home, ".ssh"), now, { recursive: true });
	cpSync(old, join(w.home, ".ssh"), { recursive: true }); assert.ok(w.release("tag", "HEAD").ok);
	cpSync(now, join(w.home, ".ssh"), { recursive: true }); w.commit("0.3.0");
	const r = w.release("tag", "HEAD"); assert.ok(r.ok, r.said); assert.match(r.said, /v0\.2\.0 knows the key/);
	assert.ok(existsSync(w.key));
});
