// The search of the page Modules, held to the real list. node --test site/sift.test.mjs
import assert from "node:assert";
import { readFileSync } from "node:fs";
import test from "node:test";
import { find, imports, ready, slip } from "./sift.mjs";

/** Only as much TOML as the file has: tables with strings. */
const LIST = readFileSync(new URL("../xmonad/modules.toml", import.meta.url), "utf8").split("[[module]]").slice(1).map(t => Object.fromEntries(
	[...t.matchAll(/^(\w+) *= *("(?:[^"\\]|\\.)*"|'[^']*')/gm)].map(([, k, v]) => [k, v[0] === "'" ? v.slice(1, -1) : JSON.parse(v)])
));
const all = ready(LIST), names = asked => find(all, asked).found.map(i => LIST[i].name), first = asked => names(asked)[0];

test("the list is read whole", () => {
	assert.ok(LIST.length > 300);
	for (const m of LIST) assert.ok(m.name && m.about && m.state && m.package, JSON.stringify(m));
});

test("a name comes first, however it is written", () => {
	for (
		const [asked, is] of [
			["Tabbed", "XMonad.Layout.Tabbed"], ["tabbed", "XMonad.Layout.Tabbed"], ["XMonad.Layout.Tabbed", "XMonad.Layout.Tabbed"],
			["layout.tabbed", "XMonad.Layout.Tabbed"], ["per screen", "XMonad.Layout.PerScreen"], ["perscreen", "XMonad.Layout.PerScreen"],
			["named scratchpads", "XMonad.Util.NamedScratchpad"], ["cyclews", "XMonad.Actions.CycleWS"], ["bsp", "XMonad.Layout.BinarySpacePartition"],
			["binary space", "XMonad.Layout.BinarySpacePartition"], ["ezconfig", "XMonad.Util.EZConfig"], ["stackset", "XMonad.StackSet"]
		]
	) assert.equal(first(asked), is, asked);
	// Every module is the first one for its own name.
	for (const m of LIST) assert.equal(first(m.name), m.name);
});

test("what a module is for finds it too", () => {
	for (const [asked, is] of [["gaps", "XMonad.Layout.Gaps"], ["wallpaper", "XMonad.Hooks.WallpaperSetter"], ["java", "XMonad.Util.Hacks"]])
		assert.ok(names(asked).includes(is), `${asked}: ${names(asked)}`);
	assert.ok(names("layout grid").every(n => /Grid|Layout/.test(n)));
});

test("a letter that is wrong is forgiven, and nonsense finds nothing", () => {
	assert.equal(first("tabbde"), "XMonad.Layout.Tabbed"); assert.equal(first("spcing"), "XMonad.Layout.Spacing");
	assert.equal(first("scrathpad"), "XMonad.Util.Scratchpad");
	assert.deepEqual(names("qqqqzzzz"), []); assert.equal(find(all, "  "), null);
	assert.ok(slip("tall", "tal") && slip("tall", "talk") && slip("tall", "tlal") && !slip("tall", "tap") && !slip("tall", "grid"));
});

test("the imports of a config are looked up all at once", () => {
	const config = `import XMonad
import qualified XMonad.StackSet as W
import XMonad.Layout.Spacing (spacingRaw, Border (..))
import XMonad.Layout.Spacing
import Data.Map (Map)
import XMonad.Hooks.NoSuchThing`;
	const got = find(all, config);
	assert.deepEqual(got.found.map(i => LIST[i].name), ["XMonad", "XMonad.StackSet", "XMonad.Layout.Spacing"]);
	assert.deepEqual(got.gone, ["XMonad.Hooks.NoSuchThing"]);
	// Also when an input has made one line of it.
	assert.equal(find(all, config.replaceAll("\n", " ")).found.length, 3);
	assert.deepEqual(imports("import XMonad.Layout.Grid"), ["XMonad.Layout.Grid"]); assert.equal(imports("XMonad.Layout.Grid"), null);
});
