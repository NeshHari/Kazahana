"""PipeWire, a browser and a page that shares the screen; for checks/portal, on a bus of its own.

  portal.py DIR TOOLS    prints what the page says: what it got, and how much of it has which colour"""
import http.server, os, signal, subprocess, sys, threading, time

here, tools = sys.argv[1:]
PAGE = """<!doctype html><title>page</title><style>html, body { margin: 0; height: 100%; background: #313244 }</style>
<video id=v muted autoplay width=8 height=8></video><script>
const say = t => fetch("/say", { method: "POST", body: t });
const wanted = { blue: [0x89, 0xb4, 0xfa], green: [0xa6, 0xe3, 0xa1], red: [0xf3, 0x8b, 0xa8] };
let stream, last;
onclick = async () => {
  if (stream) { stream.getTracks().forEach(t => t.stop()); stream = null; return say("stopped"); }
  try { stream = await navigator.mediaDevices.getDisplayMedia({ video: true }); } catch (e) { return say("refused " + e.name); }
  const t = stream.getVideoTracks()[0];
  t.onended = () => { stream = null; say("ended"); };
  v.srcObject = stream; await v.play(); say("shared");
};
setInterval(() => {
  if (!stream || !v.videoWidth) return;
  const c = new OffscreenCanvas(v.videoWidth, v.videoHeight), g = c.getContext("2d");
  g.drawImage(v, 0, 0);
  const d = g.getImageData(0, 0, c.width, c.height).data, n = { blue: 0, green: 0, red: 0 };
  for (let i = 0; i < d.length; i += 4)
    for (const k in wanted) if (wanted[k].every((x, j) => Math.abs(x - d[i + j]) < 6)) n[k]++;
  const now = c.width + "x" + c.height + Object.keys(n).map(k => " " + k + " " + Math.round(100 * n[k] / (c.width * c.height))).join("");
  if (now !== last) say(last = now);
}, 200);
say("ready");
</script>"""


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = PAGE.encode() if self.path == "/" else b""
        self.send_response(200 if body else 404)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        print(self.rfile.read(int(self.headers["Content-Length"])).decode(), flush=True)
        self.send_response(204)
        self.end_headers()

    log_message = lambda *a: None


signal.signal(signal.SIGTERM, lambda *a: sys.exit())
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
threading.Thread(target=server.serve_forever, daemon=True).start()
started = []
try:
    for name, *args in (["pipewire"], ["wireplumber"], ["firefox-esr", "--profile", here + "/profile", "--no-remote", "http://127.0.0.1:%d/" % server.server_port]):
        # The browser is in a sandbox, as Flatpak's would be, and the portal is not.
        env = dict(os.environ, **({"WAYLAND_DISPLAY": os.environ["DOOR"]} if name.startswith("firefox") else {}))
        started.append(subprocess.Popen([tools + "/bin/" + name, *args], env=env, stdout=open(here + "/" + name + ".log", "w"), stderr=subprocess.STDOUT))
        time.sleep(0.5)
    started[-1].wait()
finally:
    for p in reversed(started):
        p.terminate()
