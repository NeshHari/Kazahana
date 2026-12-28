# keys-kept.py KIN TRIES SEED: for tests/check/w-keys-kept, run on its desktop.
# Opens and closes panels with the commands a key sends, then presses Escape on the test's
# own keyboard (KIN). Fails at the first panel that ignores Escape twice.
import json, os, random, subprocess, sys, time

kin, tries = open(sys.argv[1], "w", buffering=1), int(sys.argv[2])
random.seed(int(sys.argv[3]))
words = os.environ["XDG_RUNTIME_DIR"] + "/xmonad/_ISLAND"
said, last = [], 0


def say(word):  # as tests/check/desk does it, without starting a program
    global said, last
    last = max(last + 1, int(time.time() * 1000))
    said = (said + [f"{word} @{last}"])[-8:]
    with open(words + ".said", "w") as f:
        f.write("\n".join(said) + "\n")
    os.replace(words + ".said", words)


def ipc(*what):
    return subprocess.run(["qs", "ipc", "-c", "island", "call", *what], capture_output=True, text=True, timeout=10).stdout.strip()


def until(so, seconds):
    end = time.time() + seconds
    while time.time() < end:
        if so():
            return True
        time.sleep(0.02)
    return False


panel = lambda: ipc("island", "panel")
keys = lambda: json.loads(ipc("activities", "keys") or "{}")
soon = [0, 0.01, 0.02, 0.03, 0.04, 0.06, 0.08, 0.1, 0.15]
hurried = early = between = 0
for n in range(tries):
    one, two = random.sample(["today", "launcher", "power", "adjust", "weather", "layouts"], 2)
    # Three of four are closed before or just as they get the keyboard; the fourth has
    # had it for a while.
    stays, gap = random.choice(soon) if n % 4 else 0.5, random.choice(soon)
    hurried += n % 4 > 0
    say(one); time.sleep(stays); say(one); time.sleep(gap); say(two)
    if not until(lambda: panel() == two, 5):
        sys.exit(f"try {n + 1}: {two} did not open, there is '{panel()}'")
    early += not keys().get("active")
    if not until(lambda: keys().get("active"), 5):
        sys.exit(f"try {n + 1}: {two} never got the keyboard: {keys()}")
    kin.write("d 1\nu 1\n")
    # With two panels within a tenth of a second, the keyboard focus may be moving from one to the other when
    # Escape comes, and neither gets it. No hand is that quick, so only a second lost Escape is a failure.
    if not until(lambda: panel() == "", 1.5):
        between += 1
        kin.write("d 1\nu 1\n")
        if not until(lambda: panel() == "", 3):
            sys.exit(f"try {n + 1}: {one} open for {stays * 1000:.0f} ms, {gap * 1000:.0f} ms later {two}, and Escape does not reach it: {keys()}")
    time.sleep(0.1)
print(f"measured: {tries} tries, {hurried} of them in a hurry, {between} pressed between two panels; {early} times the panel was there before it had the keyboard")
if between > max(1, tries // 20):
    sys.exit("too many keys go to neither of two panels")
