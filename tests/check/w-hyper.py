#!/usr/bin/env python3
"""Two keyboards in the kernel, for tests/check/w-hyper: they reach the desktop as real ones do, through libinput, and
the desktop sets their lights. Needs /dev/uinput. It reads lines from the file KEYS, and writes to LIGHTS whether the
Caps Lock light of each is on, a line for each change.
    w-hyper.py KEYS LIGHTS
    a down 58 | b up 58 | a press 58 30     (one after the other, and up again in the same order: overlapping)
    wait 100 | a gone | a back"""
import fcntl, os, select, struct, sys, time

SYN, KEY, LED, CAPS = 0, 1, 0x11, 1
said, boards = open(sys.argv[2], "a", buffering=1), {}


def back(name):
    fd = os.open("/dev/uinput", os.O_RDWR | os.O_NONBLOCK)
    for bit in (KEY, LED):
        fcntl.ioctl(fd, 0x40045564, bit)
    for key in range(1, 128):
        fcntl.ioctl(fd, 0x40045565, key)
    for light in range(3):
        fcntl.ioctl(fd, 0x40045569, light)
    fcntl.ioctl(fd, 0x405C5503, struct.pack("HHHH80sI", 3, 0x1209, ord(name), 1, f"kazahana test {name}".encode(), 0))
    fcntl.ioctl(fd, 0x5501)
    boards[name] = fd


def key(fd, code, down):
    os.write(fd, struct.pack("llHHi", 0, 0, KEY, code, down) + struct.pack("llHHi", 0, 0, SYN, 0, 0))


def lights(patience):
    ready = select.select([*boards.values(), *([keys] if patience is None else [])], [], [], patience)[0]
    for name, fd in boards.items():
        while fd in ready:
            try:
                event = os.read(fd, 24)
            except BlockingIOError:
                break
            _, _, kind, code, value = struct.unpack("llHHi", event)
            if (kind, code) == (LED, CAPS):
                print(name, "on" if value else "off", file=said)


back("a"), back("b")
keys = os.open(sys.argv[1], os.O_RDWR)
rest = b""
while True:
    lights(None)
    if not select.select([keys], [], [], 0)[0]:
        continue
    rest += os.read(keys, 4096)
    *lines, rest = rest.split(b"\n")
    for words in (line.decode().split() for line in lines):
        match words:
            case ["wait", ms]:
                time.sleep(int(ms) / 1000)
            case [name, "gone"]:
                fcntl.ioctl(boards[name], 0x5502)
                os.close(boards.pop(name))
            case [name, "back"]:
                back(name)
            case [name, "press", *codes]:
                for down in (1, 0):
                    for code in codes:
                        key(boards[name], int(code), down)
                        time.sleep(0.03)
            case [name, how, code]:
                key(boards[name], int(code), how == "down")
                time.sleep(0.03)
