// What a battery says, and when to warn, without Qt, so that node can test it (Charge.qml).
import { lasting, percent } from "./machine.mjs";

// UPower's own numbers.
export const STATE = { unknown: 0, charging: 1, discharging: 2, empty: 3, full: 4, waits: 5 };
/** Below 15 % the bar shows it; at these a notice comes. At about 2 % UPower puts the machine to sleep or switches it off. */
export const STEPS = [10, 5, 3];
// So much more than a step has to be in it before that step warns again: a loose plug is no new battery.
const AGAIN = 5;

/**
 * { there, part, charging, low, how }. `charging`: it runs on the mains, and what is in it does not fall. `how` is what it
 * really does: "charging", "full", "held" (plugged in, but it takes no more: a limit), or "falling".
 */
export function read(is, part, state, onBattery) {
	const sane = Number.isFinite(part) && part >= 0 && !(state === STATE.unknown && part === 0);
	const there = !!is && sane, p = there ? Math.min(1, part) : 0;
	const how = onBattery || state === STATE.discharging || state === STATE.empty ? "falling"
		: state === STATE.full || p >= 0.995 ? "full" : state === STATE.waits ? "held" : "charging";
	return { there, part: p, charging: there && how !== "falling", low: there && how === "falling" && p <= 0.15, how };
}

/** "63%, 3 h 10 min left", "47%, 1 h to full", "80%, plugged in": `left` in seconds, 0 when nobody knows. */
export function words(b, left) {
	const more = { full: "full", held: "plugged in", charging: left > 0 ? lasting(left) + " to full" : "charging",
		falling: left > 0 ? lasting(left) + " left" : "" }[b.how];
	return percent(b.part) + (more ? ", " + more : "");
}

/** The step that was warned of last, after this look, 0 for none, and whether to warn now. */
export function warn(told, b) {
	if (!b.there) return { told, now: false };
	const p = Math.round(b.part * 100);
	if (b.how === "falling") {
		const step = STEPS.filter(s => p <= s).pop();
		if (step && (!told || step < told)) return { told: step, now: true };
	}
	// Steps that lie well below what is in it now count anew.
	return { told: told && p >= told + AGAIN ? STEPS.filter(s => s > told && p < s + AGAIN)[0] ?? 0 : told, now: false };
}

/** The notice for a step. */
export function notice(step, b, left) {
	const has = percent(b.part) + " left" + (left > 0 ? ", " + lasting(left) : "") + ". ";
	return step > 5 ? { title: "Battery low", body: has + "Plug in soon." }
		: step > 3 ? { title: "Battery very low", body: has + "Plug in now." }
		: { title: "Battery almost empty", body: has + "Save your work: the computer stops in a moment." };
}
