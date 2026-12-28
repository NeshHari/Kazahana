clock.begin();
wall.begin();
island.begin();
travel.begin();
settle($("#desk"), !!location.hash);
// The sounds come when all else is there.
const sounds = () => setTimeout(() => sound.ready(), 600);
document.readyState === "complete" ? sounds() : addEventListener("load", sounds);
// Who goes to the island may choose another look, which falls as a drop.
for (const near of ["pointerover", "focusin"]) $("#island").addEventListener(near, () => shader("plunge").catch(() => {}), { once: true });
if (location.hash) {
	const at = document.getElementById(decodeURIComponent(location.hash.slice(1)));
	if (at) { if (acts.place(at) !== at) acts.place(at).scrollIntoView({ behavior: "instant" }); travel.lit(at); }
}
// The first page of a visit: the wallpaper wakes, as it does after the lock screen.
try {
	if (!sessionStorage.getItem("kazahana-here")) {
		sessionStorage.setItem("kazahana-here", 1);
		requestAnimationFrame(() => setTimeout(() => wall.react("arrive"), 200));
	}
} catch { /* without */ }
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
	// Until something was chosen, the site follows the system.
	if (look.follows) look.follow();
});
