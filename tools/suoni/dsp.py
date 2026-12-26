import os, subprocess
import numpy as np
from scipy import signal as sg
R=48000
QUI=os.path.dirname(os.path.abspath(__file__))
def load():
    "tutte le registrazioni di fonti/, a un canale e 48 kHz"
    o={}
    for d,_,fs in os.walk(QUI+'/fonti'):
        for f in fs:
            r=subprocess.run(['ffmpeg','-v','error','-i',d+'/'+f,'-ac','1','-ar',str(R),'-f','f32le','-'],capture_output=True).stdout
            o[os.path.relpath(d+'/'+f,QUI+'/fonti').rsplit('.',1)[0]]=np.frombuffer(r,np.float32)
    return o
LIB=load()
SH={'ac':'drums/acoustic/','pc':'drums/percussion/','fo':'sfx/foley/','im':'sfx/impact/','ft':'sfx/footsteps/','do':'sfx/doors/','bu':'sfx/building/','sc':'sfx/scifi/','ui':'sfx/ui-switches/','sp':'sp/'}
def get(n,sp=1.0,at=0.04,dur=None):
    p,r=n.split(':'); x=LIB[SH[p]+r].astype(np.float64); a=abs(x); s=max(int(np.argmax(a>at*a.max()))-24,0); x=x[s:]
    if sp!=1.0: x=np.interp(np.arange(0,len(x)-1,sp),np.arange(len(x)),x)
    if dur: x=x[:int(dur*R)]; x=x*np.minimum(1,np.linspace(6,0,len(x)))
    return x/(abs(x).max()+1e-9)
def bp(x,lo=None,hi=None,o=2):
    if lo and hi: s=sg.butter(o,[lo,hi],'band',fs=R,output='sos')
    elif lo: s=sg.butter(o,lo,'high',fs=R,output='sos')
    else: s=sg.butter(o,hi,'low',fs=R,output='sos')
    return sg.sosfilt(s,x)
def dec(x,t,hold=0.0):
    k=np.arange(len(x))/R; return x*np.exp(-np.maximum(k-hold,0)/t)
def follow(x,up,dn):
    a=abs(x); n=48; m=np.maximum.reduceat(a,np.arange(0,len(a),n)); e=np.zeros(len(m)); v=0; U=np.exp(-n/R/up); D=np.exp(-n/R/dn)
    for i,q in enumerate(m): v=q+(v-q)*(U if q>v else D); e[i]=v
    return np.interp(np.arange(len(x)),np.arange(len(m))*n,e)
def snap(x,att=6.0,sus=0.0):
    "attacco in dB in piu', coda in dB: il classico transient shaper"
    f=follow(x,.0005,.012)+1e-6; s=follow(x,.012,.12)+1e-6; r=np.clip(np.log2(f/s),-2,2)
    return x*10**((np.maximum(r,0)*att+np.maximum(-r,0)*sus)/20)
def drive(x,g): return np.tanh(x*g)/np.tanh(g)
def crush(x,hz,bits=16):
    st=R/hz; i=(np.floor(np.arange(len(x))/st)*st).astype(int); q=2**(bits-1); return np.round(x[np.minimum(i,len(x)-1)]*q)/q
def mix(*l,n=None):
    n=n or max(int(t*R)+len(x) for x,g,t in l); o=np.zeros(n)
    for x,g,t in l: i=int(t*R); m=min(len(x),n-i); o[i:i+m]+=x[:m]*g
    return o
def sub(f0,f1,k,t,dur=.4):
    "peso: seno che cade d'intonazione"
    q=np.arange(int(dur*R))/R; f=f1+(f0-f1)*np.exp(-q*k); return np.sin(2*np.pi*np.cumsum(f)/R)*np.exp(-q/t)*np.minimum(1,q*1500)
rng=np.random.default_rng(7)
def noise(t): return rng.standard_normal(int(t*R))*.35
def steam(t,f0,f1,k):
    q=np.arange(int(t*6*R))/R; x=noise(t*6)[:len(q)]; a=bp(x,f0*.6,min(f0*1.8,20000)); b=bp(x,f1*.6,f1*1.8); w=np.exp(-q*k); return (a*w+b*(1-w))*np.exp(-q/t)*np.minimum(1,q*900)
def tick(hi=9000,t=.0012):
    q=np.arange(int(.012*R))/R; return bp(noise(.012)[:len(q)],3000,None)*np.exp(-q/t)*2.5
def conv(a,b,n=.5):
    "fonde due materie: il corpo di una suona nell'altra"
    y=sg.fftconvolve(a,b)[:int(n*R)]; return y/(abs(y).max()+1e-9)
IR=None
def room(x,t=.35,hi=2600,wet=.2,pre=.012):
    n=int(t*2.2*R); r=np.random.default_rng(3).standard_normal(n)*np.exp(-np.arange(n)/R/(t/2.3)); r=bp(bp(r,180),None,hi) if False else bp(r,180,hi); r/=np.sqrt((r**2).sum()); w=sg.fftconvolve(x,r); y=np.zeros(int(pre*R)+len(w)); y[int(pre*R):]=w*wet; y[:len(x)]+=x; return y
def norm(x,p=.95):
    x=x-np.mean(x[-200:]); f=min(240,len(x)); x[-f:]*=np.linspace(1,0,f); return x*p/(abs(x).max()+1e-9)
def grains(names,n,span,sp=(.8,1.6),fall=.4,dur=.05,seed=0):
    r=np.random.default_rng(seed); L=[]
    for i in range(int(n)):
        t=span*r.random()**1.6; L.append((get(names[r.integers(len(names))],r.uniform(*sp),dur=dur),r.uniform(.3,1)*np.exp(-t/fall),t))
    return mix(*L)

def peq(x,f,g,q=.8):
    A=10**(g/40); w=2*np.pi*f/R; al=np.sin(w)/(2*q); b=[1+al*A,-2*np.cos(w),1-al*A]; a=[1+al/A,-2*np.cos(w),1-al/A]; return sg.lfilter(np.array(b)/a[0],np.array(a)/a[0],x)
