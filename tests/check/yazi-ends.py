"""Yazi draws no half disc in the colour of the text: yazi-ends.py CONFIG FOLDER. The rounded ends belong to the
words on the accent, which is colour 13. If the first thing in the folder is a folder, its first row in the preview counts too. Prints each other end, and fails if there is one."""
import fcntl, os, pty, re, select, struct, sys, termios, time

config, folder = sys.argv[1:]
pid, fd = pty.fork()
if pid == 0:
    os.environ.update(YAZI_CONFIG_HOME=config, TERM="xterm-256color")
    os.execvp("yazi", ["yazi", folder])
fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 100, 1000, 480))
said, until = b"", time.monotonic() + 8
while time.monotonic() < until and not re.search("[d-]rw", re.sub(r"\x1b\[[\d;:]*m", "", said.decode(errors="replace"))):
    if select.select([fd], [], [], 0.2)[0]:
        new = os.read(fd, 65536)
        said += new
        if b"\x1b[c" in new or b"\x1b[0c" in new:  # what kind of terminal this is: an answer, or yazi waits for one
            os.write(fd, b"\x1b[?62c")
time.sleep(0.3)
while select.select([fd], [], [], 0.2)[0]:
    said += os.read(fd, 65536)
os.write(fd, b"q")
ends, colour = [], "text"
for code, char in re.findall(r"\x1b\[([\d;:]*)m|([\ue0b4\ue0b6])", said.decode(errors="replace")):
    if char:
        ends.append(colour)
        continue
    parts = re.split("[;:]", code or "0")
    while parts:
        p = parts.pop(0)
        if p in ("38", "48"):
            n = 2 if parts[0] == "5" else 4
            if p == "38":
                colour = " ".join(parts[1:n])
            parts = parts[n:]
        elif p in ("0", "39", ""):
            colour = "text"
        elif re.fullmatch("3[0-7]|9[0-7]", p):
            colour = p
wrong = [c for c in ends if c not in ("13", "95")]
print(f"{len(ends)} ends, not in the accent: {wrong}")
sys.exit(not ends or bool(wrong))
