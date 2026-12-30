import sys,glob,numpy as np
from PIL import Image
for d in sys.argv[1:]:
    fs=sorted(glob.glob(d+'/*.png'));out=[]
    for part in (fs[:24],fs[24:48]):
        w=[];r=[]
        for f in part:
            w.append(np.asarray(Image.open(f).convert('RGB')).astype(np.int16)[60:-60])
            if len(w)<4: continue
            a,b,c,e=w
            j=np.abs(b-a).max(2)>40
            back=(np.abs(c-a).max(2)<14)|(np.abs(e-a).max(2)<14)
            r.append((j&back).mean()*100);w.pop(0)
        out.append(round(float(np.mean(r)),3))
    print(d,'gira %s%%  si sposta %s%%'%tuple(out))
