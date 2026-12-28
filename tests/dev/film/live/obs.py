"""obs.py REQUEST [JSON] ... : asks OBS on this Mac over its own remote control. The password is read from OBS's settings and never shown."""
import base64, hashlib, json, os, socket, struct, sys
c = json.load(open(os.path.expanduser("~/Library/Application Support/obs-studio/plugin_config/obs-websocket/config.json")))
s = socket.create_connection(("127.0.0.1", c["server_port"]), 5); s.settimeout(15)
s.sendall(("GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: %s\r\nSec-WebSocket-Version: 13\r\n\r\n" % base64.b64encode(os.urandom(16)).decode()).encode())
f = s.makefile("rb")
while f.readline().strip(): pass
def send(o):
    b = json.dumps(o).encode(); m = os.urandom(4); n = len(b)
    h = b"\x81" + (bytes([0x80 | n]) if n < 126 else bytes([0x80 | 126]) + struct.pack(">H", n) if n < 65536 else bytes([0x80 | 127]) + struct.pack(">Q", n))
    s.sendall(h + m + bytes(x ^ m[i % 4] for i, x in enumerate(b)))
def read():
    out = b""
    while True:
        a, b = f.read(2); n = b & 127
        if n == 126: n = struct.unpack(">H", f.read(2))[0]
        elif n == 127: n = struct.unpack(">Q", f.read(8))[0]
        d = f.read(n)
        if a & 15 in (0, 1): out += d
        elif a & 15 == 8: sys.exit("OBS closed the connection")
        if a & 128 and a & 15 in (0, 1): return json.loads(out)
h = read()["d"]; me = {"rpcVersion": 1, "eventSubscriptions": 0}
if "authentication" in h:
    x = h["authentication"]; b64 = lambda t: base64.b64encode(hashlib.sha256(t.encode()).digest()).decode()
    me["authentication"] = b64(b64(c["server_password"] + x["salt"]) + x["challenge"])
send({"op": 1, "d": me}); assert read()["op"] == 2
a = sys.argv[1:]
while a:
    kind = a.pop(0); data = json.loads(a.pop(0)) if a and a[0].startswith("{") else {}; out = data.pop("_to", None)
    send({"op": 6, "d": {"requestType": kind, "requestId": "1", "requestData": data}}); r = read()["d"]; d = r.get("responseData") or {}
    if out and "imageData" in d: open(out, "wb").write(base64.b64decode(d.pop("imageData").split(",", 1)[1])); d["to"] = out
    print(kind, r["requestStatus"].get("comment", "ok" if r["requestStatus"]["result"] else r["requestStatus"]), json.dumps(d)[:700])
