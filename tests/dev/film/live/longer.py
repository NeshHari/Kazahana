"""longer.py IN OUT FROM TO [AT]: bars FROM..TO-1 of the song once more, right after themselves or before bar AT, joined on the bar with a short crossfade."""
import sys, wave, array, math
w=wave.open(sys.argv[1]); r=w.getframerate(); p=w.getparams(); d=array.array("h",w.readframes(w.getnframes())); B=r*4*60/112
a,b=int(sys.argv[3]),int(sys.argv[4]); at=int(sys.argv[5]) if len(sys.argv)>5 else b
i,j,k=(round(x*B)*2 for x in (a,b,at)); n=round(.012*r)*2
def soft(out,into):
    """The n samples before `out` go over into the n before `into`: so what begins at `into` is on its beat."""
    return array.array("h",(max(-32768,min(32767,round(d[out-n+x]*math.cos(x//2/(n//2)*math.pi/2)+d[into-n+x]*math.sin(x//2/(n//2)*math.pi/2)))) for x in range(n)))
o=d[:k-n]+soft(k,i)
o+=d[i:] if k==j else d[i:j-n]+soft(j,k)+d[k:]
q=wave.open(sys.argv[2],"wb"); q.setparams(p); q.writeframes(o.tobytes())
def rms(x): return round(math.sqrt(sum(v*v for v in x)/len(x)))
for name,s,c in(("in, before AT",d,k),("out, the join",o,k),("in, at FROM",d,i))+((("out, the way back",o,k+j-i),) if k!=j else ()): print(name,[rms(s[c+int(e*.05*r)*2:c+int((e+1)*.05*r)*2]) for e in range(-6,8)])
print(len(d)/2/r/(B/r),"->",len(o)/2/r/(B/r),"bars")
