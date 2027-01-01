"""A real browser, for checks/browser: browser.py DIR FIREFOX    prints `ready` when its page is there
What it reads line by line: `minimise` presses the window's own minimise button, `state` says whether
the browser and its page think they have the whole screen, and the size of the page."""
import json, os, socket, subprocess, sys, time

here, firefox = sys.argv[1:]
PAGE = """<!doctype html><title>page</title><style>html, body { margin: 0; height: 100%; background: #89dceb }
#v { width: 200px; height: 100px; background: #fab387 }</style><div id=v></div><script>
v.onclick = () => document.fullscreenElement ? document.exitFullscreen() : v.requestFullscreen()</script>"""
PREFS = {"browser.shell.checkDefaultBrowser": False, "browser.aboutwelcome.enabled": False, "app.update.enabled": False,
         "browser.startup.homepage_override.mstone": "ignore", "datareporting.policy.dataSubmissionEnabled": False,
         "toolkit.telemetry.enabled": False, "app.normandy.enabled": False, "extensions.update.enabled": False,
         "network.captive-portal-service.enabled": False, "network.connectivity-service.enabled": False,
         "services.settings.server": "http://127.0.0.1:9/", "full-screen-api.warning.timeout": 0,
         "full-screen-api.transition-duration.enter": "0 0", "full-screen-api.transition-duration.leave": "0 0",
         "widget.use-xdg-desktop-portal.file-picker": 0, "network.proxy.type": 0}
os.makedirs(here + "/profile", exist_ok=True)
with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
with open(here + "/profile/user.js", "w") as f:
    for name, value in dict(PREFS, **{"marionette.port": port}).items():
        f.write("user_pref(%s, %s);\n" % (json.dumps(name), json.dumps(value)))
with open(here + "/page.html", "w") as f:
    f.write(PAGE)
browser = subprocess.Popen([firefox, "--profile", here + "/profile", "--no-remote", "--marionette", "--remote-allow-system-access", "file://" + here + "/page.html"],
                           stdout=open(here + "/firefox.log", "w"), stderr=subprocess.STDOUT)


def answer():
    size = b""
    while not size.endswith(b":"):
        size += link.recv(1)
    left, text = int(size[:-1]), b""
    while len(text) < left:
        text += link.recv(left - len(text))
    return json.loads(text)


def ask(name, **what):
    text = json.dumps([0, 1, name, what])
    link.sendall(b"%d:%s" % (len(text.encode()), text.encode()))
    _, _, wrong, right = answer()
    if wrong:
        sys.exit("%s: %s" % (name, wrong["message"]))
    return right.get("value") if isinstance(right, dict) else right


def script(where, text):
    ask("Marionette:SetContext", value=where)
    return ask("WebDriver:ExecuteScript", script=text, args=[])


try:
    for _ in range(600):
        try:
            link = socket.create_connection(("127.0.0.1", port), 60)
            break
        except OSError:
            time.sleep(0.1)
    answer()
    ask("WebDriver:NewSession")
    while script("content", "return document.title + document.readyState") != "pagecomplete":
        time.sleep(0.1)
    print("ready", flush=True)
    for line in sys.stdin:
        if line.strip() == "minimise":
            script("chrome", "setTimeout(() => window.minimize())")
            print("done", flush=True)
        else:
            browser_has = script("chrome", "return window.fullScreen")
            page = script("content", "return [!!document.fullscreenElement, innerWidth + 'x' + innerHeight]")
            print("browser", str(browser_has).lower(), "page", str(page[0]).lower(), page[1], flush=True)
finally:
    browser.terminate()
