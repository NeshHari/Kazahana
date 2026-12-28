"""even.py FILM [FROM LONG] : the change from each picture to the next, worked out from the pictures themselves (160x90), and where a picture
stood still while the ones around it moved"""
import subprocess,sys
from concurrent.futures import ProcessPoolExecutor as Pool
W,H=160,90; N=W*H
def part(a):
    f,t,l=a; o=subprocess.run(["ffmpeg","-nostdin","-v","error","-ss",f"{t:.4f}","-i",f,"-map","0:v","-frames:v",str(l+1),"-vf",f"scale={W}:{H}:flags=area,format=gray","-f","rawvideo","-"],capture_output=True).stdout
    p=[o[i:i+N] for i in range(0,len(o)-N+1,N)]; return [0.0 if a==b else sum(map(abs,map(int.__sub__,a,b)))/N for a,b in zip(p,p[1:])]
def changes(f,frm=0,long=None):
    n=int(subprocess.run(["ffprobe","-v","error","-count_packets","-select_streams","v","-show_entries","stream=nb_read_packets","-of","csv=p=0",f],capture_output=True,text=True).stdout.strip().strip(","))
    a=round(frm*60); b=min(n-1,a+round(long*60)) if long else n-1; C=300
    with Pool(8) as p: return a,sum(p.map(part,[(f,(i-0.4)/60 if i else 0,min(C,b-i)) for i in range(a,b,C)]),[])
if __name__=="__main__":
    f=sys.argv[1]; a,d=changes(f,*(float(x) for x in sys.argv[2:4]))
    if len(sys.argv)>2: print(" ".join(f"{x:.2f}" for x in d)); sys.exit()
    move=sum(x>0.15 for x in d); bad=[]
    for i in range(2,len(d)-2):
        m=min(max(d[i-1],d[i-2]),max(d[i+1],d[i+2]))
        if m>0.3 and d[i]<0.15*m: bad.append(i)
    runs=0; long=[]; j=0
    while j<len(bad):
        k=j
        while k+1<len(bad) and bad[k+1]<=bad[k]+2: k+=1
        if k-j>=3: long.append((round((a+bad[j])/60,2),k-j+1))
        j=k+1
    by={}
    for i in bad: s=(a+i)//60; by[s]=by.get(s,0)+1
    print(len(d),"changes,",move,"in movement, stood still in a movement:",len(bad),f"({100*len(bad)/max(1,move):.1f} %)"); print("worst seconds:",sorted(by.items(),key=lambda x:-x[1])[:14]); print("rows of every second picture (file second, how many):",long)
