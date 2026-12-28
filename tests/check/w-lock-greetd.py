# A stand-in for greetd, for "login" in w-lock: it accepts one made-up password, and logs what it
# is asked to start, and when. "too often" is answered as pam_faillock does while it refuses everything,
# and "with a code" with a question for one. No real account or password is involved.
import json, os, socket, struct, sys, time
path, word, log = sys.argv[1:4]
if os.path.exists(path): os.remove(path)
server = socket.socket(socket.AF_UNIX); server.bind(path); server.listen(4)
def note(*what): print(int(time.time() * 1000), *what, file=open(log, "a"), flush=True)
def read(c, n):
    b = b""
    while len(b) < n:
        more = c.recv(n - len(b))
        if not more: raise EOFError
        b += more
    return b
def tell(kind, text): return {"type": "auth_message", "auth_message_type": kind, "auth_message": text}
no = {"type": "error", "error_type": "auth_error", "description": "no"}
while True:
    c, _ = server.accept()
    good, rest = False, []
    try:
        while True:
            ask = json.loads(read(c, struct.unpack("=I", read(c, 4))[0])); kind = ask["type"]
            if kind == "create_session": say, rest = tell("secret", "Password: "), []
            elif kind == "post_auth_message_response" and rest: say = rest.pop(0)
            elif kind == "post_auth_message_response" and ask.get("response") == "too often":
                say, rest = tell("info", "The account is locked due to 3 failed logins."), [tell("info", "(9 minutes left to unlock)"), no]
            elif kind == "post_auth_message_response" and ask.get("response") == "with a code": say, rest = tell("secret", "Verification code: "), [no]
            elif kind == "post_auth_message_response":
                good = ask.get("response") == word; time.sleep(0.3)
                note("right" if good else "wrong"); say = {"type": "success"} if good else no
            elif kind == "start_session":
                note("start" if good else "refused", *ask["cmd"]); say = {"type": "success"} if good else {"type": "error", "error_type": "error", "description": "nobody is in"}
            else: say = {"type": "success"}; good = False
            b = json.dumps(say).encode(); c.sendall(struct.pack("=I", len(b)) + b)
    except EOFError: pass
