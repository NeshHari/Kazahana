"""Whether a picture leaps: leaps.py FILM. One that is far from the one before and from the one after, while those two were
on a smooth way, is seen as a jerk. A cut or a burst is a change that stays or goes on, and is not told."""
import subprocess, sys
W, H = 96, 72
d = subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-i", sys.argv[1], "-vf", f"scale={W}:{H},format=gray", "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
f = [d[i:i + W * H] for i in range(0, len(d) - W * H + 1, W * H)]
step = [0.0] + [sum(abs(a - b) for a, b in zip(f[i], f[i - 1])) / (W * H) for i in range(1, len(f))]
found = []
for i in range(3, len(step) - 3):
    round_ = sorted(step[i - 3:i] + step[i + 1:i + 4])
    if step[i] > 0.6 and step[i] > 4 * max(round_[-1], 0.08): found.append((i, step[i], round_[-1]))
print(f"{len(f)} pictures, {len(found)} leaps" + "".join(f"\n  {i / 60:.2f} s: {s:.2f}, round it at most {r:.2f}" for i, s, r in found))
