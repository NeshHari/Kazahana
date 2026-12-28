"""What w-sounds measures itself.
    w-sounds.py ear FILE           listens to the speakers until it is killed, and writes a line for each sound: when it
                                   began (monotonic clock, ms), how loud, and the silence before it in ms
    w-sounds.py pitch COMMAND...   listens to what the command plays, and says how high its first tone is: it has to be C5
    w-sounds.py late KIN EAR X Y   presses the button at X Y again and again, and measures how long until it is heard
"""
import math
import os
import statistics
import struct
import subprocess
import sys
import tempfile
import time

TO = ["pw-record", "--raw", "--rate", "48000", "--channels", "1", "--format", "f32", "--latency", "128",
      "-P", "{ stream.capture.sink=true node.name=ear }", "--target", "speakers", "-"]


def ear(file):
    listen = subprocess.Popen(TO, stdout=subprocess.PIPE)
    left, still, most, began = b"", 10 ** 6, 0.0, None
    with open(file, "w") as out:
        while part := os.read(listen.stdout.fileno(), 4096):
            now, part = time.monotonic() * 1000, left + part
            n = len(part) // 4
            left = part[n * 4:]
            for i, x in enumerate(struct.unpack(f"{n}f", part[:n * 4])):
                if abs(x) > 5e-5:
                    if still > 1500:
                        began, most = (now - (n - 1 - i) / 48, still / 48), 0.0
                    still, most = 0, max(most, abs(x))
                else:
                    still += 1
                    # Silent for 1500 samples, so the sound is over and its loudest sample known.
                    if still == 1500 and began:
                        out.write(f"{began[0]:.1f} {most:.5f} {began[1]:.0f}\n"); out.flush()
                        began = None


def pitch(*command):
    # Into a file: a pipe is full after a third of a second.
    with tempfile.TemporaryFile() as heard:
        # In larger pieces than for the times, which on a busy machine would have gaps of their own.
        listen = subprocess.Popen(["1024" if w == "128" else w for w in TO], stdout=heard)
        time.sleep(0.4)
        subprocess.run(command, check=True)
        listen.terminate(); listen.wait()
        heard.seek(0); data = heard.read()
    v = struct.unpack(f"{len(data) // 4}f", data[:len(data) // 4 * 4])
    begins = next((i for i, x in enumerate(v) if abs(x) > 1e-3), None)
    if begins is None:
        print("nothing was heard"); return 1
    # The first stroke is alone for 0.16 s. Seven pieces of it, each of 20 ms, and the middle one counts: a busy machine
    # leaves out a few samples now and then, and only the piece with those is wrong.
    def power(at, hz):
        turn = 2 * math.pi * hz / 48000
        return abs(sum((1 - math.cos(math.pi * i / 480)) * v[at + i] * complex(math.cos(turn * i), math.sin(turn * i)) for i in range(960)))
    high = statistics.median(max(range(450, 600, 3), key=lambda hz: power(begins + 480 + 960 * k, hz)) for k in range(7))
    print(f"{high} Hz")
    return 0 if abs(high - 523) <= 8 else 1


def late(kin, heard, x, y):
    took = []
    with open(kin, "w") as hand:
        def do(line):
            hand.write(line + "\n"); hand.flush()
        do(f"m {x} {y} 1600 1000"); time.sleep(0.4)
        for i in range(16):
            had = len(open(heard).read().split("\n"))
            at = time.monotonic() * 1000
            # The next press waits until the drop is over: two that touch are heard as one.
            do("b 272 1"); time.sleep(0.25); do("b 272 0"); time.sleep(0.95 + i % 3 * 0.05)
            new = [float(l.split()[0]) for l in open(heard).read().split("\n")[had - 1:] if l]
            if new:
                took.append(new[0] - at)
    took = sorted(took)
    print(f"{len(took)} of 16 heard; from the press to the speaker {took[0]:.0f} ms at best, {statistics.median(took):.0f} in the middle, {took[-1]:.0f} at worst" if took else "nothing was heard")
    # A busy machine may miss one or two.
    return 0 if len(took) >= 14 and statistics.median(took) < 70 else 1


if __name__ == "__main__":
    sys.exit({"ear": ear, "pitch": pitch, "late": late}[sys.argv[1]](*sys.argv[2:]))
