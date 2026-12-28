"""For w-front: switches between two windows as fast as it can, copies there, and asks which program the copy is said to be from."""
import json, os, sys, subprocess as sp, time, glob
D=os.environ["DESK_FILE"]; N=int(os.environ["N"]); home=os.environ["HOME"]
boot=lambda: time.clock_gettime(time.CLOCK_BOOTTIME)*1000
def front():
    try: d=json.load(open(D))
    except Exception: return None
    return next((w["app"] for s in d["ws"] for w in s["wins"] if w.get("focus")),"")
def switch(): sp.run(["wtype","-M","logo","-k","j","-m","logo"])
def till(app):
    e=boot()+5000
    while boot()<e:
        if front()==app: return boot()
        time.sleep(.001)
    raise SystemExit(f"never in front: {app}, {front()}")
def go(app):
    if front()!=app: switch(); till(app)
def copy(t): sp.run(["wl-copy","--type","text/plain",t]); return boot()
def hist(): return {l.split("\t",1)[1]:l.split("\t",1)[0] for l in sp.run(["cliphist","list"],capture_output=True,text=True).stdout.splitlines() if "\t" in l}
def origin(t):
    p=glob.glob(home+"/.local/state/watari/copied-from"); i=hist().get(t)
    if i is None: return None
    try: return json.load(open(p[0])).get(i,["?"])
    except Exception: return "?"
def log(t0):
    f=[p for p in glob.glob(os.environ["XDG_RUNTIME_DIR"]+"/**/front-*",recursive=True) if not p.endswith(".lock")]
    return " | ".join(f"{int(l.split(chr(9))[0])-t0:+.0f} {l.split(chr(9))[2].strip().split('.')[-1]}" for l in open(f[0]).read().splitlines()[-3:]) if f else "no file"
A,B="org.example.Notes","org.example.Bank"; k=0; sums=[]
def wait_settled(t, private):
    e=boot()+(2500 if private else 5000)
    while boot()<e:
        if t in hist() and origin(t) not in ("?",["?"]):
            if not private: return
        time.sleep(.1)
anybad=0
def series(name, n, act, want, private=False):
    global k, anybad; bad=0
    for _ in range(n):
        k+=1; t=f"made up {name} {k}"; go(A); time.sleep(2.0)
        t0,note=act(t); wait_settled(t,private); o=origin(t)
        wrong=(o is not None) if private else want not in (o or [])
        bad+=wrong
        if wrong: print(f"  WRONG {name}: {'kept, as from' if private else 'said to be from'} {o}; copy at 0, {note}; written down: {log(t0)}",flush=True)
    anybad+=bad; sums.append(f"{name} {bad}/{n}"); print(sums[-1],flush=True)
def copy_leave(t):      # copies in Bank, then away at once
    go(B); time.sleep(1.8); t0=boot(); copy(t); switch(); f=till(A); return t0,f"away at {f-t0:+.0f} ms"
def dip(t):             # to Bank, copy, away again, all as fast as possible
    switch(); till(B); t0=boot(); copy(t); switch(); f=till(A); return t0,f"away at {f-t0:+.0f} ms"
def together(t):        # the key and the copy at the same moment, as when a click on another window's button copies
    t0=boot(); p=sp.Popen(["wtype","-M","logo","-k","j","-m","logo"]); copy(t); p.wait(); f=till(B); return t0,f"front {f-t0:+.0f} ms"
def late(ms):
    def f(t):
        switch(); f=till(B); time.sleep(ms/1000); t0=boot(); copy(t); return t0,f"front {f-t0:+.0f} ms"
    return f
def stalled(t):         # the same quick visit while `watari clipboard follow` is stopped for a second and a half
    pid=sp.run(["pgrep","-f","-x","watari clipboard follow"],capture_output=True,text=True).stdout.split()
    mine=("XDG_RUNTIME_DIR="+os.environ["XDG_RUNTIME_DIR"]).encode()   # not that of another desktop under test
    pid=[p for p in pid if mine in open(f"/proc/{p}/environ","rb").read().split(b"\0")]
    if not pid: raise SystemExit("watari clipboard follow does not run")
    for p in pid: os.kill(int(p),19)
    r=dip(t); time.sleep(1.5)
    for p in pid: os.kill(int(p),18)
    return r
what=os.environ["WHAT"]
if what=="edge":
    for ms in map(int,os.environ.get('LATE','0 10 20 30 45 80').split()): series(f"copy {ms} ms after",N,late(ms),B)
    was=[t for t in hist() if "ms after" in t]; sp.run(["watari","clipboard","forget","from",B],capture_output=True)
    left=sum(t in hist() for t in was); anybad+=left
    print(f"all from Bank forgotten: {left} of {len(was)} copied in Bank are still there"); sums.append("forget: see above")
else:
    sp.run(["watari","clipboard","never",B],capture_output=True)
    if what=="stall": series("private dip, follower stalled",N,stalled,None,True)
    else:
        for n,a in [("dip",dip),("together",together),("copy-leave",copy_leave)]: series("private "+n,N,a,None,True)
print("; ".join(sums))
sys.exit(1 if anybad else 0)
