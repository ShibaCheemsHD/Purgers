# misure per suono: attacco, durata, bilancio dei registri, picchi stonati (quanto suona "ding")
from kits import *
def tonal(x):
    y=x[int(.03*R):int(.25*R)]
    if len(y)<4096: return 0
    p=np.abs(np.fft.rfft(y*np.hanning(len(y))))**2; f=np.fft.rfftfreq(len(y),1/R); b=(f>700)&(f<9000); p=p[b]; m=sg.medfilt(p,41)+p.max()*1e-5; i=int((p/m).argmax()); pr=(p/m)[i]; return 10*np.log10(p[max(i-3,0):i+4].sum()/(np.abs(np.fft.rfft(x))**2).sum()*len(x)/len(y)+1e-12) if pr>12 else -99
for n in 'ABC':
    K=kit(n); print(n)
    for k,v in K.items():
        x=v[0]; a=abs(x); pk=int(a.argmax()); e=follow(x,.001,.004); l=np.where(e>.1*e.max())[0]; p=np.abs(np.fft.rfft(x))**2; f=np.fft.rfftfreq(len(x),1/R); b=lambda lo,hi: int(round(100*p[(f>=lo)&(f<hi)].sum()/p.sum()))
        print(f"{k}: att{pk/48:.0f} len{(l[-1]-l[0])/48:.0f} [{b(0,150)} {b(150,600)} {b(600,2500)} {b(2500,20000)}] cr{20*np.log10(1/np.sqrt((x[l[0]:l[-1]]**2).mean())):.0f} ton{tonal(x):.0f}",end=' | ')
    print()
